//! Loop autonomous `flh-executor --live`.
//! Loop autonomous `flh-executor --live`.
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8/§6.3.9 (broadcaster),
//! §8.1 (signer terpisah; AI tidak memegang key), FR-06/FR-07/FR-09/FR-13,
//! R1 (default mati), R9 (tanpa secret di log).
//! Semua keputusan angka (limit, fee, gas) datang dari `[PolicyConfig]` dan
//! `[Intent]` milik operator. Tidak ada default optimistis: limit `None` →
//! reject. Loop tidak pernah memilih venue atau endpoint sendiri.

#![forbid(unsafe_code)]

use crate::config::LiveConfig;
use crate::guard;
use flh_live::{
    append_ledger, execute_with_ledger, ChainBridge, LiveError, Outcome, ProcessBridge,
};
use flh_risk_policy::KillSwitch;
use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};

/// Waktu sekarang sebagai milidetik sejak epoch.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Jalankan loop dengan bridge yang sudah tersedia.
pub fn run_live(cfg: &LiveConfig, kill: &KillSwitch, kill_configured: bool) -> i32 {
    let checks = guard::preflight(Some(cfg), true, kill, kill_configured, now_ms());
    if !guard::is_ready(&checks) {
        for check in &checks {
            if !check.passed {
                println!("LIVE REFUSED: {} -- {}", check.name, check.detail);
            }
        }
        println!("LIVE REFUSED: preflight belum lulus (fail-closed).");
        return 2;
    }

    let intent_file = match std::env::var("FLH_INTENT_FILE") {
        Ok(v) if !v.is_empty() => v,
        _ => {
            println!("LIVE REFUSED: FLH_INTENT_FILE tidak diset (fail-closed).");
            return 2;
        }
    };
    let bridge_cmd = match std::env::var("FLH_BRIDGE_CMD") {
        Ok(v) if !v.is_empty() => v,
        _ => {
            println!("LIVE REFUSED: FLH_BRIDGE_CMD tidak diset (tidak ada RPC/signer).");
            return 2;
        }
    };
    let ledger_file =
        std::env::var("FLH_LEDGER_FILE").unwrap_or_else(|_| "flh-ledger.jsonl".to_string());
    let dry_run = std::env::var("FLH_DRY_RUN")
        .map(|v| matches!(v.as_str(), "1" | "true"))
        .unwrap_or(false);
    let poll_ms = std::env::var("FLH_POLL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000)
        .max(100);
    let receipt_polls = std::env::var("FLH_RECEIPT_POLLS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5)
        .max(1) as usize;
    let max_cycles = std::env::var("FLH_MAX_CYCLES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    println!(
        "LIVE START: mode={} poll={}ms",
        if dry_run { "dry-run" } else { "SUBMIT" },
        poll_ms
    );

    let mut bridge = match ProcessBridge::spawn(&bridge_cmd) {
        Ok(b) => b,
        Err(err) => {
            println!("LIVE REFUSED: bridge gagal: {err}");
            return 2;
        }
    };

    // Recover ledger state at startup.
    let ledger_state = match flh_live::recover_ledger(&ledger_file) {
        Ok(flh_live::Recovery::Resume(state)) => {
            println!("LIVE: ledger ready (resume).");
            state
        }
        Ok(flh_live::Recovery::StopPending(state)) => {
            println!(
                "LIVE STOP: ledger pending {} (tanpa blind resend; operator reconcile)",
                state.pending.iter().cloned().collect::<Vec<_>>().join(",")
            );
            return 0;
        }
        Ok(flh_live::Recovery::Refuse(state)) => {
            println!(
                "LIVE REFUSED: ledger invalid {} baris (fail-closed)",
                state.invalid
            );
            return 2;
        }
        Err(err) => {
            println!("LIVE REFUSED: ledger reconcile failed: {err}");
            return 2;
        }
    };
    // Post-recovery: cek replacement/reorg pada entri submit terbaru.
    if let Err(code) = check_replacement(&mut bridge, &ledger_state, now_ms()) {
        return code;
    }

    let mut handled: BTreeSet<String> = BTreeSet::new();
    let mut loss_today: u128 = 0;
    let mut cycles: u64 = 0;

    loop {
        if kill.engaged {
            println!("LIVE STOP: kill switch engaged (runtime re-read).");
            return 0;
        }
        cycles += 1;

        let text = match std::fs::read_to_string(&intent_file) {
            Ok(t) => t,
            Err(_) => {
                println!("LIVE: intent file belum terbaca; menunggu.");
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
                    println!("LIVE: baris intent bukan JSON; dilewati (fail-closed).");
                    continue;
                }
            };
            let intent = match flh_live::parse_intent(&value) {
                Ok(i) => i,
                Err(err) => {
                    println!("LIVE: intent tidak valid ({err}); dilewati.");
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
                kill,
                loss_today,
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
                    println!(
                        "LIVE PLAN {}: hash={} max_cost={} (tidak ditandatangani)",
                        intent.id, signing_hash, max_cost_raw
                    );
                }
                Ok(Outcome::Submitted {
                    tx_hash,
                    gas_used,
                    cost_raw,
                    success,
                }) => {
                    if !success {
                        loss_today = loss_today.saturating_add(cost_raw);
                    }
                    println!(
                        "LIVE SENT {}: tx={} gas={} cost={} success={} total_loss={}",
                        intent.id, tx_hash, gas_used, cost_raw, success, loss_today
                    );
                }
                Err(LiveError::Rejected(reasons)) => {
                    let codes: Vec<&str> = reasons.iter().map(|r| r.code()).collect();
                    let joined = codes.join(",");
                    println!("LIVE REJECT {}: {}", intent.id, joined);
                    let line = format!(
                        r#"{{"ts_ms":{}, "intent": "{}", "outcome": "rejected", "detail": "{}", "cost_raw": {}}}"#,
                        now_ms(),
                        intent.id.replace('"', ""),
                        joined.replace('"', ""),
                        0
                    );
                    let _ = append_ledger(&ledger_file, &line);
                }
                Err(err) => {
                    println!("LIVE ERROR {}: {}", intent.id, err);
                    let line = format!(
                        r#"{{"ts_ms":{}, "intent": "{}", "outcome": "error", "detail": "see-stderr", "cost_raw": {}}}"#,
                        now_ms(),
                        intent.id.replace('"', ""),
                        0
                    );
                    let _ = append_ledger(&ledger_file, &line);
                }
            }
        }

        if max_cycles > 0 && cycles >= max_cycles {
            println!("LIVE STOP: batas siklus tercapai ({max_cycles}).");
            return 0;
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
        let Some(nonce) = state.nonces.get(id) else {
            continue;
        };
        let Some(submitted_at) = state.submitted_at.get(id) else {
            continue;
        };
        if now.saturating_sub(*submitted_at) > REORG_WINDOW_MS {
            continue;
        }
        match bridge.nonce_tx(*nonce) {
            Ok(Some(current)) if !current.eq_ignore_ascii_case(hash) => {
                println!(
                    "LIVE STOP: replacement/reorg {} nonce={} hash={} -> {}",
                    id, nonce, hash, current
                );
                return Ok(());
            }
            Ok(Some(_)) => {}
            Ok(None) => {
                println!(
                    "LIVE STOP: submit {} hilang dari pending/latest; operator reconcile",
                    id
                );
                return Ok(());
            }
            Err(err) => {
                println!("LIVE REFUSED: query nonce gagal ({}): {err}", id);
                return Err(2);
            }
        }
    }
    Ok(())
}

const REORG_WINDOW_MS: u64 = 120_000;
