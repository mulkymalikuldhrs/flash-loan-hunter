//! Loop autonomous `flh-executor --live`.
//!
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8/§6.3.9, §7.1 (L3),
//! §8.1 (signer terpisah), FR-07/FR-09/FR-13, R1, R9.
//!
//! Aliran satu siklus:
//! 1. baca berkas intent (JSONL) yang ditulis scanner/watcher;
//! 2. gate `flh_live::decide` (kill switch, limit, freshness, expiry);
//! 3. bentuk transaksi EIP-1559, tanda tangan lewat bridge (signer eksternal);
//! 4. kirim lewat bridge, tunggu receipt, catat biaya ke ledger;
//! 5. ulangi sampai kill switch engaged atau proses dihentikan.
//!
//! Default `FLH_DRY_RUN=1`: tanpa itu, tidak ada tanda tangan/kirim.

use std::collections::BTreeSet;

use flh_live::json::parse;
use flh_live::{append_ledger, execute, parse_intent, LiveError, Outcome, ProcessBridge};
use flh_risk_policy::KillSwitch;

use crate::config::LiveConfig;
use crate::guard;

fn env_bool(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(v) => matches!(
            v.as_str(),
            "1" | "true" | "TRUE" | "True" | "yes" | "YES" | "on" | "ON"
        ),
        Err(_) => default,
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn ledger_line(intent_id: &str, outcome: &str, detail: &str, cost_raw: u128) -> String {
    // Angka dan id saja; tidak ada payload transaksi, tidak ada secret (R9).
    format!(
        "{{\"ts_ms\":{},\"intent\":\"{}\",\"outcome\":\"{}\",\"detail\":\"{}\",\"cost_raw\":{}}}",
        now_ms(),
        intent_id.replace('"', ""),
        outcome,
        detail.replace('"', ""),
        cost_raw
    )
}

/// Jalankan loop. Mengembalikan exit code (`0` bila berhenti bersih).
pub fn run_live(cfg: &LiveConfig, kill: &KillSwitch, kill_configured: bool) -> i32 {
    let checks = guard::preflight(Some(cfg), true, kill, kill_configured, now_ms());
    if !guard::is_ready(&checks) {
        for check in &checks {
            if !check.passed {
                println!("LIVE REFUSED: {} — {}", check.name, check.detail);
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
    let dry_run = env_bool("FLH_DRY_RUN", true);
    let poll_ms = env_u64("FLH_POLL_MS", 1_000).max(100);
    let receipt_polls = env_u64("FLH_RECEIPT_POLLS", 5).max(1) as usize;
    let max_cycles = env_u64("FLH_MAX_CYCLES", 0);

    println!(
        "LIVE START: mode={} poll={}ms signer/rpc=bridge (key tidak di repo ini)",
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

    let mut handled: BTreeSet<String> = BTreeSet::new();
    let mut loss_today: u128 = 0;
    let mut cycles: u64 = 0;

    loop {
        if kill.engaged {
            println!("LIVE STOP: kill switch engaged.");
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
            let value = match parse(line) {
                Ok(v) => v,
                Err(_) => {
                    println!("LIVE: baris intent bukan JSON; dilewati (fail-closed).");
                    continue;
                }
            };
            let intent = match parse_intent(&value) {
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

            match execute(
                &mut bridge,
                &intent,
                &cfg.policy,
                kill,
                loss_today,
                now_ms(),
                dry_run,
                receipt_polls,
            ) {
                Ok(Outcome::Planned {
                    signing_hash,
                    max_cost_raw,
                }) => {
                    println!(
                        "LIVE PLAN {}: hash={} max_cost={} (tidak ditandatangani)",
                        intent.id, signing_hash, max_cost_raw
                    );
                    let _ = append_ledger(
                        &ledger_file,
                        &ledger_line(&intent.id, "planned", "dry_run", 0),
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
                    let _ = append_ledger(
                        &ledger_file,
                        &ledger_line(
                            &intent.id,
                            if success { "included" } else { "reverted" },
                            &tx_hash,
                            cost_raw,
                        ),
                    );
                }
                Err(LiveError::Rejected(reasons)) => {
                    let codes: Vec<&str> = reasons.iter().map(|r| r.code()).collect();
                    let joined = codes.join(",");
                    println!("LIVE REJECT {}: {}", intent.id, joined);
                    let _ = append_ledger(
                        &ledger_file,
                        &ledger_line(&intent.id, "rejected", &joined, 0),
                    );
                }
                Err(err) => {
                    println!("LIVE ERROR {}: {}", intent.id, err);
                    let _ = append_ledger(
                        &ledger_file,
                        &ledger_line(&intent.id, "error", "see-stderr", 0),
                    );
                }
            }
        }

        if max_cycles > 0 && cycles >= max_cycles {
            println!("LIVE STOP: batas siklus tercapai ({max_cycles}).");
            return 0;
        }
        std::thread::sleep(std::time::Duration::from_millis(poll_ms));
    }
}
