//! Entry point bin `flh-executor` — disabled by default (§6.4, FR-13, §8.1).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa...`) §6.4, FR-13, §8.1, R1 (tidak ada
//! transaksi live), R9 (tidak ada secret di log).
//!
//! Perilaku:
//! - Baca presence `FLH_EXECUTOR_CONFIG` dan flag `FLH_EXECUTOR_ENABLE` — **nilai path/config
//!   tidak pernah dicetak** (R9/§7.2: tidak ada secret di repo/log/artefak).
//! - Sumber kill switch runtime `FLH_KILL_SWITCH` (FR-13) kini TERSAMBUNG: file kontrol
//!   dibaca setiap start; hilang/tidak dikenal → engaged (fail-closed).
//! - Panggil `should_start(cfg_present, enable_flag, kill_engaged)`.
//! - Saat menolak: cetak `EXECUTOR REFUSED: <alasan> (blueprint §6.4 disabled-by-default)`
//!   lalu keluar dengan exit code 2.
//! - Saat diizinkan tanpa `--live`: keluar 0 dengan catatan eksplisit.
//! - Saat diizinkan dengan `--live`: loop `runner::run_live` berjalan — gate, bentuk
//!   transaksi EIP-1559, tanda tangan lewat bridge proses terpisah (§8.1), kirim,
//!   receipt, ledger. Default `FLH_DRY_RUN=1` (tidak menandatangani).
//!
//! Mode `--preflight`: mencetak checklist pra-aktivasi live (16 pemeriksaan) dan keluar 0
//! hanya bila SEMUA lulus; selain itu exit 2. Preflight tidak menandatangani, tidak
//! menghubungi jaringan, dan tidak membuka key — ia hanya memeriksa kelengkapan keputusan
//! owner (limit, approval, signer terpisah, endpoint allowlist, kill switch).

#![forbid(unsafe_code)]

/// Tulis satu baris ke stdout tanpa panic bila pipe tertutup (EPIPE).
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

use flh_executor::{config, guard, should_start, StartReason};

/// Flag enable eksplisit; nilai tidak pernah dicetak (bukan secret, tetap R9).
fn enable_flag() -> bool {
    match std::env::var("FLH_EXECUTOR_ENABLE") {
        Ok(value) => matches!(
            value.as_str(),
            "1" | "true" | "TRUE" | "True" | "yes" | "YES" | "on" | "ON"
        ),
        Err(_) => false,
    }
}

/// Waktu sekarang (epoch ms). Bila jam sistem tidak masuk akal → 0 (fail-closed:
/// approval dianggap kedaluwarsa).
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Muat kill switch dari file kontrol. `kill_configured` = env diisi DAN file terbaca.
///
/// Tidak pernah mencetak path, isi, atau alasan dari file (R9).
fn load_kill_switch() -> (flh_risk_policy::KillSwitch, bool) {
    match std::env::var_os("FLH_KILL_SWITCH") {
        // Tidak engaged di sini agar perilaku default yang terdokumentasi
        // (`EXECUTOR REFUSED: disabled-by-default`) tidak berubah; aktivasi tetap
        // ditolak karena `kill_configured == false` (lihat `main`).
        None => (flh_risk_policy::KillSwitch::new(), false),
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => (guard::kill_switch_from_control(&text), true),
            Err(_) => {
                let mut kill = flh_risk_policy::KillSwitch::new();
                kill.engage("kill switch control unreadable (fail-closed)");
                (kill, true)
            }
        },
    }
}

/// Muat dan parse konfigurasi live; mencetak error per key (tanpa nilai).
fn load_config() -> (Option<config::LiveConfig>, bool) {
    let path = match std::env::var_os("FLH_EXECUTOR_CONFIG") {
        Some(p) => p,
        None => {
            logln!("CONFIG: not present (FLH_EXECUTOR_CONFIG)");
            return (None, false);
        }
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            logln!("CONFIG: file unreadable (fail-closed)");
            return (None, false);
        }
    };
    match config::parse(&text) {
        Ok(cfg) => (Some(cfg), true),
        Err(errors) => {
            for e in errors {
                logln!("CONFIG ERROR: {e}");
            }
            (None, false)
        }
    }
}

fn run_preflight(args: &[String]) -> ! {
    let (cfg, config_ok) = load_config();
    let (kill, kill_configured) = load_kill_switch();
    let checks = guard::preflight(
        cfg.as_ref(),
        enable_flag(),
        &kill,
        kill_configured,
        now_ms(),
    );

    logln!("PREFLIGHT: live activation checklist (blueprint §10 / §17.1 I-6)");
    let mut failed = 0usize;
    for check in &checks {
        let status = if check.passed { "PASS" } else { "FAIL" };
        if !check.passed {
            failed += 1;
        }
        logln!("[{status}] {} — {}", check.name, check.detail);
    }

    // Parity intent↔live (opsional): `--preflight-intent <path>` mengevaluasi
    // intent pertama terhadap policy yang sama dengan jalur live (`decide`).
    let mut intent_failed = false;
    if let Some(pos) = args.iter().position(|a| a == "--preflight-intent") {
        let parsed = args.get(pos + 1).and_then(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            let line = text.lines().find(|l| !l.trim().is_empty())?;
            let value = flh_live::json::parse(line.trim()).ok()?;
            flh_live::parse_intent(&value).ok()
        });
        match parsed {
            Some(intent) => {
                let codes = match &cfg {
                    Some(c) => guard::check_intent_against_policy(c, &kill, &intent, now_ms()),
                    None => vec!["no_config".to_string()],
                };
                if codes.is_empty() {
                    logln!("[PASS] intent against policy — ok");
                } else {
                    intent_failed = true;
                    logln!("[FAIL] intent against policy — {}", codes.join(","));
                }
            }
            None => {
                intent_failed = true;
                logln!("[FAIL] intent against policy — unreadable/unparseable");
            }
        }
    }
    if intent_failed {
        failed += 1;
    }

    if config_ok && guard::is_ready(&checks) && !intent_failed {
        logln!(
            "PREFLIGHT RESULT: READY — semua keputusan owner terbaca. \
             Bin ini tetap TIDAK menandatangani/mengirim (R1, §8.1): \
             eksekusi live ada di luar repo ini."
        );
        std::process::exit(0);
    }
    logln!(
        "PREFLIGHT RESULT: NOT READY — {failed} pemeriksaan gagal (fail-closed). \
         Tidak ada aksi live."
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--preflight") {
        run_preflight(&args);
    }

    // Presence saja — path config bisa sensitif; nilainya tidak pernah dicetak (R9).
    let cfg_present = std::env::var_os("FLH_EXECUTOR_CONFIG").is_some();
    let enable = enable_flag();
    let _kill_path = std::env::var_os("FLH_KILL_SWITCH");
    let (kill, kill_configured) = load_kill_switch();

    match should_start(cfg_present, enable, kill.engaged) {
        Ok(StartReason::Enabled) => {
            // Aktivasi tetap ditolak bila kontrol kill tidak tersambung (FR-13).
            if !kill_configured {
                logln!(
                    "EXECUTOR REFUSED: kill switch control not configured (FLH_KILL_SWITCH) (fail-closed)"
                );
                std::process::exit(2);
            }
            // Gate juga pada hasil parse, bukan hanya presence: config
            // sampah tidak boleh menghasilkan START PERMITTED.
            let (_cfg_gate, config_ok_gate) = load_config();
            if !config_ok_gate {
                logln!("EXECUTOR REFUSED: config live tidak valid (fail-closed)");
                std::process::exit(2);
            }
            if args.iter().any(|a| a == "--live") {
                let (cfg, config_ok) = load_config();
                let code = match (cfg, config_ok) {
                    (Some(cfg), true) => {
                        flh_executor::runner::run_live(&cfg, &kill, kill_configured)
                    }
                    _ => {
                        logln!("LIVE REFUSED: config live tidak terbaca (fail-closed).");
                        2
                    }
                };
                std::process::exit(code);
            }
            logln!(
                "EXECUTOR START PERMITTED (readiness gate only): jalankan `--live` untuk loop eksekusi; tanpa itu keluar tanpa aksi (blueprint §6.4, §8.1)."
            );
        }
        Err(reason) => {
            logln!("EXECUTOR REFUSED: {reason} (blueprint §6.4 disabled-by-default)");
            // Satu-satunya penggunaan process::exit yang diizinkan pada workspace (kontrak).
            std::process::exit(2);
        }
    }
}
