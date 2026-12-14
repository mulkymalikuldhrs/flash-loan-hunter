//! Loop autonomous `flh-executor --live`.
//! Loop autonomous `flh-executor --live`.
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8/§6.3.9 (broadcaster),
//! §8.1 (signer terpisah; AI tidak memegang key), FR-06/FR-07/FR-09/FR-13,
//! R1 (default mati), R9 (tanpa secret di log).
//! Semua keputusan angka (limit, fee, gas) datang dari `[PolicyConfig]` dan
//! `[Intent]` milik operator. Tidak ada default optimistis: limit `None` →
//! reject. Loop tidak pernah memilih venue atau endpoint sendiri.

#![forbid(unsafe_code)]

/// Tulis satu baris ke stdout tanpa panic bila pipe tertutup (EPIPE):
/// kegagalan tulis diabaikan; loop panjang tidak boleh abort di print.
macro_rules! logln {
    () => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout().lock());
    }};
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout().lock(), $($arg)*);
    }};
}

use crate::config::LiveConfig;
use crate::guard;
use flh_domain::Amount;
use flh_live::{
    append_ledger, execute_with_ledger, ChainBridge, GuardedBridge, LiveError, Outcome,
    ProcessBridge,
};
use flh_risk_policy::KillSwitch;
use std::collections::BTreeSet;
use std::io::Write as _;
use std::time::{Duration, SystemTime};

/// Waktu sekarang sebagai milidetik sejak epoch.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Parse `FLH_DRY_RUN`: tidak diset = dry-run (aman, default); hanya
/// `0`/`false` eksplisit yang mengizinkan submit; nilai lain tidak valid
/// (`None` → pemanggil menolak start, fail-closed).
fn parse_dry_run(value: Option<&str>) -> Option<bool> {
    match value {
        None => Some(true),
        Some("1" | "true") => Some(true),
        Some("0" | "false") => Some(false),
        Some(_) => None,
    }
}

/// Parse env numerik: tidak diset → default; diset tapi invalid/kosong/overflow
/// → `None` (pemanggil menolak start, tidak diam-diam memakai default lain).
fn parse_env_u64(value: Option<&str>, default: u64) -> Option<u64> {
    match value {
        None => Some(default),
        Some(v) => v.parse().ok(),
    }
}

/// Escape string untuk field JSON yang dirakit manual di ledger.
fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    for c in input.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// ID untuk dicetak: karakter kontrol diganti `?`, lalu diredaksi.
fn display_id(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect();
    flh_telemetry::Redactor::redact(&cleaned)
}

/// Kill switch dari satu path file kontrol; tak terbaca → engaged (fail-closed).
fn kill_from_path(path: &std::path::Path) -> KillSwitch {
    match std::fs::read_to_string(path) {
        Ok(text) => guard::kill_switch_from_control(&text),
        Err(_) => {
            let mut kill = KillSwitch::new();
            kill.engage("kill switch control unreadable (fail-closed)");
            kill
        }
    }
}

/// Aksi kontrol shutdown dari file kontrol (bukan signal OS).
#[derive(Debug, PartialEq)]
enum ShutdownControl {
    Continue,
    Stop,
    Reconcile,
}

fn shutdown_control(path: Option<&std::ffi::OsStr>) -> Option<ShutdownControl> {
    match path {
        None => None,
        Some(p) => match std::fs::read_to_string(p) {
            Ok(text) => {
                let first = text
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                Some(
                    if matches!(
                        first.as_str(),
                        "disengaged" | "continue" | "0" | "false" | "ok"
                    ) {
                        ShutdownControl::Continue
                    } else if matches!(first.as_str(), "shutdown" | "engaged" | "1" | "true") {
                        ShutdownControl::Stop
                    } else {
                        // Fail-closed: kontrol rusak/tak diketahui → hentikan + reconcile.
                        ShutdownControl::Reconcile
                    },
                )
            }
            Err(_) => Some(ShutdownControl::Reconcile),
        },
    }
}

/// Baca ulang kill switch per siklus (runtime): env tidak diset → pakai snapshot
/// startup; file tak terbaca → engaged.
fn fresh_kill_switch(startup: &KillSwitch) -> KillSwitch {
    match std::env::var_os("FLH_KILL_SWITCH") {
        None => startup.clone(),
        Some(p) => kill_from_path(std::path::Path::new(&p)),
    }
}

/// Akunasi loss konservatif: saturating (overflow tetap ke atas, bukan wrap ke
/// nol). Dipakai untuk no-receipt/pending saat tx mungkin sudah masuk (P-02).
fn conservative_loss_add(loss_today: u128, max_cost: u128) -> u128 {
    loss_today.saturating_add(max_cost)
}

/// Sidecar akunasi loss: `day_index spent_raw limit_raw limit_decimals`.
fn loss_sidecar_path(ledger: &str) -> String {
    format!("{ledger}.loss")
}

fn write_loss_sidecar(
    path: &str,
    budget: &mut guard::DailyLossBudget,
    now_ms: u64,
) -> std::io::Result<()> {
    let spent = budget.spent_today(now_ms);
    let limit = budget.limit();
    let line = format!(
        "{} {} {} {}\n",
        guard::day_index(now_ms),
        spent.raw(),
        limit.raw(),
        limit.decimals()
    );
    // Tulis atomik: tmp + sync + rename, agar crash di tengah tulis tidak
    // meninggalkan sidecar terpotong yang terbaca sebagai budget segar.
    let tmp = format!("{path}.tmp");
    {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp)?;
        f.write_all(line.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

fn read_loss_sidecar(path: &str) -> Option<(u64, u128, u128, u8)> {
    let text = std::fs::read_to_string(path).ok()?;
    let toks: Vec<&str> = text.split_whitespace().collect();
    if toks.len() != 4 {
        return None;
    }
    Some((
        toks[0].parse().ok()?,
        toks[1].parse().ok()?,
        toks[2].parse().ok()?,
        toks[3].parse().ok()?,
    ))
}

/// Rebuild budget dari sidecar bila hari & limit masih sama; `None` bila
/// persisten sudah terlampaui (fail-closed). Rollover/config berubah -> fresh 0.
fn restore_budget(limit: Amount, now_ms: u64, sidecar: &str) -> Option<guard::DailyLossBudget> {
    let mut budget = guard::DailyLossBudget::new(limit, now_ms);
    // Sidecar ada tapi korup/terpotong → None (pemanggil STOP fail-closed),
    // bukan budget segar 0.
    if std::path::Path::new(sidecar).exists() && read_loss_sidecar(sidecar).is_none() {
        return None;
    }
    let Some((day, spent, lim_raw, lim_dec)) = read_loss_sidecar(sidecar) else {
        return Some(budget);
    };
    let cur = guard::day_index(now_ms);
    let cur_limit = budget.limit();
    if day != cur || lim_raw != cur_limit.raw() || lim_dec != cur_limit.decimals() {
        return Some(budget);
    }
    match budget.observe_loss(&Amount::new(spent, cur_limit.decimals()), now_ms) {
        Ok(()) => Some(budget),
        Err(guard::BudgetError::Exceeded) | Err(guard::BudgetError::Overflow) => None,
        Err(guard::BudgetError::DecimalsMismatch) => None,
        Err(guard::BudgetError::PersistenceFailed) => None,
    }
}

fn current_loss(
    budget: &mut Option<guard::DailyLossBudget>,
    unbounded: &mut u128,
    now_ms: u64,
) -> u128 {
    match budget {
        Some(b) => b.spent_today(now_ms).raw(),
        None => *unbounded,
    }
}

fn record_loss(
    budget: &mut Option<guard::DailyLossBudget>,
    unbounded: &mut u128,
    amount: &Amount,
    now_ms: u64,
    sidecar: &str,
) -> Result<(), guard::BudgetError> {
    match budget {
        Some(b) => {
            b.observe_loss(amount, now_ms)?;
            // Gagal persist = STOP fail-closed: loss sesi ini tidak boleh
            // hilang diam-diam saat restart.
            write_loss_sidecar(sidecar, b, now_ms)
                .map_err(|_| guard::BudgetError::PersistenceFailed)?;
            Ok(())
        }
        None => {
            *unbounded = conservative_loss_add(*unbounded, amount.raw());
            Ok(())
        }
    }
}

/// Lock single-instance per file ledger (`<ledger>.lock`, create_new):
/// instance kedua pada ledger yang sama ditolak sebelum bridge/ledger disentuh.
/// Lock tertinggal setelah crash harus dihapus manual oleh operator setelah
/// memastikan tidak ada proses lain — jangan dihapus membabi buta.
struct InstanceLock {
    path: String,
}

impl InstanceLock {
    fn acquire(ledger: &str) -> Result<Self, ()> {
        let path = format!("{ledger}.lock");
        match std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
        {
            Ok(mut f) => {
                let _ = writeln!(f, "{}", std::process::id());
                Ok(Self { path })
            }
            Err(_) => Err(()),
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Stop butuh reconcile operator: ledger pending, replacement/hash hilang, atau
/// budget loss persisten terlampaui.
const EXIT_RECONCILE: i32 = 4;

/// Exit code sesi: 0 bersih, 2 kegagalan/fail-closed, 3 ada reject kebijakan.
fn session_exit_code(error: bool, rejected: bool) -> i32 {
    if error {
        2
    } else if rejected {
        3
    } else {
        0
    }
}

/// Jalankan loop dengan bridge yang sudah tersedia.
pub fn run_live(cfg: &LiveConfig, kill: &KillSwitch, kill_configured: bool) -> i32 {
    let checks = guard::preflight(Some(cfg), true, kill, kill_configured, now_ms());
    if !guard::is_ready(&checks) {
        for check in &checks {
            if !check.passed {
                logln!("LIVE REFUSED: {} -- {}", check.name, check.detail);
            }
        }
        logln!("LIVE REFUSED: preflight belum lulus (fail-closed).");
        return 2;
    }

    let intent_file = match std::env::var("FLH_INTENT_FILE") {
        Ok(v) if !v.is_empty() => v,
        _ => {
            logln!("LIVE REFUSED: FLH_INTENT_FILE tidak diset (fail-closed).");
            return 2;
        }
    };
    let bridge_cmd = match std::env::var("FLH_BRIDGE_CMD") {
        Ok(v) if !v.is_empty() => v,
        _ => {
            logln!("LIVE REFUSED: FLH_BRIDGE_CMD tidak diset (tidak ada RPC/signer).");
            return 2;
        }
    };
    let ledger_file = match std::env::var("FLH_LEDGER_FILE") {
        Ok(v) if !v.is_empty() => v,
        Ok(_) => {
            logln!("LIVE REFUSED: FLH_LEDGER_FILE kosong (fail-closed).");
            return 2;
        }
        Err(_) => "flh-ledger.jsonl".to_string(),
    };
    let dry_run = match parse_dry_run(std::env::var("FLH_DRY_RUN").ok().as_deref()) {
        Some(v) => v,
        None => {
            logln!(
                "LIVE REFUSED: FLH_DRY_RUN tidak valid (pakai 1/true untuk dry-run, 0/false untuk submit)."
            );
            return 2;
        }
    };
    let poll_ms = match parse_env_u64(std::env::var("FLH_POLL_MS").ok().as_deref(), 1_000) {
        Some(v) => v.max(100),
        None => {
            logln!("LIVE REFUSED: FLH_POLL_MS tidak valid (fail-closed).");
            return 2;
        }
    };
    let receipt_polls = match parse_env_u64(std::env::var("FLH_RECEIPT_POLLS").ok().as_deref(), 5) {
        Some(v) => v.max(1) as usize,
        None => {
            logln!("LIVE REFUSED: FLH_RECEIPT_POLLS tidak valid (fail-closed).");
            return 2;
        }
    };
    let max_cycles = match parse_env_u64(std::env::var("FLH_MAX_CYCLES").ok().as_deref(), 0) {
        Some(v) => v,
        None => {
            logln!("LIVE REFUSED: FLH_MAX_CYCLES tidak valid (fail-closed).");
            return 2;
        }
    };

    let _instance_lock = match InstanceLock::acquire(&ledger_file) {
        Ok(g) => g,
        Err(_) => {
            logln!("LIVE REFUSED: instance lain memegang lock ledger (fail-closed).");
            return 2;
        }
    };

    logln!(
        "LIVE START: mode={} poll={}ms",
        if dry_run { "dry-run" } else { "SUBMIT" },
        poll_ms
    );

    let bridge = match ProcessBridge::spawn(&bridge_cmd) {
        Ok(b) => b,
        Err(err) => {
            logln!("LIVE REFUSED: bridge gagal: {err}");
            return 2;
        }
    };

    let mut bridge = {
        let mut inner = bridge;
        inner.set_expected_signer(cfg.signer_address.clone());
        GuardedBridge::new(inner)
    };

    // Recover ledger state at startup.
    let ledger_state = match flh_live::recover_ledger(&ledger_file) {
        Ok(flh_live::Recovery::Resume(state)) => {
            logln!("LIVE: ledger ready (resume).");
            state
        }
        Ok(flh_live::Recovery::StopPending(state)) => {
            logln!(
                "LIVE STOP: ledger pending {} (tanpa blind resend; operator reconcile)",
                state.pending.iter().cloned().collect::<Vec<_>>().join(",")
            );
            return EXIT_RECONCILE;
        }
        Ok(flh_live::Recovery::Refuse(state)) => {
            logln!(
                "LIVE REFUSED: ledger invalid {} baris (fail-closed)",
                state.invalid
            );
            return 2;
        }
        Err(err) => {
            logln!("LIVE REFUSED: ledger reconcile failed: {err}");
            return 2;
        }
    };
    // Post-recovery: cek replacement/reorg pada entri submit terbaru.
    if let Err(code) = check_replacement(&mut bridge, &ledger_state, now_ms()) {
        return code;
    }

    let mut handled: BTreeSet<String> = BTreeSet::new();
    let loss_sidecar = loss_sidecar_path(&ledger_file);
    let mut budget: Option<guard::DailyLossBudget> = match cfg.policy.daily_loss_limit {
        Some(limit) => {
            match restore_budget(limit, now_ms(), &loss_sidecar) {
                Some(b) => Some(b),
                None => {
                    logln!("LIVE STOP: loss budget persisten sudah terlampaui (perlu reconcile/operator).");
                    return EXIT_RECONCILE;
                }
            }
        }
        None => None,
    };
    let mut unbounded_loss: u128 = 0;
    let mut cycles: u64 = 0;
    let mut metrics = flh_telemetry::MetricsSink::new();
    let mut session_error = false;
    let mut session_rejected = false;

    let shutdown_path = std::env::var_os("FLH_SHUTDOWN_SWITCH");

    loop {
        if let Some(control) = shutdown_control(shutdown_path.as_deref()) {
            match control {
                ShutdownControl::Continue => {}
                ShutdownControl::Stop => {
                    logln!("LIVE STOP: shutdown requested (control file).");
                    logln!("LIVE METRICS total={}", metrics.total());
                    return 0;
                }
                ShutdownControl::Reconcile => {
                    logln!("LIVE STOP: shutdown control tidak diketahui/tidak terbaca (perlu reconcile/operator).");
                    logln!("LIVE METRICS total={}", metrics.total());
                    return EXIT_RECONCILE;
                }
            }
        }
        let current_kill = fresh_kill_switch(kill);
        if current_kill.engaged {
            metrics.increment(flh_telemetry::KILL_SWITCH_TRIGGERS);
            logln!("LIVE STOP: kill switch engaged (runtime re-read).");
            logln!("LIVE METRICS total={}", metrics.total());
            return session_exit_code(session_error, session_rejected);
        }
        if let Some(exp) = cfg.approval_expires_ms {
            if now_ms() >= exp {
                logln!("LIVE STOP: owner approval expired (fail-closed).");
                return session_exit_code(session_error, session_rejected);
            }
        }
        cycles += 1;

        let text = match std::fs::read_to_string(&intent_file) {
            Ok(t) => t,
            Err(_) => {
                logln!("LIVE: intent file belum terbaca; menunggu.");
                String::new()
            }
        };

        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let value = match flh_live::json::parse(line) {
                Ok(v) => v,
                Err(_) => {
                    logln!("LIVE: baris intent bukan JSON; dilewati (fail-closed).");
                    continue;
                }
            };
            let intent = match flh_live::parse_intent(&value) {
                Ok(i) => i,
                Err(err) => {
                    logln!("LIVE: intent tidak valid ({err}); dilewati.");
                    continue;
                }
            };
            if handled.contains(&intent.id) {
                continue;
            }
            handled.insert(intent.id.clone());

            match execute_with_ledger(
                &mut bridge,
                &intent,
                &cfg.policy,
                &current_kill,
                current_loss(&mut budget, &mut unbounded_loss, now_ms()),
                now_ms(),
                dry_run,
                receipt_polls,
                0,
                &ledger_file,
            ) {
                Ok(Outcome::Planned {
                    signing_hash,
                    max_cost_raw,
                }) => {
                    logln!(
                        "LIVE PLAN {}: hash={} max_cost={} (tidak ditandatangani)",
                        display_id(&intent.id),
                        signing_hash,
                        max_cost_raw
                    );
                }
                Ok(Outcome::Submitted {
                    tx_hash,
                    gas_used,
                    cost_raw,
                    success,
                }) => {
                    metrics.increment(flh_telemetry::SUBMISSION_STATUS);
                    if !success {
                        metrics.increment(flh_telemetry::FAILED_ATTEMPT_COST);
                        if let Err(e) = record_loss(
                            &mut budget,
                            &mut unbounded_loss,
                            &Amount::new(cost_raw, intent.native_decimals),
                            now_ms(),
                            &loss_sidecar,
                        ) {
                            logln!("LIVE STOP: loss accounting berhenti (fail-closed): {e}");
                            return 2;
                        }
                    }
                    let total = current_loss(&mut budget, &mut unbounded_loss, now_ms());
                    logln!(
                        "LIVE SENT {}: tx={} gas={} cost={} success={} total_loss={}",
                        display_id(&intent.id),
                        tx_hash,
                        gas_used,
                        cost_raw,
                        success,
                        total
                    );
                }
                Err(LiveError::Rejected(reasons)) => {
                    session_rejected = true;
                    metrics.increment(flh_telemetry::REJECT_COUNT);
                    let codes: Vec<&str> = reasons.iter().map(|r| r.code()).collect();
                    let joined = codes.join(",");
                    logln!("LIVE REJECT {}: {}", display_id(&intent.id), joined);
                    let line = format!(
                        r#"{{"ts_ms":{}, "intent": "{}", "outcome": "rejected", "detail": "{}", "cost_raw": {}}}"#,
                        now_ms(),
                        json_escape(&intent.id),
                        json_escape(&joined),
                        0
                    );
                    if append_ledger(&ledger_file, &line).is_err() {
                        logln!("LIVE STOP: ledger append gagal (fail-closed).");
                        return 2;
                    }
                }
                Err(LiveError::NoReceipt(_)) => {
                    session_error = true;
                    metrics.increment(flh_telemetry::FAILED_ATTEMPT_COST);
                    // Tx mungkin sudah masuk tapi belum final (P-02). Akunasi
                    // konservatif sampai batas max cost; jangan anggap gratis.
                    let max_cost = intent.gas_limit.saturating_mul(intent.max_fee_per_gas);
                    if let Err(e) = record_loss(
                        &mut budget,
                        &mut unbounded_loss,
                        &Amount::new(max_cost, intent.native_decimals),
                        now_ms(),
                        &loss_sidecar,
                    ) {
                        logln!("LIVE STOP: loss accounting berhenti (fail-closed): {e}");
                        return 2;
                    }
                    let total = current_loss(&mut budget, &mut unbounded_loss, now_ms());
                    logln!(
                        "LIVE PENDING {}: no-receipt; conservative loss+={} total_loss={}",
                        display_id(&intent.id),
                        max_cost,
                        total
                    );
                    let line = format!(
                        r#"{{"ts_ms":{}, "intent": "{}", "outcome": "error", "detail": "no-receipt/pending", "cost_raw": {}}}"#,
                        now_ms(),
                        json_escape(&intent.id),
                        max_cost
                    );
                    if append_ledger(&ledger_file, &line).is_err() {
                        logln!("LIVE STOP: ledger append gagal (fail-closed).");
                        return 2;
                    }
                }
                Err(err) => {
                    session_error = true;
                    metrics.increment(flh_telemetry::REJECT_COUNT);
                    logln!(
                        "LIVE ERROR {}: {}",
                        display_id(&intent.id),
                        flh_telemetry::Redactor::redact(&err.to_string())
                    );
                    let line = format!(
                        r#"{{"ts_ms":{}, "intent": "{}", "outcome": "error", "detail": "see-stderr", "cost_raw": {}}}"#,
                        now_ms(),
                        json_escape(&intent.id),
                        0
                    );
                    if append_ledger(&ledger_file, &line).is_err() {
                        logln!("LIVE STOP: ledger append gagal (fail-closed).");
                        return 2;
                    }
                }
            }
        }

        if max_cycles > 0 && cycles >= max_cycles {
            logln!("LIVE STOP: batas siklus tercapai ({max_cycles}).");
            logln!("LIVE METRICS total={}", metrics.total());
            return session_exit_code(session_error, session_rejected);
        }
        std::thread::sleep(Duration::from_millis(poll_ms));
    }
}

/// Cek submit recent: query tx per nonce. Kalau hash berbeda/hilang,
/// stop tanpa blind resend. Ini jembatan M-04 replacement/reorg.
fn check_replacement<B: ChainBridge>(
    bridge: &mut B,
    state: &flh_live::LedgerSummary,
    now: u64,
) -> Result<(), i32> {
    for (id, hash) in &state.hashes {
        let (Some(nonce), Some(submitted_at)) = (state.nonces.get(id), state.submitted_at.get(id))
        else {
            logln!(
                "LIVE STOP: submit {} tanpa metadata nonce/waktu; operator reconcile",
                display_id(id)
            );
            return Err(EXIT_RECONCILE);
        };
        if now.saturating_sub(*submitted_at) > REORG_WINDOW_MS {
            continue;
        }
        match bridge.nonce_tx(*nonce) {
            Ok(Some(current)) if !current.eq_ignore_ascii_case(hash) => {
                logln!(
                    "LIVE STOP: replacement/reorg {} nonce={} hash={} -> {}",
                    display_id(id),
                    nonce,
                    hash,
                    current
                );
                return Err(EXIT_RECONCILE);
            }
            Ok(Some(_)) => {}
            Ok(None) => {
                logln!(
                    "LIVE STOP: submit {} hilang dari pending/latest; operator reconcile",
                    display_id(id)
                );
                return Err(EXIT_RECONCILE);
            }
            Err(err) => {
                logln!("LIVE REFUSED: query nonce gagal ({}): {err}", id);
                return Err(2);
            }
        }
    }
    Ok(())
}

const REORG_WINDOW_MS: u64 = 120_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conservative_loss_add_saturates_without_wrapping() {
        assert_eq!(conservative_loss_add(0, 100), 100);
        assert_eq!(conservative_loss_add(5, 7), 12);
        assert_eq!(conservative_loss_add(u128::MAX, 1), u128::MAX);
    }

    #[test]
    fn instance_lock_blocks_second_and_releases_on_drop() {
        let ledger = loss_sidecar_tmp("lockcheck");
        let _ = std::fs::remove_file(format!("{ledger}.lock"));
        let first = InstanceLock::acquire(&ledger).expect("lock pertama");
        assert!(InstanceLock::acquire(&ledger).is_err());
        drop(first);
        let second = InstanceLock::acquire(&ledger).expect("lock bebas setelah drop");
        drop(second);
    }

    #[test]
    fn dry_run_defaults_true_and_rejects_garbage() {
        assert_eq!(parse_dry_run(None), Some(true));
        assert_eq!(parse_dry_run(Some("1")), Some(true));
        assert_eq!(parse_dry_run(Some("true")), Some(true));
        assert_eq!(parse_dry_run(Some("0")), Some(false));
        assert_eq!(parse_dry_run(Some("false")), Some(false));
        assert_eq!(parse_dry_run(Some("")), None);
        assert_eq!(parse_dry_run(Some("banana")), None);
        assert_eq!(parse_dry_run(Some("yes")), None);
    }

    #[test]
    fn env_u64_strict_and_json_escape_and_kill_file() {
        assert_eq!(parse_env_u64(None, 5), Some(5));
        assert_eq!(parse_env_u64(Some("7"), 5), Some(7));
        assert_eq!(parse_env_u64(Some(""), 5), None);
        assert_eq!(parse_env_u64(Some("abc"), 5), None);
        assert_eq!(parse_env_u64(Some("-1"), 5), None);
        assert_eq!(json_escape("a\"b\\c\nd\te"), "a\\\"b\\\\c\\nd\\te");
        assert_eq!(json_escape("x\u{1}y"), "x\\u0001y");

        let p = loss_sidecar_tmp("kill");
        let _ = std::fs::remove_file(&p);
        assert!(kill_from_path(std::path::Path::new(&p)).engaged);
        std::fs::write(&p, "disengaged owner note\n").expect("write");
        assert!(!kill_from_path(std::path::Path::new(&p)).engaged);
        std::fs::write(&p, "engaged incident\n").expect("write");
        assert!(kill_from_path(std::path::Path::new(&p)).engaged);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn corrupt_loss_sidecar_stops_instead_of_resetting_budget() {
        let p = loss_sidecar_tmp("corrupt");
        std::fs::write(&p, "bukan angka sama sekali tambahan\n").expect("write");
        assert!(restore_budget(Amount::new(1000, 6), 0, &p).is_none());
        let _ = std::fs::remove_file(&p);
    }

    struct StubBridge {
        nonce_tx_result: Result<Option<String>, flh_live::BridgeError>,
    }

    impl ChainBridge for StubBridge {
        fn address(&mut self) -> Result<String, flh_live::BridgeError> {
            Ok("0x1111111111111111111111111111111111111111".to_string())
        }
        fn chain_id(&mut self) -> Result<u64, flh_live::BridgeError> {
            Ok(1)
        }
        fn nonce(&mut self, _address: &str) -> Result<u128, flh_live::BridgeError> {
            Ok(0)
        }
        fn sign_hash(
            &mut self,
            _hash: &[u8],
            _chain_id: u64,
        ) -> Result<flh_live::Signature, flh_live::BridgeError> {
            Err(flh_live::BridgeError::SpawnFailed)
        }
        fn send_raw(&mut self, _raw: &str) -> Result<String, flh_live::BridgeError> {
            Err(flh_live::BridgeError::SpawnFailed)
        }
        fn receipt(
            &mut self,
            _hash: &str,
        ) -> Result<Option<flh_live::Receipt>, flh_live::BridgeError> {
            Ok(None)
        }
        fn nonce_tx(&mut self, _nonce: u128) -> Result<Option<String>, flh_live::BridgeError> {
            self.nonce_tx_result.clone()
        }
    }

    fn state_with(hash: &str, full: bool) -> flh_live::LedgerSummary {
        let mut s = flh_live::LedgerSummary::default();
        s.hashes.insert("a".to_string(), hash.to_string());
        if full {
            s.nonces.insert("a".to_string(), 7);
            s.submitted_at.insert("a".to_string(), 1_000);
        }
        s
    }

    #[test]
    fn replacement_check_stops_on_mismatch_missing_and_metadata() {
        let mismatch = StubBridge {
            nonce_tx_result: Ok(Some("0xBB".to_string())),
        };
        let mut b = mismatch;
        assert_eq!(
            check_replacement(&mut b, &state_with("0xAA", true), 2_000),
            Err(EXIT_RECONCILE)
        );
        let mut b = StubBridge {
            nonce_tx_result: Ok(None),
        };
        assert_eq!(
            check_replacement(&mut b, &state_with("0xAA", true), 2_000),
            Err(EXIT_RECONCILE)
        );
        let mut b = StubBridge {
            nonce_tx_result: Ok(Some("0xAA".to_string())),
        };
        assert_eq!(
            check_replacement(&mut b, &state_with("0xAA", false), 2_000),
            Err(EXIT_RECONCILE)
        );
        assert_eq!(
            check_replacement(&mut b, &state_with("0xAA", true), 2_000),
            Ok(())
        );
        let mut b = StubBridge {
            nonce_tx_result: Err(flh_live::BridgeError::SpawnFailed),
        };
        assert_eq!(
            check_replacement(&mut b, &state_with("0xAA", true), 2_000),
            Err(2)
        );
    }

    fn loss_sidecar_tmp(tag: &str) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let p =
            std::env::temp_dir().join(format!("flh-loss-{tag}-{}-{nanos}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p.to_string_lossy().to_string()
    }

    #[test]
    fn loss_sidecar_roundtrip_and_restore() {
        let p = loss_sidecar_tmp("roundtrip");
        let limit = Amount::new(1000, 6);
        let mut b = guard::DailyLossBudget::new(limit, 0);
        b.observe_loss(&Amount::new(400, 6), 0).expect("observe");
        write_loss_sidecar(&p, &mut b, 0).expect("write");
        assert_eq!(read_loss_sidecar(&p), Some((0, 400, 1000, 6)));
        let mut restored = restore_budget(limit, 0, &p).expect("restore");
        assert_eq!(restored.spent_today(0).raw(), 400);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn restore_budget_fresh_on_day_or_limit_change() {
        let limit = Amount::new(1000, 6);
        let p = loss_sidecar_tmp("rollover");
        std::fs::write(
            &p,
            format!("{} 400 1000 6\n", crate::guard::day_index(0) + 1),
        )
        .expect("write");
        assert_eq!(
            restore_budget(limit, 0, &p)
                .expect("restore")
                .spent_today(0)
                .raw(),
            0
        );
        std::fs::write(&p, format!("{} 400 999 6\n", crate::guard::day_index(0))).expect("write");
        assert_eq!(
            restore_budget(limit, 0, &p)
                .expect("restore")
                .spent_today(0)
                .raw(),
            0
        );
        std::fs::write(&p, format!("{} 5000 1000 6\n", crate::guard::day_index(0))).expect("write");
        assert!(restore_budget(limit, 0, &p).is_none());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn session_exit_code_reflects_reject_and_error() {
        assert_eq!(session_exit_code(false, false), 0, "bersih");
        assert_eq!(session_exit_code(false, true), 3, "reject kebijakan");
        assert_eq!(session_exit_code(true, false), 2, "error/fail-closed");
        assert_eq!(session_exit_code(true, true), 2, "error menang atas reject");
    }

    #[test]
    fn shutdown_control_parsing_and_fail_closed() {
        use std::ffi::OsStr;
        assert_eq!(shutdown_control(None), None);
        let p = loss_sidecar_tmp("shutdown");
        std::fs::write(&p, "shutdown\n").expect("write");
        assert_eq!(
            shutdown_control(Some(OsStr::new(&p))),
            Some(ShutdownControl::Stop)
        );
        std::fs::write(&p, "disengaged owner note\n").expect("write");
        assert_eq!(
            shutdown_control(Some(OsStr::new(&p))),
            Some(ShutdownControl::Continue)
        );
        let _ = std::fs::remove_file(&p);
        assert_eq!(
            shutdown_control(Some(OsStr::new(&p))),
            Some(ShutdownControl::Reconcile)
        );
        std::fs::write(&p, "garbage\n").expect("write");
        assert_eq!(
            shutdown_control(Some(OsStr::new(&p))),
            Some(ShutdownControl::Reconcile)
        );
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn run_live_refuses_without_signer_pin() {
        let text = "\
policy.enabled = true
policy.min_net_profit = 1000000:6
policy.max_gas_or_compute = 2000000:6
policy.daily_loss_limit = 100000000:6
policy.max_slippage_bps = 50
policy.freshness_limit_ms = 2000
live.approval_id = ADR-FIXTURE
live.approval_expires_ms = 4102444800000
live.signer_endpoint = unix:///tmp/flh-signer.sock
live.rpc_endpoint_id = fixture-allowlist-id
";
        let cfg = crate::config::parse(text).expect("config tanpa pin harus valid secara sintaks");
        let code = run_live(&cfg, &KillSwitch::new(), true);
        assert_eq!(code, 2, "preflight tanpa signer pin harus REFUSED exit 2");
    }
}
