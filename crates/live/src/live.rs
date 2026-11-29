//! Loop eksekusi live: gate → transaksi → signer eksternal → broadcast → receipt.
//!
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8/§6.3.9 (broadcaster),
//! §8.1 (signer terpisah; AI tidak memegang key), FR-06/FR-07/FR-09/FR-13,
//! R1 (default mati), R9 (tanpa secret di log).
//!
//! Semua keputusan angka (limit, fee, gas) datang dari [`PolicyConfig`] dan
//! [`Intent`] milik operator. Tidak ada default optimistis: limit `None` →
//! reject. Loop tidak pernah memilih venue atau endpoint sendiri.

#![forbid(unsafe_code)]

use flh_domain::Amount;
use flh_risk_policy::{KillSwitch, PolicyConfig};

use crate::bridge::{BridgeError, ChainBridge, Receipt};
use crate::keccak::to_hex;
use crate::tx::{encode_call, AbiArg, Eip1559Tx, TxError};

/// Satu peluang yang sudah lolos registry + simulator, siap dieksekusi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    pub id: String,
    pub chain_id: u64,
    /// Kontrak receiver yang sudah diaudit owner (20 byte).
    pub receiver: Vec<u8>,
    /// Selector fungsi entrypoint pada receiver (4 byte).
    pub selector: [u8; 4],
    /// Token principal yang dipinjam (20 byte).
    pub token: Vec<u8>,
    /// Jumlah principal (raw, decimals = `asset_decimals`).
    pub amount_raw: u128,
    pub asset_decimals: u8,
    /// Desimal biaya native chain (EVM: 18 untuk wei).
    pub native_decimals: u8,
    /// Perkiraan profit bersih dari simulator (raw, decimals = numeraire).
    pub est_net_profit: Amount,
    pub gas_limit: u128,
    pub max_fee_per_gas: u128,
    pub max_priority_fee_per_gas: u128,
    /// Kedaluwarsa kandidat (epoch ms).
    pub expiry_ms: u64,
    /// Waktu snapshot yang mendasari kandidat (epoch ms).
    pub snapshot_ms: u64,
}

/// Alasan penolakan (statis; aman dicatat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    PolicyDisabled,
    KillSwitchEngaged,
    MissingLimit(&'static str),
    StaleSnapshot,
    Expired,
    AmountOverLimit,
    FeeOverLimit,
    ProfitBelowMinimum,
    LossBudgetExceeded,
    DecimalsMismatch(&'static str),
}

impl Reject {
    pub fn code(self) -> &'static str {
        match self {
            Reject::PolicyDisabled => "policy_disabled",
            Reject::KillSwitchEngaged => "kill_switch_engaged",
            Reject::MissingLimit(name) => name,
            Reject::StaleSnapshot => "stale_snapshot",
            Reject::Expired => "expired",
            Reject::AmountOverLimit => "amount_over_limit",
            Reject::FeeOverLimit => "fee_over_limit",
            Reject::ProfitBelowMinimum => "profit_below_minimum",
            Reject::LossBudgetExceeded => "daily_loss_budget_exceeded",
            Reject::DecimalsMismatch(name) => name,
        }
    }
}

impl std::fmt::Display for Reject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code())
    }
}

/// Hasil satu eksekusi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Dry-run: transaksi terbentuk tapi tidak ditandatangani/dikirim.
    Planned {
        signing_hash: String,
        max_cost_raw: u128,
    },
    /// Terkirim, belum tentu final.
    Submitted {
        tx_hash: String,
        gas_used: u128,
        cost_raw: u128,
        success: bool,
    },
}

/// Kesalahan eksekusi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveError {
    Rejected(Vec<Reject>),
    Tx(TxError),
    Bridge(BridgeError),
    /// Receipt tidak muncul dalam batas polling (status belum pasti, P-02).
    NoReceipt(String),
}

impl std::fmt::Display for LiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LiveError::Rejected(reasons) => {
                let codes: Vec<&str> = reasons.iter().map(|r| r.code()).collect();
                write!(f, "rejected: {}", codes.join(","))
            }
            LiveError::Tx(e) => write!(f, "tx: {e}"),
            LiveError::Bridge(e) => write!(f, "bridge: {e}"),
            LiveError::NoReceipt(h) => {
                write!(f, "receipt belum ada untuk {h} (status belum final)")
            }
        }
    }
}

impl std::error::Error for LiveError {}

/// Gate fail-closed. Mengembalikan alasan pertama? Tidak: SEMUA alasan.
pub fn decide(
    intent: &Intent,
    policy: &PolicyConfig,
    kill: &KillSwitch,
    loss_today_raw: u128,
    now_ms: u64,
) -> Result<(), Vec<Reject>> {
    let mut reasons = Vec::new();
    if kill.engaged {
        reasons.push(Reject::KillSwitchEngaged);
    }
    if !policy.enabled {
        reasons.push(Reject::PolicyDisabled);
    }
    let min_profit = match policy.min_net_profit {
        Some(v) => Some(v),
        None => {
            reasons.push(Reject::MissingLimit("min_net_profit"));
            None
        }
    };
    let max_fee_budget = match policy.max_gas_or_compute {
        Some(v) => Some(v),
        None => {
            reasons.push(Reject::MissingLimit("max_gas_or_compute"));
            None
        }
    };
    let daily_loss = match policy.daily_loss_limit {
        Some(v) => Some(v),
        None => {
            reasons.push(Reject::MissingLimit("daily_loss_limit"));
            None
        }
    };
    let freshness = match policy.freshness_limit_ms {
        Some(v) => Some(v),
        None => {
            reasons.push(Reject::MissingLimit("freshness_limit_ms"));
            None
        }
    };

    if let Some(limit) = freshness {
        if now_ms.saturating_sub(intent.snapshot_ms) > limit {
            reasons.push(Reject::StaleSnapshot);
        }
    }
    if now_ms >= intent.expiry_ms {
        reasons.push(Reject::Expired);
    }

    let notional = Amount::new(intent.amount_raw, intent.asset_decimals);
    if notional.raw() == 0 {
        reasons.push(Reject::AmountOverLimit);
    }

    let max_cost_raw = match intent.gas_limit.checked_mul(intent.max_fee_per_gas) {
        Some(v) => v,
        None => {
            reasons.push(Reject::FeeOverLimit);
            0
        }
    };
    if let Some(budget) = max_fee_budget {
        if budget.decimals() != intent.native_decimals {
            reasons.push(Reject::DecimalsMismatch("native_decimals"));
        } else if max_cost_raw > budget.raw() {
            reasons.push(Reject::FeeOverLimit);
        }
    }
    if let Some(daily) = daily_loss {
        if daily.decimals() != intent.native_decimals {
            reasons.push(Reject::DecimalsMismatch("daily_loss_limit"));
        } else {
            match loss_today_raw.checked_add(max_cost_raw) {
                Some(total) if total > daily.raw() => reasons.push(Reject::LossBudgetExceeded),
                None => reasons.push(Reject::LossBudgetExceeded),
                _ => {}
            }
        }
    }

    if let Some(min) = min_profit {
        if min.decimals() != intent.est_net_profit.decimals() {
            reasons.push(Reject::DecimalsMismatch("est_net_profit"));
        } else if intent.est_net_profit.checked_sub(&min).is_none() {
            reasons.push(Reject::ProfitBelowMinimum);
        }
    }

    if reasons.is_empty() {
        Ok(())
    } else {
        Err(reasons)
    }
}

/// Bangun transaksi dari intent + nonce. Nilai `value` selalu 0: principal
/// datang dari flash loan di dalam eksekusi, bukan dari saldo signer.
pub fn build_tx(intent: &Intent, nonce: u128) -> Result<Eip1559Tx, LiveError> {
    let data = encode_call(
        intent.selector,
        &[
            AbiArg::Address(intent.token.clone()),
            AbiArg::Uint(intent.amount_raw),
        ],
    )
    .map_err(LiveError::Tx)?;
    let tx = Eip1559Tx {
        chain_id: intent.chain_id,
        nonce,
        max_priority_fee_per_gas: intent.max_priority_fee_per_gas,
        max_fee_per_gas: intent.max_fee_per_gas,
        gas_limit: intent.gas_limit,
        to: intent.receiver.clone(),
        value: 0,
        data,
    };
    tx.validate().map_err(LiveError::Tx)?;
    Ok(tx)
}

/// Eksekusi satu intent. `dry_run` menghentikan sebelum tanda tangan.
#[allow(clippy::too_many_arguments)]
pub fn execute(
    chain: &mut dyn ChainBridge,
    intent: &Intent,
    policy: &PolicyConfig,
    kill: &KillSwitch,
    loss_today_raw: u128,
    now_ms: u64,
    dry_run: bool,
    receipt_polls: usize,
) -> Result<Outcome, LiveError> {
    decide(intent, policy, kill, loss_today_raw, now_ms).map_err(LiveError::Rejected)?;

    let address = chain.address().map_err(LiveError::Bridge)?;
    let nonce = chain.nonce(&address).map_err(LiveError::Bridge)?;
    let tx = build_tx(intent, nonce)?;
    let signing_hash = tx.signing_hash();
    let max_cost_raw = tx
        .max_cost()
        .ok_or_else(|| LiveError::Rejected(vec![Reject::FeeOverLimit]))?;

    if dry_run {
        return Ok(Outcome::Planned {
            signing_hash: format!("0x{}", to_hex(&signing_hash)),
            max_cost_raw,
        });
    }

    let signature = chain
        .sign_hash(&signing_hash, intent.chain_id)
        .map_err(LiveError::Bridge)?;
    let raw = tx.encode_signed(&signature);
    let local_hash = format!("0x{}", to_hex(&tx.hash_with(&signature)));
    let remote_hash = chain.send_raw(&raw_hex(&raw)).map_err(LiveError::Bridge)?;
    // Node yang jujur mengembalikan hash yang sama; kalau berbeda, jangan
    // menebak: laporkan apa adanya lewat error bridge.
    if !remote_hash.eq_ignore_ascii_case(&local_hash) {
        return Err(LiveError::Bridge(BridgeError::Remote(
            "hash dari RPC berbeda dengan hash lokal".to_string(),
        )));
    }

    let mut final_receipt: Option<Receipt> = None;
    for _ in 0..receipt_polls {
        if let Some(receipt) = chain.receipt(&remote_hash).map_err(LiveError::Bridge)? {
            final_receipt = Some(receipt);
            break;
        }
    }
    let receipt = final_receipt.ok_or_else(|| LiveError::NoReceipt(remote_hash.clone()))?;
    let cost_raw = receipt
        .gas_used
        .checked_mul(receipt.effective_gas_price)
        .ok_or_else(|| LiveError::Rejected(vec![Reject::FeeOverLimit]))?;
    Ok(Outcome::Submitted {
        tx_hash: remote_hash,
        gas_used: receipt.gas_used,
        cost_raw,
        success: receipt.success,
    })
}

/// Hex tanpa awalan untuk field RPC.
fn raw_hex(raw: &[u8]) -> String {
    format!("0x{}", to_hex(raw))
}

/// Append satu baris ledger (JSONL). Mode 0600 saat dibuat.
pub fn append_ledger(path: &str, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tx::Signature;

    struct FakeChain {
        nonce: u128,
        sent: Vec<String>,
        receipt: Option<Receipt>,
        sign_calls: usize,
    }

    impl FakeChain {
        fn new() -> Self {
            Self {
                nonce: 3,
                sent: Vec::new(),
                receipt: Some(Receipt {
                    success: true,
                    gas_used: 100_000,
                    effective_gas_price: 2_000_000_000,
                }),
                sign_calls: 0,
            }
        }
    }

    impl ChainBridge for FakeChain {
        fn address(&mut self) -> Result<String, BridgeError> {
            Ok("0x1111111111111111111111111111111111111111".to_string())
        }
        fn nonce(&mut self, _address: &str) -> Result<u128, BridgeError> {
            Ok(self.nonce)
        }
        fn sign_hash(&mut self, _hash: &[u8], _chain_id: u64) -> Result<Signature, BridgeError> {
            self.sign_calls += 1;
            Ok(Signature {
                r: [0x01; 32],
                s: [0x02; 32],
                y_parity: 0,
            })
        }
        fn send_raw(&mut self, raw: &str) -> Result<String, BridgeError> {
            self.sent.push(raw.to_string());
            let tx = build_tx(&intent_fixture(), 3).expect("fixture");
            let sig = Signature {
                r: [0x01; 32],
                s: [0x02; 32],
                y_parity: 0,
            };
            Ok(format!("0x{}", to_hex(&tx.hash_with(&sig))))
        }
        fn receipt(&mut self, _hash: &str) -> Result<Option<Receipt>, BridgeError> {
            Ok(self.receipt.clone())
        }
    }

    fn amount(raw: u128, decimals: u8) -> Amount {
        Amount::new(raw, decimals)
    }

    fn policy() -> PolicyConfig {
        PolicyConfig {
            enabled: true,
            min_net_profit: Some(amount(1_000_000, 6)),
            max_slippage_bps: Some(50),
            max_gas_or_compute: Some(amount(1_000_000_000_000_000, 18)),
            daily_loss_limit: Some(amount(1_000_000_000_000_000_000, 18)),
            freshness_limit_ms: Some(2_000),
        }
    }

    fn intent_fixture() -> Intent {
        Intent {
            id: "cand-1".to_string(),
            chain_id: 11155111,
            receiver: vec![0x11; 20],
            selector: [0xde, 0xad, 0xbe, 0xef],
            token: vec![0x22; 20],
            amount_raw: 1_000_000_000,
            asset_decimals: 6,
            native_decimals: 18,
            est_net_profit: amount(5_000_000, 6),
            gas_limit: 250_000,
            max_fee_per_gas: 2_000_000_000,
            max_priority_fee_per_gas: 1_000_000_000,
            expiry_ms: 2_000,
            snapshot_ms: 1_000,
        }
    }

    #[test]
    fn approve_path_executes_and_reports_cost() {
        let mut chain = FakeChain::new();
        let out = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
        )
        .expect("harus dieksekusi");
        match out {
            Outcome::Submitted {
                gas_used,
                success,
                cost_raw,
                ..
            } => {
                assert_eq!(gas_used, 100_000);
                assert!(success);
                assert_eq!(cost_raw, 100_000u128 * 2_000_000_000u128);
            }
            other => panic!("unexpected: {other:?}"),
        }
        assert_eq!(chain.sent.len(), 1);
        assert_eq!(chain.sign_calls, 1);
    }

    #[test]
    fn dry_run_never_signs_or_sends() {
        let mut chain = FakeChain::new();
        let out = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            true,
            3,
        )
        .expect("dry run tetap merencanakan");
        assert!(matches!(out, Outcome::Planned { .. }));
        assert_eq!(chain.sign_calls, 0);
        assert!(chain.sent.is_empty());
    }

    #[test]
    fn kill_switch_blocks_even_when_policy_allows() {
        let mut kill = KillSwitch::new();
        kill.engage("owner pause");
        let mut chain = FakeChain::new();
        let err = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &kill,
            0,
            1_500,
            true,
            3,
        )
        .unwrap_err();
        assert_eq!(err, LiveError::Rejected(vec![Reject::KillSwitchEngaged]));
        assert!(chain.sent.is_empty());
    }

    #[test]
    fn every_missing_limit_is_reported() {
        let reasons = decide(
            &intent_fixture(),
            &PolicyConfig::default(),
            &KillSwitch::new(),
            0,
            1_500,
        )
        .unwrap_err();
        assert!(reasons.contains(&Reject::PolicyDisabled));
        assert!(reasons.contains(&Reject::MissingLimit("min_net_profit")));
        assert!(reasons.contains(&Reject::MissingLimit("max_gas_or_compute")));
        assert!(reasons.contains(&Reject::MissingLimit("daily_loss_limit")));
        assert!(reasons.contains(&Reject::MissingLimit("freshness_limit_ms")));
    }

    #[test]
    fn stale_and_expired_candidates_are_rejected() {
        let reasons =
            decide(&intent_fixture(), &policy(), &KillSwitch::new(), 0, 5_000).unwrap_err();
        assert!(reasons.contains(&Reject::StaleSnapshot));
        assert!(reasons.contains(&Reject::Expired));
    }

    #[test]
    fn profit_below_minimum_and_fee_over_budget_are_rejected() {
        let mut intent = intent_fixture();
        intent.est_net_profit = amount(1, 6);
        intent.gas_limit = 100_000_000;
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::ProfitBelowMinimum));
        assert!(reasons.contains(&Reject::FeeOverLimit));
    }

    #[test]
    fn decimals_mismatch_is_rejected_not_coerced() {
        let mut intent = intent_fixture();
        intent.est_net_profit = amount(5_000_000, 18);
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::DecimalsMismatch("est_net_profit")));
    }

    #[test]
    fn loss_budget_includes_already_spent_and_overflow() {
        let intent = intent_fixture();
        let reasons = decide(
            &intent,
            &policy(),
            &KillSwitch::new(),
            1_000_000_000_000_000_000,
            1_500,
        )
        .unwrap_err();
        assert!(reasons.contains(&Reject::LossBudgetExceeded));
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), u128::MAX, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::LossBudgetExceeded));
    }

    #[test]
    fn missing_receipt_is_reported_as_unfinal() {
        let mut chain = FakeChain::new();
        chain.receipt = None;
        let err = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            2,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::NoReceipt(_)));
    }

    #[test]
    fn build_tx_uses_nonce_and_never_sends_value() {
        let tx = build_tx(&intent_fixture(), 9).expect("valid");
        assert_eq!(tx.nonce, 9);
        assert_eq!(tx.value, 0);
        assert_eq!(&tx.data[..4], &[0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(tx.to.len(), 20);
    }

    #[test]
    fn ledger_appends_lines() {
        let dir = std::env::temp_dir().join(format!("flh-ledger-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("ledger.jsonl");
        let path_s = path.to_string_lossy().to_string();
        let _ = std::fs::remove_file(&path);
        append_ledger(&path_s, r#"{"a":1}"#).expect("append 1");
        append_ledger(&path_s, r#"{"a":2}"#).expect("append 2");
        let text = std::fs::read_to_string(&path).expect("read");
        assert_eq!(text.lines().count(), 2);
    }
}
