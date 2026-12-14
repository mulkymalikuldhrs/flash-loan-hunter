//! Loader konfigurasi live `flh-executor` — `key = value`, std-only, TANPA secret.
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.4 (executor policy-gated), §12.4 (limit tidak boleh hard-coded / tidak ada
//! default optimistis), §13 (angka ambang = keputusan owner), R9 (tidak ada secret di
//! log/artefak).
//!
//! Kontrak parser:
//! - Format baris `key = value`; komentar `#`, baris kosong diabaikan.
//! - Key TIDAK dikenal, key duplikat, atau nilai tidak valid → [`ConfigError`]
//!   (fail-closed; tidak ada key yang diabaikan diam-diam).
//! - Nilai limit adalah `raw:decimals` (fixed-point `Amount`, tanpa float).
//! - Pesan error HANYA menyebut nama key, tidak pernah nilainya — file konfigurasi
//!   operator tidak boleh bocor ke log.
//! - Parser ini tidak membaca file dan tidak melakukan I/O; pemanggil yang membaca file.
//!
//! Semua angka pada file konfigurasi adalah keputusan owner/ADR. Modul ini tidak
//! menetapkan nilai default apa pun (§12.4) dan tidak mengubah kebijakan risiko:
//! ia hanya menerjemahkan keputusan operator menjadi tipe yang dipakai gate.

use flh_domain::Amount;
use flh_risk_policy::PolicyConfig;

/// Konfigurasi live yang sudah diparse. Tidak berisi key, seed, atau secret apa pun.
#[derive(Clone, Debug)]
pub struct LiveConfig {
    /// Kebijakan risiko operator; semua limit `None` bila tidak ditulis.
    pub policy: PolicyConfig,
    /// ID keputusan owner/ADR yang mengotorisasi aktivasi (bukan secret).
    pub approval_id: Option<String>,
    /// Waktu kedaluwarsa otorisasi (epoch ms, UTC).
    pub approval_expires_ms: Option<u64>,
    /// `true` bila `live.signer_endpoint` diisi (produksi: signer proses terpisah, §8.1).
    pub signer_endpoint_configured: bool,
    /// `true` bila `live.rpc_endpoint_id` diisi (ID endpoint allowlist, bukan URL bebas).
    pub rpc_endpoint_id_configured: bool,
    /// Alamat signer expected (publik, 0x + 40 hex) bila diisi; bridge menolak bila beda.
    pub signer_address: Option<String>,
}

/// Satu kesalahan konfigurasi: nama key + alasan statis (tanpa nilai).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    /// Nama key yang bermasalah.
    pub key: String,
    /// Alasan statis, mis. `"nilai tidak valid (harus raw:decimals)"`.
    pub detail: String,
}

impl ConfigError {
    fn new(key: &str, detail: &str) -> Self {
        Self {
            key: key.to_string(),
            detail: detail.to_string(),
        }
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "key '{}': {}", self.key, self.detail)
    }
}

impl std::error::Error for ConfigError {}

/// Parse `raw:decimals` menjadi [`Amount`]. Tidak menerima float, tanda, atau spasi dalam.
fn parse_amount(value: &str) -> Option<Amount> {
    let (raw_s, dec_s) = value.split_once(':')?;
    let raw_s = raw_s.trim();
    let dec_s = dec_s.trim();
    if raw_s.is_empty()
        || dec_s.is_empty()
        || !raw_s.chars().all(|c| c.is_ascii_digit())
        || !dec_s.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let raw: u128 = raw_s.parse().ok()?;
    let decimals: u8 = dec_s.parse().ok()?;
    if decimals > 30 {
        return None;
    }
    Some(Amount::new(raw, decimals))
}

/// Parse boolean eksplisit; nilai lain ditolak (bukan dianggap `false` diam-diam).
fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "1" | "true" | "TRUE" | "True" | "yes" | "YES" | "on" | "ON" => Some(true),
        "0" | "false" | "FALSE" | "False" | "no" | "NO" | "off" | "OFF" => Some(false),
        _ => None,
    }
}

/// Normalisasi alamat Ethereum: 0x + 40 hex -> lowercase tanpa 0x. `None` bila invalid.
fn normalize_address(value: &str) -> Option<String> {
    let t = value.trim();
    let h = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X"))?;
    if h.len() != 40 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(h.to_ascii_lowercase())
}

/// Parse teks konfigurasi. Mengembalikan SELURUH error (bukan hanya yang pertama).
pub fn parse(text: &str) -> Result<LiveConfig, Vec<ConfigError>> {
    let mut errors: Vec<ConfigError> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    let mut policy = PolicyConfig::default();
    let mut approval_id: Option<String> = None;
    let mut approval_expires_ms: Option<u64> = None;
    let mut signer_endpoint_configured = false;
    let mut rpc_endpoint_id_configured = false;
    let mut signer_address: Option<String> = None;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key_raw, value_raw) = match line.split_once('=') {
            Some(pair) => pair,
            None => {
                // Tanpa key yang dapat disebut, pakai penanda posisi statis.
                errors.push(ConfigError::new(
                    "<line>",
                    "baris bukan 'key = value' (fail-closed)",
                ));
                continue;
            }
        };
        let key = key_raw.trim();
        let value = value_raw.trim();

        if seen.iter().any(|k| k == key) {
            errors.push(ConfigError::new(key, "key duplikat (fail-closed)"));
            continue;
        }
        seen.push(key.to_string());

        match key {
            "policy.enabled" => match parse_bool(value) {
                Some(v) => policy.enabled = v,
                None => errors.push(ConfigError::new(key, "nilai boolean tidak valid")),
            },
            "policy.min_net_profit" => match parse_amount(value) {
                Some(v) => policy.min_net_profit = Some(v),
                None => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus raw:decimals)",
                )),
            },
            "policy.max_gas_or_compute" => match parse_amount(value) {
                Some(v) => policy.max_gas_or_compute = Some(v),
                None => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus raw:decimals)",
                )),
            },
            "policy.daily_loss_limit" => match parse_amount(value) {
                Some(v) => policy.daily_loss_limit = Some(v),
                None => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus raw:decimals)",
                )),
            },
            "policy.max_slippage_bps" => match value.parse::<u32>() {
                Ok(v) if v <= 10_000 => policy.max_slippage_bps = Some(v),
                _ => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus 0..=10000 bps)",
                )),
            },
            "policy.max_drawdown_bps" => match value.parse::<u32>() {
                Ok(v) if (1..=10_000).contains(&v) => policy.max_drawdown_bps = Some(v),
                _ => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus 1..=10000 bps)",
                )),
            },
            "policy.freshness_limit_ms" => match value.parse::<u64>() {
                Ok(v) if v >= 1 => policy.freshness_limit_ms = Some(v),
                _ => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus >= 1 milidetik)",
                )),
            },
            "live.approval_id" => {
                if value.is_empty() {
                    errors.push(ConfigError::new(key, "nilai kosong"));
                } else {
                    approval_id = Some(value.to_string());
                }
            }
            "live.approval_expires_ms" => match value.parse::<u64>() {
                Ok(v) => approval_expires_ms = Some(v),
                Err(_) => errors.push(ConfigError::new(
                    key,
                    "nilai tidak valid (harus epoch milidetik)",
                )),
            },
            "live.signer_endpoint" => {
                if value.is_empty() {
                    errors.push(ConfigError::new(key, "nilai kosong"));
                } else {
                    signer_endpoint_configured = true;
                }
            }
            "live.rpc_endpoint_id" => {
                if value.is_empty() {
                    errors.push(ConfigError::new(key, "nilai kosong"));
                } else {
                    rpc_endpoint_id_configured = true;
                }
            }
            "live.signer_address" => match normalize_address(value) {
                Some(a) => signer_address = Some(a),
                None => errors.push(ConfigError::new(
                    key,
                    "alamat signer tidak valid (0x + 40 hex)",
                )),
            },
            // Nama key tak dikenal TIDAK di-echo: baris operator yang salah
            // format bisa menaruh nilai sensitif di posisi key.
            _other => errors.push(ConfigError::new(
                "<unknown>",
                "key tidak dikenal (fail-closed)",
            )),
        }
    }

    if errors.is_empty() {
        Ok(LiveConfig {
            policy,
            approval_id,
            approval_expires_ms,
            signer_endpoint_configured,
            rpc_endpoint_id_configured,
            signer_address,
        })
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = "\
# konfigurasi uji (nilai = label uji, BUKAN tarif protokol)
policy.enabled = true
policy.min_net_profit = 1000000:6
policy.max_gas_or_compute = 2000000:6
policy.daily_loss_limit = 100000000:6
policy.max_slippage_bps = 50
policy.max_drawdown_bps = 1000
policy.freshness_limit_ms = 2000
live.approval_id = ADR-FIXTURE-001
live.approval_expires_ms = 4102444800000
live.signer_endpoint = unix:///run/flh-signer.sock
live.rpc_endpoint_id = fixture-allowlist-id
";

    #[test]
    fn parses_full_config() {
        let cfg = parse(FULL).expect("konfigurasi lengkap harus lolos");
        assert!(cfg.policy.enabled);
        assert_eq!(cfg.policy.min_net_profit, Some(Amount::new(1_000_000, 6)));
        assert_eq!(
            cfg.policy.max_gas_or_compute,
            Some(Amount::new(2_000_000, 6))
        );
        assert_eq!(
            cfg.policy.daily_loss_limit,
            Some(Amount::new(100_000_000, 6))
        );
        assert_eq!(cfg.policy.max_slippage_bps, Some(50));
        assert_eq!(cfg.policy.max_drawdown_bps, Some(1_000));
        assert_eq!(cfg.policy.freshness_limit_ms, Some(2_000));
        assert_eq!(cfg.approval_id.as_deref(), Some("ADR-FIXTURE-001"));
        assert_eq!(cfg.approval_expires_ms, Some(4_102_444_800_000));
        assert!(cfg.signer_endpoint_configured);
        assert!(cfg.rpc_endpoint_id_configured);
    }

    #[test]
    fn signer_address_is_parsed_validated_and_normalized() {
        let cfg = parse("live.signer_address = 0x1111111111111111111111111111111111111111")
            .expect("alamat signer valid");
        assert_eq!(
            cfg.signer_address.as_deref(),
            Some("1111111111111111111111111111111111111111")
        );
        let cfg2 = parse("live.signer_address = 0XABCDEF0123456789ABCDEF0123456789ABCDEF01")
            .expect("0X dan uppercase valid");
        assert_eq!(
            cfg2.signer_address.as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef01")
        );
        let errs = parse("live.signer_address = 0x123").expect_err("alamat pendek ditolak");
        assert_eq!(errs.len(), 1);
        assert!(errs[0].detail.contains("tidak valid"));
        let errs2 = parse("live.signer_address =").expect_err("alamat kosong ditolak");
        assert_eq!(errs2.len(), 1);
    }

    #[test]
    fn drawdown_bps_out_of_range_is_rejected() {
        for bad in ["0", "10001", "abc"] {
            let text = format!("policy.max_drawdown_bps = {bad}");
            let err = parse(&text).expect_err("di luar rentang harus ditolak");
            assert!(
                err.iter().any(|e| e.key == "policy.max_drawdown_bps"),
                "key harus disebut untuk {bad}: {err:?}"
            );
        }
        assert_eq!(
            parse("policy.max_drawdown_bps = 500")
                .expect("dalam rentang")
                .policy
                .max_drawdown_bps,
            Some(500)
        );
    }

    #[test]
    fn empty_config_is_policy_default_reject_all() {
        let cfg = parse("").expect("teks kosong valid, tetapi menolak semua");
        assert!(!cfg.policy.enabled);
        assert_eq!(cfg.policy.min_net_profit, None);
        assert_eq!(cfg.policy.max_gas_or_compute, None);
        assert_eq!(cfg.policy.daily_loss_limit, None);
        assert_eq!(cfg.policy.max_slippage_bps, None);
        assert_eq!(cfg.policy.freshness_limit_ms, None);
        assert!(cfg.approval_id.is_none());
    }

    #[test]
    fn unknown_key_is_rejected() {
        let errs = parse("policy.magic_limit = 1:6").expect_err("key asing harus ditolak");
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].key, "<unknown>");
    }

    #[test]
    fn duplicate_key_is_rejected_fail_closed() {
        let errs = parse("policy.enabled = true\npolicy.enabled = true")
            .expect_err("key duplikat harus ditolak");
        assert_eq!(errs.len(), 1);
        assert!(errs[0].detail.contains("duplikat"));
    }

    #[test]
    fn invalid_amount_and_bool_are_rejected_without_echoing_value() {
        let errs = parse("policy.min_net_profit = 1.5\npolicy.enabled = maybe")
            .expect_err("nilai tidak valid harus ditolak");
        assert_eq!(errs.len(), 2);
        for e in &errs {
            let rendered = e.to_string();
            assert!(
                !rendered.contains("1.5") && !rendered.contains("maybe"),
                "pesan error tidak boleh memuat nilai operator: {rendered}"
            );
        }
        // Struktural: tanda +, decimals > 30, slippage > 10000, freshness 0.
        for bad in [
            "policy.min_net_profit = +100:6",
            "policy.min_net_profit = 100:31",
            "policy.max_slippage_bps = 10001",
            "policy.freshness_limit_ms = 0",
        ] {
            assert!(parse(bad).is_err(), "{bad} harus ditolak");
        }
    }

    #[test]
    fn all_errors_are_collected_not_only_the_first() {
        let errs = parse("nope = 1\nalso_nope = 2\npolicy.freshness_limit_ms = x")
            .expect_err("tiga error harus terkumpul");
        assert_eq!(errs.len(), 3);
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let cfg = parse("# komentar\n\n   \npolicy.enabled = on\n").expect("komentar diabaikan");
        assert!(cfg.policy.enabled);
    }

    #[test]
    fn empty_live_values_are_rejected() {
        let errs = parse("live.approval_id =\nlive.signer_endpoint = ")
            .expect_err("nilai live kosong harus ditolak");
        assert_eq!(errs.len(), 2);
    }
}
