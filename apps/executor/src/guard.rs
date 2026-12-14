//! Guard live-readiness untuk `flh-executor`: kill switch, budget kerugian harian,
//! batas slippage, dan checklist pra-aktivasi.
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — FR-13 (kill switch), FR-07 (limit operator), §7.1 (L0–L4; L4 dilarang), §8
//! (threat model), §12.4 (fail-closed; tidak ada default optimistis), R1 (tidak ada
//! transaksi live), R9 (tidak ada secret di log).
//!
//! Modul ini TIDAK menandatangani, TIDAK mengirim, dan TIDAK memegang key. Ia hanya
//! menutup dua celah yang sebelumnya dinyatakan "ditegakkan di luar gate":
//! `daily_loss_limit` dan `max_slippage_bps`, serta menyediakan sumber kill switch
//! runtime yang sebelumnya belum tersambung (lihat catatan di `main.rs` lama).
//!
//! Semantik fail-closed: setiap kondisi yang tidak diketahui (file kontrol hilang,
//! kontrol tidak dikenal, otorisasi kedaluwarsa, limit belum diisi) → REJECT.

use flh_domain::Amount;
use flh_risk_policy::{KillSwitch, PolicyConfig};

use crate::config::LiveConfig;

/// Satu hari dalam milidetik (UTC) untuk rollover budget kerugian harian.
pub const MS_PER_DAY: u64 = 86_400_000;

/// Satu baris checklist pra-aktivasi. `detail` selalu statis agar tidak ada nilai
/// operator (apalagi secret) yang bocor ke log (R9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    /// Nama pemeriksaan (statis).
    pub name: &'static str,
    /// Lulus/tidak.
    pub passed: bool,
    /// Keterangan statis: `ok`, `missing`, `disabled`, `expired`, `engaged`, dst.
    pub detail: &'static str,
}

impl Check {
    fn new(name: &'static str, passed: bool, detail: &'static str) -> Self {
        Self {
            name,
            passed,
            detail,
        }
    }
}

/// Parity preflight↔live untuk satu intent: jalankan gate `decide` yang sama
/// dengan jalur live terhadap policy dari config. Mengembalikan daftar kode
/// reject (kosong = intent lulus gate). Loss hari ini dianggap 0 di sini —
/// pemeriksaan freshness/decimals/limits yang bisa diprediksi dari config+intent.
pub fn check_intent_against_policy(
    cfg: &LiveConfig,
    kill: &KillSwitch,
    intent: &flh_live::Intent,
    now_ms: u64,
) -> Vec<String> {
    match flh_live::decide(intent, &cfg.policy, kill, 0, now_ms) {
        Ok(()) => Vec::new(),
        Err(reasons) => reasons.iter().map(|r| r.code().to_string()).collect(),
    }
}

/// `true` hanya bila SELURUH pemeriksaan lulus (fail-closed).
pub fn is_ready(checks: &[Check]) -> bool {
    !checks.is_empty() && checks.iter().all(|c| c.passed)
}

/// Parse isi file kontrol kill switch (`FLH_KILL_SWITCH`).
///
/// Baris pertama yang tidak kosong dan bukan komentar:
/// - `disengaged <catatan approver>` → tidak engaged; catatan WAJIB (FR-10).
/// - `engaged [alasan]` → engaged.
/// - lainnya, kosong, atau `disengaged` tanpa catatan → engaged (fail-closed).
///
/// Teks kontrol tidak pernah di-echo ke alasan, sehingga isi file operator tidak
/// bocor ke log (R9).
pub fn kill_switch_from_control(text: &str) -> KillSwitch {
    let mut kill = KillSwitch::new();
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("");

    let mut parts = line.splitn(2, char::is_whitespace);
    let verb = parts.next().unwrap_or("");
    let note = parts.next().unwrap_or("").trim();

    match verb {
        "disengaged" if !note.is_empty() => {
            // Tidak engaged: alasan dikosongkan (tidak ada state engaged yang tersisa).
            kill.reason.clear();
        }
        "disengaged" => kill.engage("release rejected: approver note required (FR-10)"),
        "engaged" if note.is_empty() => kill.engage("engaged by operator (no reason recorded)"),
        "engaged" => kill.engage(note),
        "" => kill.engage("control file empty (fail-closed)"),
        _ => kill.engage("control state unrecognized (fail-closed)"),
    }
    kill
}

/// Budget kerugian harian (FR-07). Rollover per hari UTC; limit dan akumulasi wajib
/// memiliki `decimals` sama, jika tidak → error (tidak ada konversi diam-diam).
#[derive(Clone, Debug)]
pub struct DailyLossBudget {
    limit: Amount,
    spent_raw: u128,
    day_index: u64,
}

/// Kesalahan budget; semuanya fail-closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetError {
    /// `decimals` limit dan nilai loss berbeda.
    DecimalsMismatch,
    /// Persistensi sidecar loss gagal — stop fail-closed (bukan dianggap tercatat).
    PersistenceFailed,
    /// Akumulasi overflow `u128`.
    Overflow,
    /// Akumulasi melewati `daily_loss_limit`.
    Exceeded,
}

impl std::fmt::Display for BudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BudgetError::DecimalsMismatch => write!(f, "decimals mismatch (fail-closed)"),
            BudgetError::PersistenceFailed => {
                write!(f, "loss sidecar persistence failed (fail-closed)")
            }
            BudgetError::Overflow => write!(f, "daily loss accumulation overflow (fail-closed)"),
            BudgetError::Exceeded => write!(f, "daily_loss_limit exceeded (fail-closed)"),
        }
    }
}

impl std::error::Error for BudgetError {}

/// Indeks hari UTC dari epoch milidetik.
pub fn day_index(now_ms: u64) -> u64 {
    now_ms / MS_PER_DAY
}

impl DailyLossBudget {
    /// Budget baru untuk `limit`, dimulai pada hari dari `now_ms`.
    pub fn new(limit: Amount, now_ms: u64) -> Self {
        Self {
            limit,
            spent_raw: 0,
            day_index: day_index(now_ms),
        }
    }

    fn roll(&mut self, now_ms: u64) {
        let today = day_index(now_ms);
        if today != self.day_index {
            self.day_index = today;
            self.spent_raw = 0;
        }
    }

    /// Limit yang berlaku.
    pub fn limit(&self) -> Amount {
        self.limit
    }

    /// Total kerugian tercatat pada hari berjalan.
    pub fn spent_today(&mut self, now_ms: u64) -> Amount {
        self.roll(now_ms);
        Amount::new(self.spent_raw, self.limit.decimals())
    }

    /// Sisa budget hari berjalan (`raw`, satuan limit).
    pub fn remaining(&mut self, now_ms: u64) -> u128 {
        self.roll(now_ms);
        self.limit.raw().saturating_sub(self.spent_raw)
    }

    /// Catat kerugian nyata (mis. fee transaksi gagal, P-03). Kerugian SELALU dicatat
    /// lebih dulu, lalu bila total melewati limit → [`BudgetError::Exceeded`].
    pub fn observe_loss(&mut self, loss: &Amount, now_ms: u64) -> Result<(), BudgetError> {
        self.roll(now_ms);
        if loss.decimals() != self.limit.decimals() {
            return Err(BudgetError::DecimalsMismatch);
        }
        self.spent_raw = self
            .spent_raw
            .checked_add(loss.raw())
            .ok_or(BudgetError::Overflow)?;
        if self.spent_raw > self.limit.raw() {
            return Err(BudgetError::Exceeded);
        }
        Ok(())
    }

    /// `true` bila kerugian `loss` masih muat di budget hari berjalan.
    pub fn would_exceed(&mut self, loss: &Amount, now_ms: u64) -> Result<bool, BudgetError> {
        self.roll(now_ms);
        if loss.decimals() != self.limit.decimals() {
            return Err(BudgetError::DecimalsMismatch);
        }
        let total = self
            .spent_raw
            .checked_add(loss.raw())
            .ok_or(BudgetError::Overflow)?;
        Ok(total > self.limit.raw())
    }
}

/// Slippage dalam basis poin antara output yang diharapkan dan batas minimum leg
/// (`RouteLeg::min_out`). `None` bila decimals berbeda, `expected_out` nol, atau
/// `min_out > expected_out` (rute tidak masuk akal → fail-closed).
pub fn slippage_bps(expected_out: &Amount, min_out: &Amount) -> Option<u32> {
    if expected_out.decimals() != min_out.decimals() || expected_out.raw() == 0 {
        return None;
    }
    let diff = expected_out.raw().checked_sub(min_out.raw())?;
    let bps = diff.checked_mul(10_000)?.checked_div(expected_out.raw())?;
    Some(if bps > u128::from(u32::MAX) {
        u32::MAX
    } else {
        bps as u32
    })
}

/// `true` bila slippage rute masih dalam batas operator.
pub fn within_slippage(expected_out: &Amount, min_out: &Amount, max_bps: u32) -> bool {
    matches!(slippage_bps(expected_out, min_out), Some(bps) if bps <= max_bps)
}

/// Checklist pra-aktivasi live. Murni (tanpa I/O) agar dapat diuji; pemanggil
/// menyediakan konfigurasi, kill switch, dan waktu.
///
/// Tidak ada pemeriksaan yang "dianggap lulus": `cfg == None` membuat semua
/// pemeriksaan kebijakan gagal.
pub fn preflight(
    cfg: Option<&LiveConfig>,
    enable_flag: bool,
    kill: &KillSwitch,
    kill_configured: bool,
    now_ms: u64,
) -> Vec<Check> {
    let policy: Option<&PolicyConfig> = cfg.map(|c| &c.policy);

    let has = |f: fn(&PolicyConfig) -> bool| policy.map(f).unwrap_or(false);
    let (approval_id_ok, approval_fresh) = match cfg {
        Some(c) => (
            c.approval_id
                .as_deref()
                .map(|id| !id.trim().is_empty())
                .unwrap_or(false),
            matches!(c.approval_expires_ms, Some(exp) if now_ms < exp),
        ),
        None => (false, false),
    };

    let pin_ok = cfg
        .and_then(|c| c.signer_address.as_deref())
        .map(|a| {
            let t = a.trim();
            let hex = t
                .strip_prefix("0x")
                .or_else(|| t.strip_prefix("0X"))
                .unwrap_or(t);
            hex.len() == 40 && hex.chars().all(|c| c.is_ascii_hexdigit())
        })
        .unwrap_or(false);

    vec![
        Check::new(
            "config file present",
            cfg.is_some(),
            if cfg.is_some() { "ok" } else { "missing" },
        ),
        Check::new(
            "policy enabled",
            has(|p| p.enabled),
            if has(|p| p.enabled) { "ok" } else { "disabled" },
        ),
        Check::new(
            "min_net_profit set",
            has(|p| p.min_net_profit.is_some()),
            if has(|p| p.min_net_profit.is_some()) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "max_gas_or_compute set",
            has(|p| p.max_gas_or_compute.is_some()),
            if has(|p| p.max_gas_or_compute.is_some()) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "daily_loss_limit set",
            has(|p| p.daily_loss_limit.is_some()),
            if has(|p| p.daily_loss_limit.is_some()) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "max_slippage_bps set",
            has(|p| p.max_slippage_bps.is_some()),
            if has(|p| p.max_slippage_bps.is_some()) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "max_drawdown_bps set",
            has(|p| p.max_drawdown_bps.is_some()),
            if has(|p| p.max_drawdown_bps.is_some()) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "freshness_limit_ms set",
            has(|p| p.freshness_limit_ms.is_some()),
            if has(|p| p.freshness_limit_ms.is_some()) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "owner approval id present",
            approval_id_ok,
            if approval_id_ok { "ok" } else { "missing" },
        ),
        Check::new(
            "owner approval not expired",
            approval_fresh,
            if approval_fresh { "ok" } else { "expired" },
        ),
        Check::new(
            "external signer configured",
            cfg.map(|c| c.signer_endpoint_configured).unwrap_or(false),
            if cfg.map(|c| c.signer_endpoint_configured).unwrap_or(false) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "signer address pin configured",
            pin_ok,
            if pin_ok {
                "ok"
            } else {
                "missing (live.signer_address wajib)"
            },
        ),
        Check::new(
            "allowlisted rpc endpoint configured",
            cfg.map(|c| c.rpc_endpoint_id_configured).unwrap_or(false),
            if cfg.map(|c| c.rpc_endpoint_id_configured).unwrap_or(false) {
                "ok"
            } else {
                "missing"
            },
        ),
        Check::new(
            "kill switch control configured",
            kill_configured,
            if kill_configured { "ok" } else { "missing" },
        ),
        Check::new(
            "kill switch disengaged",
            !kill.engaged,
            if kill.engaged { "engaged" } else { "ok" },
        ),
        Check::new(
            "enable flag (FLH_EXECUTOR_ENABLE)",
            enable_flag,
            if enable_flag { "ok" } else { "off" },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LiveConfig;

    fn amount(raw: u128) -> Amount {
        Amount::new(raw, 6)
    }

    fn cfg() -> LiveConfig {
        LiveConfig {
            policy: PolicyConfig {
                enabled: true,
                min_net_profit: Some(amount(1_000_000)),
                max_slippage_bps: Some(50),
                max_gas_or_compute: Some(amount(2_000_000)),
                daily_loss_limit: Some(amount(100_000_000)),
                max_drawdown_bps: Some(1_000),
                freshness_limit_ms: Some(2_000),
            },
            approval_id: Some("ADR-FIXTURE".to_string()),
            approval_expires_ms: Some(2_000_000),
            signer_endpoint_configured: true,
            rpc_endpoint_id_configured: true,
            signer_address: Some("1111111111111111111111111111111111111111".to_string()),
        }
    }

    // ---------- kill switch control plane ----------

    #[test]
    fn control_disengaged_requires_approver_note() {
        assert!(!kill_switch_from_control("disengaged owner checked 2026-11-25").engaged);
        let kill = kill_switch_from_control("disengaged");
        assert!(kill.engaged, "disengaged tanpa catatan wajib fail-closed");
    }

    #[test]
    fn control_engaged_and_unknown_states_are_engaged() {
        let kill = kill_switch_from_control("engaged rpc provider incident");
        assert!(kill.engaged);
        assert!(kill.reason.contains("rpc provider incident"));
        assert!(kill_switch_from_control("").engaged);
        assert!(kill_switch_from_control("# hanya komentar\n").engaged);
        assert!(
            kill_switch_from_control("something-else").engaged,
            "kontrol tidak dikenal harus fail-closed"
        );
    }

    #[test]
    fn control_comments_are_skipped_before_the_state_line() {
        let kill = kill_switch_from_control("# catatan\n\n  disengaged audit-2026-11  \n");
        assert!(!kill.engaged);
    }

    // ---------- daily loss budget ----------

    #[test]
    fn budget_accumulates_and_rejects_when_exceeded() {
        let mut b = DailyLossBudget::new(amount(1_000), 0);
        assert_eq!(b.observe_loss(&amount(400), 0), Ok(()));
        assert_eq!(
            b.observe_loss(&amount(600), 0),
            Ok(()),
            "tepat di limit lulus"
        );
        assert_eq!(b.remaining(0), 0);
        assert_eq!(
            b.observe_loss(&amount(1), 0),
            Err(BudgetError::Exceeded),
            "melewati limit harus ditolak"
        );
        assert_eq!(
            b.spent_today(0),
            amount(1_001),
            "kerugian tetap tercatat walau melewati limit (P-03)"
        );
    }

    #[test]
    fn budget_rolls_over_on_utc_day_boundary() {
        let mut b = DailyLossBudget::new(amount(1_000), 0);
        b.observe_loss(&amount(900), 0).expect("masih dalam budget");
        assert_eq!(b.remaining(0), 100);
        // Hari berikutnya: budget penuh kembali.
        let next_day = MS_PER_DAY;
        assert_eq!(b.remaining(next_day), 1_000);
        assert_eq!(b.spent_today(next_day), amount(0));
    }

    #[test]
    fn budget_rejects_decimals_mismatch_and_overflow() {
        let mut b = DailyLossBudget::new(amount(1_000), 0);
        assert_eq!(
            b.observe_loss(&Amount::new(1, 18), 0),
            Err(BudgetError::DecimalsMismatch)
        );
        let mut huge = DailyLossBudget::new(Amount::new(u128::MAX, 6), 0);
        huge.observe_loss(&Amount::new(u128::MAX, 6), 0)
            .expect("limit maksimum");
        assert_eq!(
            huge.observe_loss(&Amount::new(1, 6), 0),
            Err(BudgetError::Overflow)
        );
    }

    #[test]
    fn budget_would_exceed_is_non_mutating() {
        let mut b = DailyLossBudget::new(amount(1_000), 0);
        assert_eq!(b.would_exceed(&amount(1_001), 0), Ok(true));
        assert_eq!(
            b.spent_today(0),
            amount(0),
            "cek tidak boleh menagih budget"
        );
        assert_eq!(b.would_exceed(&amount(500), 0), Ok(false));
    }

    // ---------- slippage ----------

    #[test]
    fn slippage_bps_is_computed_on_fixed_point() {
        // 10_000 → 9_950 = 50 bps.
        assert_eq!(slippage_bps(&amount(10_000), &amount(9_950)), Some(50));
        assert_eq!(slippage_bps(&amount(10_000), &amount(10_000)), Some(0));
        assert!(within_slippage(&amount(10_000), &amount(9_950), 50));
        assert!(
            !within_slippage(&amount(10_000), &amount(9_900), 50),
            "100 bps melebihi batas 50 bps"
        );
    }

    #[test]
    fn slippage_rejects_impossible_or_mismatched_inputs() {
        assert_eq!(
            slippage_bps(&amount(0), &amount(0)),
            None,
            "nol tidak valid"
        );
        assert_eq!(
            slippage_bps(&amount(100), &amount(101)),
            None,
            "min_out > expected_out tidak masuk akal"
        );
        assert_eq!(
            slippage_bps(&amount(100), &Amount::new(99, 18)),
            None,
            "decimals berbeda harus ditolak"
        );
    }

    // ---------- preflight ----------

    #[test]
    fn preflight_ready_only_when_everything_is_configured() {
        let c = cfg();
        let kill = KillSwitch::new();
        let checks = preflight(Some(&c), true, &kill, true, 1_000);
        assert!(is_ready(&checks), "semua terisi → READY: {checks:?}");
        assert_eq!(checks.len(), 16);
    }

    #[test]
    fn preflight_without_config_fails_all_policy_checks() {
        let kill = KillSwitch::new();
        let checks = preflight(None, false, &kill, false, 0);
        assert!(!is_ready(&checks));
        assert!(checks.iter().filter(|c| !c.passed).count() >= 10);
    }

    #[test]
    fn preflight_rejects_expired_approval_and_engaged_kill_switch() {
        let c = cfg();
        let expired = preflight(Some(&c), true, &KillSwitch::new(), true, 2_000_000);
        assert!(
            !is_ready(&expired),
            "approval tepat di expiry = kedaluwarsa"
        );

        let mut kill = KillSwitch::new();
        kill.engage("operator pause");
        let engaged = preflight(Some(&c), true, &kill, true, 1_000);
        assert!(!is_ready(&engaged));
    }

    #[test]
    fn preflight_requires_slippage_and_daily_loss_limits() {
        let mut c = cfg();
        c.policy.max_slippage_bps = None;
        c.policy.daily_loss_limit = None;
        c.policy.max_drawdown_bps = None;
        let checks = preflight(Some(&c), true, &KillSwitch::new(), true, 1_000);
        assert!(!is_ready(&checks));
        let failed: Vec<_> = checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| c.name)
            .collect();
        assert!(failed.contains(&"max_slippage_bps set"));
        assert!(failed.contains(&"daily_loss_limit set"));
        assert!(failed.contains(&"max_drawdown_bps set"));
    }

    #[test]
    fn preflight_details_never_contain_operator_values() {
        let c = cfg();
        let checks = preflight(Some(&c), true, &KillSwitch::new(), true, 1_000);
        for check in &checks {
            assert!(
                !check.detail.contains("ADR-FIXTURE") && !check.detail.contains("100000000"),
                "detail harus statis: {check:?}"
            );
        }
    }

    #[test]
    fn intent_parity_valid_passes_and_decimals_mismatch_fails() {
        let c = cfg();
        let intent = flh_live::Intent {
            id: "cand-1".to_string(),
            chain_id: 11_155_111,
            receiver: vec![0x11; 20],
            selector: [0xde, 0xad, 0xbe, 0xef],
            token: vec![0x22; 20],
            amount_raw: 1_000_000_000,
            asset_decimals: 6,
            native_decimals: 6,
            est_net_profit: amount(5_000_000),
            gas_limit: 21_000,
            max_fee_per_gas: 10,
            max_priority_fee_per_gas: 5,
            expiry_ms: 2_000_000,
            snapshot_ms: 999_000,
        };
        assert!(
            check_intent_against_policy(&c, &KillSwitch::new(), &intent, 1_000_000).is_empty(),
            "intent fixture valid harus lolos parity"
        );
        let mut bad = intent.clone();
        bad.native_decimals = 18;
        let codes = check_intent_against_policy(&c, &KillSwitch::new(), &bad, 1_000_000);
        assert!(codes.iter().any(|x| x == "native_decimals"), "{codes:?}");
    }

    #[test]
    fn preflight_requires_signer_pin() {
        let mut c = cfg();
        c.signer_address = None;
        let checks = preflight(Some(&c), true, &KillSwitch::new(), true, 1_000);
        assert!(!is_ready(&checks));
        assert!(
            checks
                .iter()
                .any(|c| c.name == "signer address pin configured" && !c.passed),
            "check pin harus gagal saat signer_address kosong"
        );
    }
}
