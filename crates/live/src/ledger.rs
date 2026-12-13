//! Rekonsiliasi ledger JSONL untuk recovery/startup.
//!
//! Format dipakai `execute_with_ledger`:
//!   {"kind":"planned",...}, {"kind":"submitted",...},
//!   {"kind":"planned_result",...}, {"kind":"error",...}
//! dan kompatibel dengan ledger lama (`intent`/`outcome`).
//!
//! Aturan fail-closed: `submitted` = sudah terkirim (jangan blind resend);
//! `planned`/`error` = pending (butuh operator/reconcile, jangan resend);
//! `rejected` = tidak ada side effect.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{parse, Json};
use crate::LiveError;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LedgerSummary {
    pub lines: usize,
    pub invalid: usize,
    pub completed: BTreeSet<String>,
    pub pending: BTreeSet<String>,
    pub rejected: BTreeSet<String>,
    /// tx_hash per id/key untuk deteksi reorg/replacement.
    pub hashes: BTreeMap<String, String>,
    /// nonce per id/key untuk query tx berdasarkan nonce.
    pub nonces: BTreeMap<String, u128>,
    /// Waktu submit per id/key; hanya cek reorg untuk submit recent.
    pub submitted_at: BTreeMap<String, u64>,
    /// Id yang hanya punya planned_result = dry-run, bukan pending.
    dry_run_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recovery {
    /// Ledger bersih, lanjut.
    Resume(LedgerSummary),
    /// Ada pending; operator reconcile dulu, tanpa blind resend.
    StopPending(LedgerSummary),
    /// Ada baris invalid; fail-closed.
    Refuse(LedgerSummary),
}

/// Putuskan recovery dari ledger. File hilang/error = error.
pub fn recover_ledger(path: &str) -> Result<Recovery, LiveError> {
    let summary = reconcile_ledger(path)?;
    if summary.invalid > 0 {
        Ok(Recovery::Refuse(summary))
    } else if summary.pending.is_empty() {
        Ok(Recovery::Resume(summary))
    } else {
        Ok(Recovery::StopPending(summary))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeAction {
    Resume,
    SkipCompleted,
    StopPending,
    RefuseInvalid,
}

/// Keputusan per intent dari summary ledger. Preferensi: invalid > pending >
/// completed > resume.
pub fn resume_action(state: &LedgerSummary, intent_id: &str, key: &str) -> ResumeAction {
    if state.invalid > 0 {
        return ResumeAction::RefuseInvalid;
    }
    if state.pending.contains(key) || state.pending.contains(intent_id) {
        return ResumeAction::StopPending;
    }
    if state.completed.contains(key) || state.completed.contains(intent_id) {
        return ResumeAction::SkipCompleted;
    }
    ResumeAction::Resume
}

/// Baca dan klasifikasi ledger. File hilang/error = error (caller decide
/// fail-closed). JSON rusak dihitung invalid dan tidak dianggap resolved.
pub fn reconcile_ledger(path: &str) -> Result<LedgerSummary, LiveError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        LiveError::Bridge(crate::BridgeError::Remote(format!(
            "ledger read failed: {e}"
        )))
    })?;
    let mut summary = LedgerSummary::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value = match parse(line) {
            Ok(v) => v,
            Err(_) => {
                summary.invalid += 1;
                continue;
            }
        };
        let kind = value
            .get("kind")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("outcome").and_then(|v| v.as_str()))
            .unwrap_or("");
        let id = value
            .get("idempotency_key")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("intent_id").and_then(|v| v.as_str()))
            .or_else(|| value.get("intent").and_then(|v| v.as_str()))
            .unwrap_or("");
        if id.is_empty() {
            summary.invalid += 1;
            continue;
        }
        summary.lines += 1;
        let nonce = value.get("nonce").and_then(Json::as_u128);
        match kind {
            "submitted" => {
                summary.completed.insert(id.to_string());
                if let Some(hash) = value.get("tx_hash").and_then(Json::as_str) {
                    summary.hashes.insert(id.to_string(), hash.to_string());
                }
                if let Some(n) = nonce {
                    summary.nonces.insert(id.to_string(), n);
                }
                if let Some(t) = value.get("now_ms").and_then(Json::as_u128) {
                    let t = t as u64;
                    summary.submitted_at.insert(id.to_string(), t);
                }
            }
            "rejected" => {
                summary.rejected.insert(id.to_string());
            }
            "planned" | "error" => {
                summary.pending.insert(id.to_string());
                if let Some(n) = nonce {
                    summary.nonces.insert(id.to_string(), n);
                }
            }
            "planned_result" => {
                // dry-run: ada planned + planned_result, tanpa side effect.
                summary.dry_run_ids.insert(id.to_string());
            }
            _ => {
                summary.invalid += 1;
            }
        }
    }
    // Completed menang atas planned/error yang ada di baris lain (duplikat/
    // restart); pending/rejected untuk key yang sama tidak boleh menahan resume.
    summary.pending.retain(|id| !summary.completed.contains(id));
    summary
        .rejected
        .retain(|id| !summary.completed.contains(id));
    // planned + planned_result = dry-run, bukan pending (tidak ada side effect).
    summary
        .pending
        .retain(|id| !summary.dry_run_ids.contains(id));
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::append_ledger;

    fn temp_path(tag: &str) -> String {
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
    fn reconcile_classifies_completed_pending_rejected() {
        let path = temp_path("classify");
        append_ledger(&path, r#"{"kind":"planned","intent_id":"a"}"#).expect("append a");
        append_ledger(&path, r#"{"kind":"submitted","intent_id":"b"}"#).expect("append b");
        append_ledger(&path, r#"{"intent":"c","outcome":"rejected"}"#).expect("append c");
        append_ledger(&path, r#"{"kind":"error","intent_id":"d"}"#).expect("append d");

        let s = reconcile_ledger(&path).expect("reconcile");
        assert_eq!(s.lines, 4);
        assert_eq!(s.invalid, 0);
        assert_eq!(s.completed, BTreeSet::from(["b".to_string()]));
        assert_eq!(
            s.pending,
            BTreeSet::from(["a".to_string(), "d".to_string()])
        );
        assert_eq!(s.rejected, BTreeSet::from(["c".to_string()]));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn reconcile_uses_idempotency_key_when_present() {
        let path = temp_path("key");
        append_ledger(
            &path,
            r#"{"kind":"submitted","intent_id":"x","idempotency_key":"0xkey"}"#,
        )
        .expect("append");
        let s = reconcile_ledger(&path).expect("reconcile");
        assert!(s.completed.contains("0xkey"));
        assert!(!s.completed.contains("x"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn recover_resume_stop_pending_and_refuse_invalid() {
        let ok = temp_path("ok");
        append_ledger(&ok, r#"{"kind":"planned","intent_id":"a"}"#).expect("append");
        append_ledger(&ok, r#"{"kind":"submitted","intent_id":"b"}"#).expect("append");
        // planned untuk a tetap pending; pakai file terpisah untuk kasus resume.
        let _ = std::fs::remove_file(ok);

        let resume = temp_path("resume");
        append_ledger(&resume, r#"{"kind":"submitted","intent_id":"b"}"#).expect("append");
        assert!(matches!(
            recover_ledger(&resume).expect("recover"),
            Recovery::Resume(_)
        ));

        let pending = temp_path("pending");
        append_ledger(&pending, r#"{"kind":"planned","intent_id":"a"}"#).expect("append");
        assert!(matches!(
            recover_ledger(&pending).expect("recover"),
            Recovery::StopPending(_)
        ));

        let bad = temp_path("bad");
        append_ledger(&bad, "not json").expect("append");
        assert!(matches!(
            recover_ledger(&bad).expect("recover"),
            Recovery::Refuse(_)
        ));

        let _ = std::fs::remove_file(resume);
        let _ = std::fs::remove_file(pending);
        let _ = std::fs::remove_file(bad);
    }

    #[test]
    fn resume_action_prefers_invalid_pending_completed_resume() {
        let mut clean = LedgerSummary::default();
        assert_eq!(resume_action(&clean, "a", "0xk"), ResumeAction::Resume);

        clean.completed.insert("a".to_string());
        assert_eq!(
            resume_action(&clean, "a", "0xk"),
            ResumeAction::SkipCompleted
        );

        clean.pending.insert("0xk".to_string());
        assert_eq!(resume_action(&clean, "a", "0xk"), ResumeAction::StopPending);

        clean.invalid = 1;
        assert_eq!(
            resume_action(&clean, "a", "0xk"),
            ResumeAction::RefuseInvalid
        );
    }

    #[test]
    fn crash_before_sign_is_stop_pending() {
        let path = temp_path("crash-pre-sign");
        append_ledger(&path, r#"{"kind":"planned","intent_id":"a"}"#).expect("append");
        match recover_ledger(&path).expect("recover") {
            Recovery::StopPending(state) => assert!(state.pending.contains("a")),
            other => panic!("unexpected: {other:?}"),
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn duplicate_lines_do_not_duplicate_states() {
        let path = temp_path("dup");
        append_ledger(&path, r#"{"kind":"planned","intent_id":"a"}"#).expect("append 1");
        append_ledger(&path, r#"{"kind":"planned","intent_id":"a"}"#).expect("append 2");
        append_ledger(&path, r#"{"kind":"submitted","intent_id":"a"}"#).expect("append 3");
        append_ledger(&path, r#"{"kind":"submitted","intent_id":"a"}"#).expect("append 4");

        let s = reconcile_ledger(&path).expect("reconcile");
        assert_eq!(s.lines, 4);
        assert_eq!(s.completed, BTreeSet::from(["a".to_string()]));
        assert!(s.pending.is_empty());
        assert!(s.rejected.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn replacement_keeps_pending_and_does_not_resolve() {
        let path = temp_path("reorg");
        append_ledger(
            &path,
            r#"{"kind":"planned","intent_id":"a","signing_hash":"0xold"}"#,
        )
        .expect("append old");
        append_ledger(
            &path,
            r#"{"kind":"planned","intent_id":"a","signing_hash":"0xnew"}"#,
        )
        .expect("append new");
        append_ledger(&path, r#"{"kind":"error","intent_id":"a"}"#).expect("append error");

        let s = reconcile_ledger(&path).expect("reconcile");
        assert!(s.pending.contains("a"));
        assert!(s.completed.is_empty());
        assert_eq!(s.lines, 3);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn invalid_line_is_not_resolved() {
        let path = temp_path("invalid");
        append_ledger(&path, "not json").expect("append invalid");
        let s = reconcile_ledger(&path).expect("reconcile");
        assert_eq!(s.lines, 0);
        assert_eq!(s.invalid, 1);
        assert!(s.completed.is_empty());
        assert!(s.pending.is_empty());
        let _ = std::fs::remove_file(path);
    }
}
