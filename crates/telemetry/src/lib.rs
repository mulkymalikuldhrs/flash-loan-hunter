//! # flh-telemetry — correlation ID, redactor log, dan metrics sink in-memory
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §11.1 (metrik yang harus direkam), §6.1 poin 11 (trace/metrics/logs disanitasi +
//! korelasi per kandidat/transaksi), §7.2 (tanpa API key/payload sensitif); kontrak API
//! antar-crate: docs/evidence/SPEC-CONTRACT.md.
//!
//! Aturan keras crate ini:
//! - Nilai secret TIDAK PERNAH lolos lewat [`Redactor::redact`]; kegagalan diarahkan ke
//!   over-redaction (menyembunyikan lebih) — under-redaction tidak diterima.
//! - [`MetricsSink`] hanya counter in-memory (std only); TIDAK ada I/O jaringan/berkas.
//! - Nama metrik §11.1 didefinisikan sebagai konstanta pub — tidak ada magic string.
//! - Tanpa `unsafe`, tanpa panic di library code.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fmt;

/// Korelasi per kandidat/transaksi (§6.1 poin 11: trace, metrics, dan logs saling
/// terhubung melalui correlation ID).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CorrelationId(pub String);

impl CorrelationId {
    /// Validasi konstruksi: tolak kosong, karakter kontrol, dan >128 byte.
    pub fn new(value: &str) -> Option<Self> {
        if value.is_empty() || value.len() > 128 || value.chars().any(|c| c.is_control()) {
            return None;
        }
        Some(Self(value.to_string()))
    }
}

impl fmt::Display for CorrelationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// §11.1: freshness dan gap block/slot.
pub const FRESHNESS_GAP: &str = "freshness_gap";
/// §11.1: candidate reject reason (FR-10 — direkam untuk diterima maupun ditolak).
pub const REJECT_COUNT: &str = "rejects";
/// §11.1: simulation result.
pub const SIM_RESULT: &str = "simulation_result";
/// §11.1: estimasi vs aktual fee/premium (simulation-to-execution drift).
pub const FEE_EST_VS_ACTUAL: &str = "fee_est_vs_actual";
/// §11.1: submission — inclusion/revert/expiry/duplicate.
pub const SUBMISSION_STATUS: &str = "submission_status";
/// §11.1: trigger pause/kill switch.
pub const KILL_SWITCH_TRIGGERS: &str = "kill_switch_triggers";
/// §11.1: RPC provider disagreement.
pub const RPC_PROVIDER_DISAGREEMENT: &str = "rpc_provider_disagreement";
/// §11.1/P-03: biaya failed attempts (gas/inclusion hangus pada percobaan gagal).
pub const FAILED_ATTEMPT_COST: &str = "failed_attempt_cost";

/// Penanda hasil redaksi.
const REDACTED: &str = "[REDACTED]";

/// Keyword sensitif (dicek case-insensitive, urutan longest-first agar padanan
/// panjang seperti "seed phrase" menang sebelum "seed").
const KEYWORDS: &[&str] = &[
    "authorization",
    "seed phrase",
    "private key",
    "private_key",
    "private-key",
    "api_key",
    "api-key",
    "apikey",
    "token=",
    "token:",
    "x-api-key",
    "password",
    "passwd",
    "mnemonic",
    "credential",
    "secret",
    "bearer",
    "seed",
];

/// Keyword dengan nilai single-token: bila langsung diikuti `=`/`:` hanya NILAI
/// (sampai delimiter) yang disembunyikan; keyword lain selalu menyembunyikan sisa baris.
fn is_value_scoped(keyword: &str) -> bool {
    matches!(
        keyword,
        "api_key"
            | "api-key"
            | "apikey"
            | "token="
            | "token:"
            | "x-api-key"
            | "password"
            | "passwd"
    )
}

/// Redactor log konservatif (best-effort): menyembunyikan nilai di sekitar keyword
/// sensitif. Pola (case-insensitive): `api_key`, `apikey`, `api-key`, `token=`,
/// `secret`, `private key`, `private_key`, `private-key`, `seed phrase`, `seed`,
/// `bearer`, `authorization`.
///
/// Kebijakan redaksi (arah aman):
/// - `api_key*`/`token=` yang langsung diikuti `=`/`:` → hanya nilai sampai delimiter
///   (spasi, tab, newline, CR, `,`, `;`, `&`, quote, `)`, `|`) diganti `[REDACTED]`.
/// - Keyword lain (`secret`, `seed`, `private key`, `bearer`, `authorization`, atau
///   keyword value-scoped TANPA `=`/`:`) → SELURUH sisa baris diganti `[REDACTED]`
///   (nilai multi-token seperti seed phrase/JWT tidak boleh bocor; over-redaction
///   diterima sebagai trade-off).
/// - Keyword tetap ditampilkan agar log tetap dapat dikorelasikan.
pub struct Redactor;

impl Redactor {
    /// Menyembunyikan nilai sensitif pada `input`; keluaran TIDAK dijamin memuat
    /// seluruh input non-sensitif (over-redaction memungkinkan) — gunakan hanya
    /// untuk log/metadata, bukan data yang harus utuh.
    pub fn redact(input: &str) -> String {
        let bytes = input.as_bytes();
        let mut out = String::with_capacity(input.len());
        let mut i = 0usize;
        while i < bytes.len() {
            let hit = KEYWORDS.iter().find(|kw| {
                let kb = kw.as_bytes();
                i + kb.len() <= bytes.len()
                    && bytes[i..i + kb.len()]
                        .iter()
                        .zip(kb.iter())
                        .all(|(a, b)| a.eq_ignore_ascii_case(b))
            });
            match hit {
                None => {
                    // salin satu char utuh (i selalu di boundary UTF-8 yang valid)
                    match input[i..].chars().next() {
                        Some(ch) => {
                            out.push(ch);
                            i += ch.len_utf8();
                        }
                        None => {
                            i += 1;
                        }
                    }
                }
                Some(kw) => {
                    let kw_len = kw.len();
                    out.push_str(&input[i..i + kw_len]);
                    let mut j = i + kw_len;
                    if *kw == "token=" {
                        // separator '=' sudah bagian dari keyword
                        j = redact_value(bytes, j, &mut out);
                    } else if is_value_scoped(kw) {
                        while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                            out.push(bytes[j] as char);
                            j += 1;
                        }
                        if j < bytes.len() && (bytes[j] == b'=' || bytes[j] == b':') {
                            out.push(bytes[j] as char);
                            j += 1;
                            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t' | b'"' | b'\'')
                            {
                                out.push(bytes[j] as char);
                                j += 1;
                            }
                            j = redact_value(bytes, j, &mut out);
                        } else {
                            // tidak ada pemisah eksplisit → fail-safe: sembunyikan sisa baris
                            j = redact_to_eol(bytes, j, &mut out);
                        }
                    } else {
                        // secret/seed/private key/bearer/authorization → sembunyikan sisa baris
                        j = redact_to_eol(bytes, j, &mut out);
                    }
                    i = j;
                }
            }
        }
        out
    }
}

/// Menyembunyikan token nilai dari `start` sampai delimiter; mengembalikan posisi
/// delimiter (atau akhir input). Nilai kosong → tanpa penanda `[REDACTED]`.
fn redact_value(bytes: &[u8], start: usize, out: &mut String) -> usize {
    let mut j = start;
    while j < bytes.len() && !is_value_delimiter(bytes[j]) {
        j += 1;
    }
    if j > start {
        out.push_str(REDACTED);
    }
    j
}

/// Menyembunyikan sisa baris mulai `start` (sampai sebelum `\n`); mengembalikan
/// posisi tepat sebelum `\n` (atau akhir input).
fn redact_to_eol(bytes: &[u8], start: usize, out: &mut String) -> usize {
    let mut j = start;
    while j < bytes.len() && bytes[j] != b'\n' {
        j += 1;
    }
    out.push_str(REDACTED);
    j
}

fn is_value_delimiter(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\n' | b'\r' | b',' | b';' | b'&' | b'"' | b'\'' | b')' | b'|'
    )
}

/// Counter metrik in-memory (§11.1). Thread-safety diserahkan ke layer pemanggil
/// (crate ini std-only tanpa lock); saturating pada overflow agar tidak pernah panic.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MetricsSink {
    counters: HashMap<String, u64>,
}

impl MetricsSink {
    pub fn new() -> Self {
        Self {
            counters: HashMap::new(),
        }
    }

    /// Menambah counter metrik `metric` sebesar 1. Gunakan konstanta pub §11.1
    /// ([`FRESHNESS_GAP`], [`REJECT_COUNT`], dst.) sebagai nama — bukan string bebas.
    pub fn increment(&mut self, metric: &str) {
        // Allowlist konstanta §11.1: nama bebas ditolak agar kardinalitas
        // metrik tetap terbatas dan terdefinisi.
        const ALLOWED: &[&str] = &[
            FRESHNESS_GAP,
            REJECT_COUNT,
            SIM_RESULT,
            FEE_EST_VS_ACTUAL,
            SUBMISSION_STATUS,
            KILL_SWITCH_TRIGGERS,
            RPC_PROVIDER_DISAGREEMENT,
            FAILED_ATTEMPT_COST,
        ];
        if !ALLOWED.contains(&metric) {
            return;
        }
        let counter = self.counters.entry(metric.to_string()).or_insert(0);
        *counter = counter.saturating_add(1);
    }

    /// Nilai counter; metrik yang belum pernah naik → 0.
    pub fn count(&self, metric: &str) -> u64 {
        self.counters.get(metric).copied().unwrap_or(0)
    }

    /// Jumlah seluruh counter (diagnostik kecil); saturating, tidak panic.
    pub fn total(&self) -> u64 {
        self.counters
            .values()
            .fold(0u64, |a, b| a.saturating_add(*b))
    }

    /// Banyak nama metrik berbeda yang pernah dicatat.
    pub fn distinct_metrics(&self) -> usize {
        self.counters.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_hides_required_patterns() {
        // (input, nilai secret yang TIDAK boleh lolos)
        let cases = [
            ("api_key=sk-live-000111", "sk-live-000111"),
            ("ApiKey=sk-9", "sk-9"),
            ("api_key = sk-123 tail", "sk-123"),
            ("api_key:\"quoted-secret\"", "quoted-secret"),
            ("apikey=AK123XYZ", "AK123XYZ"),
            ("secret=hunter2", "hunter2"),
            ("SECRET: hunter2", "hunter2"),
            ("private key: 0xdeadbeefcafe", "0xdeadbeefcafe"),
            ("private_key=0xdeadbeefcafe", "0xdeadbeefcafe"),
            ("private-key 0xabc", "0xabc"),
            ("seed phrase: apple banana cherry drain adjust", "banana"),
            ("seed=apple banana cherry drain adjust", "banana"),
            ("seed: apple banana", "banana"),
            ("bearer eyJhbGciOiJIUzI1NiJ9.payload", "eyJ"),
            ("Authorization: Bearer eyJabc.def.ghi", "eyJabc"),
            ("token=tok-9182&chain=1", "tok-9182"),
        ];
        for (input, secret) in cases {
            let out = Redactor::redact(input);
            assert!(out.contains(REDACTED), "input `{}` → `{}`", input, out);
            assert!(
                !out.contains(secret),
                "input `{}` → `{}` bocor `{}`",
                input,
                out,
                secret
            );
        }
    }

    #[test]
    fn redact_token_query_stops_at_delimiter() {
        let out = Redactor::redact("call token=abc123&next=1");
        assert!(!out.contains("abc123"));
        assert!(out.contains("&next=1"), "{}", out);
    }

    #[test]
    fn redact_keeps_clean_content() {
        assert_eq!(
            Redactor::redact("block=100 gap=3 provider=fixture"),
            "block=100 gap=3 provider=fixture"
        );
        assert_eq!(Redactor::redact(""), "");
        assert_eq!(Redactor::redact("call token= done"), "call token= done"); // nilai kosong
    }

    #[test]
    fn redact_preserves_other_lines() {
        let input = "line1 api_key=abc123\nline2 normal data\nline3 seed=x y z tail";
        let out = Redactor::redact(input);
        assert!(out.contains("line1 api_key="), "{}", out);
        assert!(out.contains("line2 normal data"));
        assert!(out.contains("line3 seed"), "{}", out);
        assert!(!out.contains("abc123"));
        assert!(!out.contains("tail"));
        assert_eq!(out.lines().count(), 3);
    }

    #[test]
    fn metrics_counter_increments() {
        let mut sink = MetricsSink::new();
        assert_eq!(sink.count(FRESHNESS_GAP), 0);
        sink.increment(FRESHNESS_GAP);
        sink.increment(FRESHNESS_GAP);
        sink.increment(REJECT_COUNT);
        sink.increment(FAILED_ATTEMPT_COST);
        assert_eq!(sink.count(FRESHNESS_GAP), 2);
        assert_eq!(sink.count(REJECT_COUNT), 1);
        assert_eq!(sink.count(FAILED_ATTEMPT_COST), 1);
        assert_eq!(sink.count("metrik-tidak-ada"), 0);
        assert_eq!(sink.total(), 4);
        assert_eq!(sink.distinct_metrics(), 3);
    }

    #[test]
    fn metric_constants_are_distinct_and_named() {
        let all = [
            FRESHNESS_GAP,
            REJECT_COUNT,
            SIM_RESULT,
            FEE_EST_VS_ACTUAL,
            SUBMISSION_STATUS,
            KILL_SWITCH_TRIGGERS,
            RPC_PROVIDER_DISAGREEMENT,
            FAILED_ATTEMPT_COST,
        ];
        for a in 0..all.len() {
            assert!(!all[a].is_empty());
            for b in (a + 1)..all.len() {
                assert_ne!(all[a], all[b]);
            }
        }
        // nama kanonik sesuai §11.1/kontrak
        assert_eq!(FRESHNESS_GAP, "freshness_gap");
        assert_eq!(REJECT_COUNT, "rejects");
        assert_eq!(SIM_RESULT, "simulation_result");
        assert_eq!(FEE_EST_VS_ACTUAL, "fee_est_vs_actual");
        assert_eq!(SUBMISSION_STATUS, "submission_status");
        assert_eq!(KILL_SWITCH_TRIGGERS, "kill_switch_triggers");
        assert_eq!(RPC_PROVIDER_DISAGREEMENT, "rpc_provider_disagreement");
        assert_eq!(FAILED_ATTEMPT_COST, "failed_attempt_cost");
    }

    #[test]
    fn redact_new_keywords_and_unknown_metric_ignored() {
        for (input, secret) in [
            ("password=hunter2", "hunter2"),
            ("x-api-key: KEY12345", "KEY12345"),
            ("token: abc987", "abc987"),
            ("mnemonic: apple banana", "banana"),
        ] {
            let out = Redactor::redact(input);
            assert!(!out.contains(secret), "{input} -> {out}");
        }
        let mut sink = MetricsSink::new();
        sink.increment("nama-bebas-tidak-terdaftar");
        assert_eq!(sink.distinct_metrics(), 0);
        assert!(CorrelationId::new("").is_none());
        assert!(CorrelationId::new("bad\nid").is_none());
        assert!(CorrelationId::new("cand-1").is_some());
    }

    #[test]
    fn correlation_id_display_and_equality() {
        let a = CorrelationId("cand-fixture-0001".to_string());
        let b = a.clone();
        assert_eq!(a, b);
        assert_eq!(format!("{}", a), "cand-fixture-0001");
        assert_ne!(a, CorrelationId("cand-fixture-0002".to_string()));
    }
}
