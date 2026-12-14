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
use crate::keccak::{keccak256, to_hex};
use crate::tx::{encode_call, AbiArg, Eip1559Tx, TxError};

/// Batas atas desimal aset/numeraire yang dianggap wajar (H-04 slice).
pub(crate) const MAX_ASSET_DECIMALS: u8 = 30;
/// Batas desimal biaya native (EVM: 18).
pub(crate) const MAX_NATIVE_DECIMALS: u8 = 18;
/// Batas bawah desimal native: wei tidak boleh 0 desimal.
pub(crate) const MIN_NATIVE_DECIMALS: u8 = 1;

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
    InvalidAssetDecimals,
    InvalidNativeDecimals,
    InvalidEstDecimals,
    InvalidId,
    InvalidChain,
    InvalidTiming,
    InvalidLimits,
    InvalidAddress,
    ChainMismatch,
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
            Reject::InvalidAssetDecimals => "invalid_asset_decimals",
            Reject::InvalidNativeDecimals => "invalid_native_decimals",
            Reject::InvalidEstDecimals => "invalid_est_decimals",
            Reject::InvalidId => "invalid_id",
            Reject::InvalidChain => "invalid_chain",
            Reject::InvalidTiming => "invalid_timing",
            Reject::InvalidLimits => "invalid_limits",
            Reject::InvalidAddress => "invalid_address",
            Reject::ChainMismatch => "chain_mismatch",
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
    // H-04 slice: identitas/timing/limit fail-closed untuk Intent publik.
    if intent.id.trim().is_empty() || intent.id.chars().any(|c| c.is_control()) {
        reasons.push(Reject::InvalidId);
    }
    if intent.receiver.len() != 20
        || intent.token.len() != 20
        || intent.receiver.iter().all(|b| *b == 0)
        || intent.token.iter().all(|b| *b == 0)
    {
        reasons.push(Reject::InvalidAddress);
    }
    if intent.chain_id == 0 {
        reasons.push(Reject::InvalidChain);
    }
    if intent.snapshot_ms > intent.expiry_ms || intent.snapshot_ms > now_ms {
        reasons.push(Reject::InvalidTiming);
    }
    if intent.gas_limit == 0
        || intent.max_fee_per_gas == 0
        || intent.max_priority_fee_per_gas > intent.max_fee_per_gas
    {
        reasons.push(Reject::InvalidLimits);
    }
    // H-04 slice: tolak decimals tidak wajar pada intent (fail-closed), kumpulkan
    // semua alasan tanpa early return. Batas atas aset/numeraire 30, native 1..=18.
    if intent.asset_decimals > MAX_ASSET_DECIMALS {
        reasons.push(Reject::InvalidAssetDecimals);
    }
    if intent.native_decimals < MIN_NATIVE_DECIMALS || intent.native_decimals > MAX_NATIVE_DECIMALS
    {
        reasons.push(Reject::InvalidNativeDecimals);
    }
    if intent.est_net_profit.decimals() > MAX_ASSET_DECIMALS {
        reasons.push(Reject::InvalidEstDecimals);
    }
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
    if policy.max_slippage_bps.is_none() {
        reasons.push(Reject::MissingLimit("max_slippage_bps"));
    }
    match policy.max_drawdown_bps {
        None => reasons.push(Reject::MissingLimit("max_drawdown_bps")),
        Some(v) if !(1..=10_000).contains(&v) => reasons.push(Reject::InvalidLimits),
        _ => {}
    }
    if matches!(policy.max_slippage_bps, Some(v) if v > 10_000) {
        reasons.push(Reject::InvalidLimits);
    }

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

/// Idempotency key deterministik dari intent (tanpa nonce: ulangan intent
/// yang sama harus di-skip/stop, bukan blind resend). Bila field berubah,
/// key berubah.
pub fn idempotency_key(intent: &Intent) -> String {
    let canonical = format!(
        "flh-intent-v1|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        intent.id,
        intent.chain_id,
        to_hex(&intent.receiver),
        to_hex(&intent.selector),
        to_hex(&intent.token),
        intent.amount_raw,
        intent.asset_decimals,
        intent.native_decimals,
        intent.est_net_profit.raw(),
        intent.est_net_profit.decimals(),
        intent.gas_limit,
        intent.max_fee_per_gas,
        intent.max_priority_fee_per_gas,
        intent.expiry_ms,
        intent.snapshot_ms
    );
    let hash = keccak256(canonical.as_bytes());
    format!("0x{}", to_hex(&hash))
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

/// Alamat signer kanonik `0x` + 40 hex (bridge melaporkan bentuk ini).
fn is_valid_signer_address(address: &str) -> bool {
    let t = address.trim();
    let hex = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    hex.len() == 40 && hex.chars().all(|c| c.is_ascii_hexdigit()) && t.len() - hex.len() == 2
}

fn validate_signature_shape(sig: &crate::tx::Signature) -> Result<(), LiveError> {
    if sig.y_parity > 1 || sig.r.iter().all(|b| *b == 0) || sig.s.iter().all(|b| *b == 0) {
        return Err(LiveError::Bridge(BridgeError::Remote(
            "signature tidak valid (bentuk)".to_string(),
        )));
    }
    Ok(())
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
    poll_delay_ms: u64,
) -> Result<Outcome, LiveError> {
    decide(intent, policy, kill, loss_today_raw, now_ms).map_err(LiveError::Rejected)?;
    // Binding chain: jangan tanda/kirim di chain yang bukan milik intent.
    let chain_id = chain.chain_id().map_err(LiveError::Bridge)?;
    if chain_id != intent.chain_id {
        return Err(LiveError::Rejected(vec![Reject::ChainMismatch]));
    }
    let address = chain.address().map_err(LiveError::Bridge)?;
    if !is_valid_signer_address(&address) {
        return Err(LiveError::Bridge(BridgeError::Remote(
            "signer address tidak valid (fail-closed)".to_string(),
        )));
    }
    let nonce = chain.nonce(&address).map_err(LiveError::Bridge)?;
    let tx = build_tx(intent, nonce)?;
    execute_after_decide(chain, tx, dry_run, receipt_polls, poll_delay_ms)
}

/// Eksekusi setelah gate lulus. Dipakai `execute_with_ledger` agar bisa
/// mencatat planned sebelum side effect tanpa mengulang gate.
#[allow(clippy::too_many_arguments)]
fn execute_after_decide(
    chain: &mut dyn ChainBridge,
    tx: Eip1559Tx,
    dry_run: bool,
    receipt_polls: usize,
    poll_delay_ms: u64,
) -> Result<Outcome, LiveError> {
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

    if !dry_run && receipt_polls == 0 {
        return Err(LiveError::Rejected(vec![Reject::InvalidLimits]));
    }
    let signature = chain
        .sign_hash(&signing_hash, tx.chain_id)
        .map_err(LiveError::Bridge)?;
    validate_signature_shape(&signature)?;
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
    for poll in 0..receipt_polls {
        if let Some(receipt) = chain.receipt(&remote_hash).map_err(LiveError::Bridge)? {
            final_receipt = Some(receipt);
            break;
        }
        if poll + 1 < receipt_polls && poll_delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(poll_delay_ms));
        }
    }
    let receipt = final_receipt.ok_or_else(|| LiveError::NoReceipt(remote_hash.clone()))?;
    if receipt.gas_used > tx.gas_limit || receipt.effective_gas_price > tx.max_fee_per_gas {
        return Err(LiveError::Bridge(BridgeError::Remote(
            "receipt melebihi batas tx (fail-closed)".to_string(),
        )));
    }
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

/// Eksekusi dengan ledger JSONL. Menulis `planned` sebelum side effect
/// (tanda tangan/kirim), lalu menulis hasil setelahnya. Dipakai untuk
/// state-before-send; recovery/startup reconciliation masih T1.2.
#[allow(clippy::too_many_arguments)]
pub fn execute_with_ledger(
    chain: &mut dyn ChainBridge,
    intent: &Intent,
    policy: &PolicyConfig,
    kill: &KillSwitch,
    loss_today_raw: u128,
    now_ms: u64,
    dry_run: bool,
    receipt_polls: usize,
    poll_delay_ms: u64,
    ledger_path: &str,
) -> Result<Outcome, LiveError> {
    decide(intent, policy, kill, loss_today_raw, now_ms).map_err(LiveError::Rejected)?;
    if !dry_run && receipt_polls == 0 {
        return Err(LiveError::Rejected(vec![Reject::InvalidLimits]));
    }
    // Binding chain: jangan tanda/kirim di chain yang bukan milik intent.
    let chain_id = chain.chain_id().map_err(LiveError::Bridge)?;
    if chain_id != intent.chain_id {
        return Err(LiveError::Rejected(vec![Reject::ChainMismatch]));
    }
    let key = idempotency_key(intent);
    // H-03: jangan blind resend/replan. Kalau ledger sudah punya intent ini
    // (submitted/completed atau pending planned/error), tolak SEBELUM side effect
    // agar tidak ada baris `planned` kedua atau kirim ulang tanpa reconcile.
    let summary = if std::path::Path::new(ledger_path).exists() {
        crate::reconcile_ledger(ledger_path)?
    } else {
        crate::LedgerSummary::default()
    };
    match crate::resume_action(&summary, &intent.id, &key) {
        crate::ResumeAction::Resume => {}
        crate::ResumeAction::SkipCompleted => {
            return Err(LiveError::Bridge(BridgeError::Remote(format!(
                "intent '{}' sudah submitted di ledger; tidak boleh kirim ulang (blind resend)",
                intent.id
            ))))
        }
        crate::ResumeAction::StopPending => {
            return Err(LiveError::Bridge(BridgeError::Remote(format!(
                "intent '{}' masih pending di ledger; operator reconcile dulu, tanpa blind resend",
                intent.id
            ))))
        }
        crate::ResumeAction::RefuseInvalid => {
            return Err(LiveError::Bridge(BridgeError::Remote(format!(
                "ledger invalid untuk intent '{}'; fail-closed",
                intent.id
            ))))
        }
    }
    let address = chain.address().map_err(LiveError::Bridge)?;
    if !is_valid_signer_address(&address) {
        return Err(LiveError::Bridge(BridgeError::Remote(
            "signer address tidak valid (fail-closed)".to_string(),
        )));
    }
    let nonce = chain.nonce(&address).map_err(LiveError::Bridge)?;
    let tx = build_tx(intent, nonce)?;
    let planned = format!(
        "{{\"kind\":\"planned\",\"intent_id\":\"{}\",\"idempotency_key\":\"{}\",\"chain_id\":{},\"nonce\":{},\"signer\":\"{}\",\"now_ms\":{}}}",
        json_escape(&intent.id),
        json_escape(&key),
        intent.chain_id,
        nonce,
        json_escape(&address),
        now_ms
    );
    append_ledger(ledger_path, &planned)
        .map_err(|e| LiveError::Bridge(BridgeError::Remote(format!("ledger write failed: {e}"))))?;

    // TOCTOU rescan: proses lain bisa menulis planned yang sama di antara
    // scan awal dan append kita. Duplikat key → abort SEBELUM sign/send.
    {
        let text = std::fs::read_to_string(ledger_path).map_err(|e| {
            LiveError::Bridge(BridgeError::Remote(format!("ledger write failed: {e}")))
        })?;
        let mut planned_count = 0usize;
        for l in text.lines() {
            if let Ok(v) = crate::json::parse(l.trim()) {
                let is_planned =
                    v.get("kind").and_then(crate::json::Json::as_str) == Some("planned");
                let same_key = v.get("idempotency_key").and_then(crate::json::Json::as_str)
                    == Some(key.as_str());
                if is_planned && same_key {
                    planned_count += 1;
                }
            }
        }
        if planned_count > 1 {
            return Err(LiveError::Bridge(BridgeError::Remote(
                "planned duplikat terdeteksi setelah append (race); abort sebelum sign".to_string(),
            )));
        }
    }

    let result = execute_after_decide(chain, tx, dry_run, receipt_polls, poll_delay_ms);

    let line = match &result {
        Ok(Outcome::Planned {
            signing_hash,
            max_cost_raw,
        }) => format!(
            "{{\"kind\":\"planned_result\",\"intent_id\":\"{}\",\"idempotency_key\":\"{}\",\"signing_hash\":\"{}\",\"max_cost_raw\":{}}}",
            json_escape(&intent.id),
            json_escape(&key),
            json_escape(signing_hash),
            max_cost_raw
        ),
        Ok(Outcome::Submitted {
            tx_hash,
            gas_used,
            cost_raw,
            success,
        }) => format!(
            "{{\"kind\":\"submitted\",\"intent_id\":\"{}\",\"idempotency_key\":\"{}\",\"tx_hash\":\"{}\",\"nonce\":{},\"now_ms\":{},\"gas_used\":{},\"cost_raw\":{},\"success\":{},\"pnl_unknown\":true}}",
            json_escape(&intent.id),
            json_escape(&key),
            json_escape(tx_hash),
            nonce,
            now_ms,
            gas_used,
            cost_raw,
            success
        ),
        Err(e) => format!(
            "{{\"kind\":\"error\",\"intent_id\":\"{}\",\"idempotency_key\":\"{}\",\"error\":\"{}\"}}",
            json_escape(&intent.id),
            json_escape(&key),
            json_escape(&e.to_string())
        ),
    };
    append_ledger(ledger_path, &line)
        .map_err(|e| LiveError::Bridge(BridgeError::Remote(format!("ledger write failed: {e}"))))?;
    result
}

/// Escape minimal untuk string JSON tanpa dependensi.
fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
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
    file.write_all(b"\n")?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reconcile_ledger;
    use crate::tx::Signature;
    use std::collections::BTreeMap;

    struct FakeChain {
        nonce: u128,
        sent: Vec<String>,
        receipt: Option<Receipt>,
        sign_calls: usize,
        fail_send: bool,
        wrong_hash: bool,
        nonce_txs: BTreeMap<u128, String>,
        chain_id: u64,
        address: String,
        sig: Signature,
        inject_on_nonce: Option<(String, String)>,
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
                fail_send: false,
                wrong_hash: false,
                nonce_txs: BTreeMap::new(),
                chain_id: 11155111,
                address: "0x1111111111111111111111111111111111111111".to_string(),
                sig: Signature {
                    r: [0x01; 32],
                    s: [0x02; 32],
                    y_parity: 0,
                },
                inject_on_nonce: None,
            }
        }
    }

    impl ChainBridge for FakeChain {
        fn address(&mut self) -> Result<String, BridgeError> {
            Ok(self.address.clone())
        }
        fn nonce(&mut self, _address: &str) -> Result<u128, BridgeError> {
            if let Some((path, line)) = &self.inject_on_nonce {
                let _ = crate::append_ledger(path, line);
            }
            Ok(self.nonce)
        }
        fn sign_hash(&mut self, _hash: &[u8], _chain_id: u64) -> Result<Signature, BridgeError> {
            self.sign_calls += 1;
            Ok(self.sig.clone())
        }
        fn send_raw(&mut self, raw: &str) -> Result<String, BridgeError> {
            if self.fail_send {
                return Err(BridgeError::Remote("simulated send failure".to_string()));
            }
            let tx = build_tx(&intent_fixture(), 3).expect("fixture");
            let sig = self.sig.clone();
            let hash = format!("0x{}", to_hex(&tx.hash_with(&sig)));
            if self.wrong_hash {
                return Ok("0xdeadbeef".to_string());
            }
            self.sent.push(raw.to_string());
            Ok(hash)
        }
        fn receipt(&mut self, _hash: &str) -> Result<Option<Receipt>, BridgeError> {
            Ok(self.receipt.clone())
        }
        fn chain_id(&mut self) -> Result<u64, BridgeError> {
            Ok(self.chain_id)
        }
        fn nonce_tx(&mut self, nonce: u128) -> Result<Option<String>, BridgeError> {
            Ok(self.nonce_txs.get(&nonce).cloned())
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
            max_drawdown_bps: Some(1_000),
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
            0,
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
            0,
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
            0,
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
        assert!(reasons.contains(&Reject::MissingLimit("max_slippage_bps")));
        assert!(reasons.contains(&Reject::MissingLimit("max_drawdown_bps")));
    }

    #[test]
    fn decide_rejects_zero_address_and_bad_ranges_direct_intent() {
        let mut intent = intent_fixture();
        intent.receiver = vec![0u8; 20];
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidAddress), "{reasons:?}");
        let mut intent = intent_fixture();
        intent.token = vec![0x22u8; 19];
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidAddress), "{reasons:?}");
        let mut p = policy();
        p.max_drawdown_bps = Some(0);
        p.max_slippage_bps = Some(50_000);
        let reasons = decide(&intent_fixture(), &p, &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidLimits), "{reasons:?}");
    }

    #[test]
    fn garbage_signer_zero_sig_polls0_and_lying_receipt_fail_closed() {
        // Signer address sampah: ditolak sebelum sign.
        let mut chain = FakeChain::new();
        chain.address = "xyz".to_string();
        let err = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            1,
            0,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)), "{err:?}");
        assert_eq!(chain.sign_calls, 0);
        // Signature nol: ditolak sebelum send.
        let mut chain = FakeChain::new();
        chain.sig.r = [0u8; 32];
        let err = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            1,
            0,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)), "{err:?}");
        assert!(chain.sent.is_empty());
        // polls=0 non-dry-run: ditolak sebelum sign.
        let mut chain = FakeChain::new();
        let err = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            0,
            0,
        )
        .unwrap_err();
        assert_eq!(err, LiveError::Rejected(vec![Reject::InvalidLimits]));
        assert_eq!(chain.sign_calls, 0);
        // Receipt berbohong (gas > limit tx): error fail-closed.
        let mut chain = FakeChain::new();
        chain.receipt = Some(Receipt {
            success: true,
            gas_used: 999_999_999,
            effective_gas_price: 2_000_000_000,
        });
        let err = execute(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            1,
            0,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)), "{err:?}");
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
    fn out_of_range_decimals_on_direct_intent_are_rejected() {
        let mut intent = intent_fixture();
        intent.asset_decimals = 31;
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidAssetDecimals));

        let mut intent = intent_fixture();
        intent.native_decimals = 0;
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidNativeDecimals));

        let mut intent = intent_fixture();
        intent.native_decimals = 19;
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidNativeDecimals));

        let mut intent = intent_fixture();
        intent.est_net_profit = amount(5_000_000, 31);
        let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
        assert!(reasons.contains(&Reject::InvalidEstDecimals));
    }

    /// Kasus H-04 (identitas/timing/limit) untuk diuji lewat jalur `execute*`.
    fn invalid_intent_cases() -> Vec<(&'static str, Intent, Reject)> {
        let mut empty_id = intent_fixture();
        empty_id.id = "   ".to_string();

        let mut zero_chain = intent_fixture();
        zero_chain.chain_id = 0;

        let mut snapshot_after_expiry = intent_fixture();
        snapshot_after_expiry.snapshot_ms = 3_000;
        snapshot_after_expiry.expiry_ms = 2_000;

        let mut snapshot_in_future = intent_fixture();
        snapshot_in_future.snapshot_ms = 3_000;
        snapshot_in_future.expiry_ms = 4_000;

        let mut zero_gas = intent_fixture();
        zero_gas.gas_limit = 0;

        let mut zero_max_fee = intent_fixture();
        zero_max_fee.max_fee_per_gas = 0;

        let mut priority_over_max = intent_fixture();
        priority_over_max.max_priority_fee_per_gas = 3_000_000_000;

        vec![
            ("id kosong", empty_id, Reject::InvalidId),
            ("chain 0", zero_chain, Reject::InvalidChain),
            (
                "snapshot > expiry",
                snapshot_after_expiry,
                Reject::InvalidTiming,
            ),
            ("snapshot > now", snapshot_in_future, Reject::InvalidTiming),
            ("gas 0", zero_gas, Reject::InvalidLimits),
            ("max fee 0", zero_max_fee, Reject::InvalidLimits),
            (
                "priority > max fee",
                priority_over_max,
                Reject::InvalidLimits,
            ),
        ]
    }

    #[test]
    fn invalid_identity_timing_and_limits_on_direct_intent_are_rejected() {
        for (label, intent, expected) in invalid_intent_cases() {
            let reasons = decide(&intent, &policy(), &KillSwitch::new(), 0, 1_500).unwrap_err();
            assert!(
                reasons.contains(&expected),
                "{label}: harus {expected:?}, dapat {reasons:?}"
            );
        }
    }

    #[test]
    fn execute_rejects_invalid_intent_before_side_effect() {
        for (label, intent, expected) in invalid_intent_cases() {
            let mut chain = FakeChain::new();
            let err = execute(
                &mut chain,
                &intent,
                &policy(),
                &KillSwitch::new(),
                0,
                1_500,
                false,
                3,
                0,
            )
            .expect_err(&format!("{label} harus ditolak"));
            assert!(
                matches!(&err, LiveError::Rejected(reasons) if reasons.contains(&expected)),
                "{label}: harus {expected:?}, dapat {err:?}"
            );
            assert_eq!(chain.sign_calls, 0, "{label}: tidak boleh sign");
            assert!(chain.sent.is_empty(), "{label}: tidak boleh send");
        }
    }

    #[test]
    fn execute_with_ledger_rejects_invalid_intent_before_planned() {
        for (i, (label, intent, expected)) in invalid_intent_cases().into_iter().enumerate() {
            let path = temp_ledger(&format!("invalid-{i}"));
            let mut chain = FakeChain::new();
            let err = execute_with_ledger(
                &mut chain,
                &intent,
                &policy(),
                &KillSwitch::new(),
                0,
                1_500,
                false,
                3,
                0,
                &path,
            )
            .expect_err(&format!("{label} harus ditolak"));
            assert!(
                matches!(&err, LiveError::Rejected(reasons) if reasons.contains(&expected)),
                "{label}: harus {expected:?}, dapat {err:?}"
            );
            assert_eq!(chain.sign_calls, 0, "{label}: tidak boleh sign");
            assert!(chain.sent.is_empty(), "{label}: tidak boleh send");
            if std::path::Path::new(&path).exists() {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                assert!(
                    !text.contains("\"kind\":\"planned\""),
                    "{label}: ledger tidak boleh punya planned: {text}"
                );
            }
            let _ = std::fs::remove_file(&path);
        }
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
            0,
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

    fn temp_ledger(tag: &str) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "flh-ledger-{tag}-{}-{nanos}.jsonl",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        path.to_string_lossy().to_string()
    }

    #[test]
    fn execute_with_ledger_write_failure_is_error_and_no_send() {
        let dir = std::env::temp_dir().join(format!(
            "flh-ledger-dir-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create dir");
        let path_s = dir.to_string_lossy().to_string();

        let intent = intent_fixture();
        let mut chain = FakeChain::new();
        let err = execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path_s,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)));
        assert_eq!(chain.sign_calls, 0);
        assert!(chain.sent.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn execute_with_ledger_send_error_is_pending() {
        let path = temp_ledger("send-error");
        let intent = intent_fixture();
        let mut chain = FakeChain::new();
        chain.fail_send = true;

        let err = execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)));

        let state = reconcile_ledger(&path).expect("reconcile");
        assert!(state.pending.contains(&idempotency_key(&intent)));
        assert!(state.completed.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn execute_with_ledger_no_receipt_is_pending() {
        let path = temp_ledger("no-receipt");
        let intent = intent_fixture();
        let mut chain = FakeChain::new();
        chain.receipt = None;

        let err = execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            2,
            0,
            &path,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::NoReceipt(_)));

        let state = reconcile_ledger(&path).expect("reconcile");
        assert!(state.pending.contains(&idempotency_key(&intent)));
        assert!(state.completed.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn execute_with_ledger_hash_mismatch_is_pending() {
        let path = temp_ledger("hash-mismatch");
        let intent = intent_fixture();
        let mut chain = FakeChain::new();
        chain.wrong_hash = true;

        let err = execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)));

        let state = reconcile_ledger(&path).expect("reconcile");
        assert!(state.pending.contains(&idempotency_key(&intent)));
        assert!(state.completed.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn idempotency_key_is_stable_and_changes_with_fields() {
        let intent = intent_fixture();
        let key = idempotency_key(&intent);
        assert!(key.starts_with("0x"));
        assert_eq!(key, idempotency_key(&intent));
        let mut changed = intent.clone();
        changed.amount_raw += 1;
        assert_ne!(key, idempotency_key(&changed));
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

    #[test]
    fn competing_planned_injected_before_append_aborts_before_sign() {
        let path_s = temp_ledger("toctou");
        let _ = std::fs::remove_file(&path_s);
        let intent = intent_fixture();
        let key = idempotency_key(&intent);
        let competitor = format!(
            "{{\"kind\":\"planned\",\"intent_id\":\"{}\",\"idempotency_key\":\"{}\"}}",
            intent.id, key
        );
        let mut chain = FakeChain::new();
        chain.inject_on_nonce = Some((path_s.clone(), competitor));
        let err = execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            1,
            0,
            &path_s,
        )
        .unwrap_err();
        assert!(matches!(err, LiveError::Bridge(_)), "{err:?}");
        assert_eq!(chain.sign_calls, 0);
        assert!(chain.sent.is_empty());
        let _ = std::fs::remove_file(&path_s);
    }

    #[test]
    fn execute_with_ledger_dry_run_logs_planned_without_side_effect() {
        let dir = std::env::temp_dir().join(format!("flh-ledger-exec-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!(
            "dry-{}.jsonl",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let path_s = path.to_string_lossy().to_string();
        let _ = std::fs::remove_file(&path);

        let mut chain = FakeChain::new();
        let out = execute_with_ledger(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            true,
            3,
            0,
            &path_s,
        )
        .expect("dry run");
        assert!(matches!(out, Outcome::Planned { .. }));
        assert_eq!(chain.sign_calls, 0);
        assert!(chain.sent.is_empty());

        let text = std::fs::read_to_string(&path).expect("read ledger");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"kind\":\"planned\""));
        assert!(lines[1].contains("\"kind\":\"planned_result\""));
        assert!(lines[1].contains("\"max_cost_raw\""));
    }

    #[test]
    fn execute_with_ledger_submitted_logs_tx_hash() {
        let dir = std::env::temp_dir().join(format!("flh-ledger-exec-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!(
            "submitted-{}.jsonl",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let path_s = path.to_string_lossy().to_string();
        let _ = std::fs::remove_file(&path);

        let mut chain = FakeChain::new();
        let out = execute_with_ledger(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path_s,
        )
        .expect("submit");
        assert!(matches!(out, Outcome::Submitted { .. }));
        assert_eq!(chain.sign_calls, 1);
        assert_eq!(chain.sent.len(), 1);

        let text = std::fs::read_to_string(&path).expect("read ledger");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"kind\":\"planned\""));
        assert!(lines[1].contains("\"kind\":\"submitted\""));
        assert!(lines[1].contains("\"tx_hash\""));
        assert!(lines[1].contains("\"pnl_unknown\":true"));
    }

    #[test]
    fn execute_with_ledger_rejects_chain_mismatch() {
        let dir = std::env::temp_dir().join(format!("flh-ledger-chain-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!(
            "chain-{}.jsonl",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let path_s = path.to_string_lossy().to_string();
        let _ = std::fs::remove_file(&path);

        let mut chain = FakeChain::new();
        chain.chain_id = 1; // != fixture 11155111
        let err = execute_with_ledger(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path_s,
        )
        .expect_err("chain mismatch harus ditolak");
        assert!(matches!(
            err,
            LiveError::Rejected(reasons) if reasons.contains(&Reject::ChainMismatch)
        ));
        assert!(chain.sent.is_empty());
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            !text.contains("\"kind\":\"planned\""),
            "tidak boleh side effect"
        );
    }

    #[test]
    fn execute_with_ledger_refuses_resend_after_submit() {
        let dir = std::env::temp_dir().join(format!("flh-ledger-exec-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!(
            "resend-{}.jsonl",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let path_s = path.to_string_lossy().to_string();
        let _ = std::fs::remove_file(&path);

        let intent = intent_fixture();
        let mut chain = FakeChain::new();
        execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path_s,
        )
        .expect("submit pertama");
        assert_eq!(chain.sign_calls, 1);
        assert_eq!(chain.sent.len(), 1);

        // Jalankan ulang intent yang sama: harus ditolak, tanpa side effect baru.
        let mut again = FakeChain::new();
        let err = execute_with_ledger(
            &mut again,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path_s,
        )
        .unwrap_err();
        assert!(
            matches!(err, LiveError::Bridge(_)),
            "harus Rejected, dapat: {err:?}"
        );
        assert_eq!(again.sign_calls, 0);
        assert!(again.sent.is_empty());

        let text = std::fs::read_to_string(&path).expect("read ledger");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "tidak boleh ada planned/submitted kedua");
        assert_eq!(
            lines
                .iter()
                .filter(|l| l.contains("\"kind\":\"planned\""))
                .count(),
            1
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn execute_with_ledger_refuses_pending_resend_after_crash() {
        let path = temp_ledger("pending-resend");
        let intent = intent_fixture();
        // Simulasi crash setelah `planned` sebelum `submitted`.
        append_ledger(
            &path,
            &format!(
                "{{\"kind\":\"planned\",\"intent_id\":\"{}\",\"idempotency_key\":\"{}\"}}",
                json_escape(&intent.id),
                idempotency_key(&intent)
            ),
        )
        .expect("append planned");

        let mut chain = FakeChain::new();
        let err = execute_with_ledger(
            &mut chain,
            &intent,
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            3,
            0,
            &path,
        )
        .unwrap_err();
        assert!(
            matches!(err, LiveError::Bridge(_)),
            "harus Rejected, dapat: {err:?}"
        );
        assert_eq!(chain.sign_calls, 0);
        assert!(chain.sent.is_empty());

        let text = std::fs::read_to_string(&path).expect("read ledger");
        assert_eq!(text.lines().count(), 1, "tidak boleh ada planned kedua");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn execute_with_ledger_rejects_empty_signer_before_side_effect() {
        let path = temp_ledger("empty-signer");
        let mut chain = FakeChain::new();
        chain.address.clear();
        let err = execute_with_ledger(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            false,
            1,
            0,
            &path,
        )
        .expect_err("signer kosong harus ditolak fail-closed");
        assert!(
            matches!(err, LiveError::Bridge(_)),
            "harus Bridge error, dapat: {err:?}"
        );
        assert_eq!(chain.sign_calls, 0);
        assert!(chain.sent.is_empty());
        if std::path::Path::new(&path).exists() {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                !text.contains("\"kind\":\"planned\""),
                "tidak boleh planned"
            );
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn execute_with_ledger_records_signer_in_planned() {
        let path = temp_ledger("signer-planned");
        let mut chain = FakeChain::new();
        let out = execute_with_ledger(
            &mut chain,
            &intent_fixture(),
            &policy(),
            &KillSwitch::new(),
            0,
            1_500,
            true,
            1,
            0,
            &path,
        )
        .expect("dry-run harus sukses");
        assert!(matches!(out, Outcome::Planned { .. }));
        let text = std::fs::read_to_string(&path).expect("read ledger");
        assert!(text.contains("\"kind\":\"planned\""));
        assert!(
            text.contains("0x1111111111111111111111111111111111111111"),
            "signer harus dicatat di planned: {text}"
        );
        let _ = std::fs::remove_file(&path);
    }
}
