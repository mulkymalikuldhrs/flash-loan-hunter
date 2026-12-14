//! # flh-ai-advisory — schema profil AI + SSRF origin guard (murni offline)
//!
//! **Provenance:** turunan `FLASH-LOAN-HUNTER-BLUEPRINT.md` **v0.4 (2026-11-22)**,
//! sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`.
//! Seksi rujukan:
//! - §7.1 — tingkat otonomi L0–L4: L4 (model bebas memilih URL / memegang key /
//!   transaksi bebas) **DILARANG**; default profil di sini mematikan semua kemampuan.
//! - §7.2 — provider OpenAI-compatible/custom: base URL dari allowlist administrator,
//!   wajib HTTPS, ditolak bila mengarah ke loopback/private/link-local/internal,
//!   blokir redirect lintas-origin, API key hanya di secret manager/secret reference,
//!   tidak menerima base URL/key dari output model, klasifikasi data per provider.
//! - §8 — threat model "SSRF melalui base URL kustom" dan "prompt injection /
//!   excessive agency" (read-only AI plane, tools minimum).
//! - §12 rule 7/9 — AI tidak boleh menandatangani/memegang key/memilih URL bebas;
//!   provider AI harus allowlisted dan dapat dinonaktifkan.
//! - FR-11 — data yang dikirim ke provider diklasifikasi & direduksi.
//! - Kontrak API: `docs/evidence/SPEC-CONTRACT.md` (I-1) — field/type wajib sama.
//!
//! ## Batas keamanan crate ini (WAJIB dibaca sebelum dipakai)
//! - **TIDAK ADA panggilan jaringan.** Crate ini hanya schema + guard tekstual; tidak
//!   ada HTTP client, tidak ada DNS, tidak ada I/O apa pun.
//! - **Cek IP bersifat tekstual** terhadap bentuk host di URL, dengan batasan yang
//!   terdokumentasi: (1) hostname publik yang melalui DNS menunjuk ke alamat privat
//!   (DNS rebinding/pinjaman) TIDAK terdeteksi di sini — validasi DNS/IP saat koneksi
//!   adalah tanggung jawab lapisan pemanggil (§7.2 "DNS/IP validation" + egress
//!   firewall); (2) penulisan IPv4 desimal berlebih/komposit (mis. `0x7f.1`,
//!   `2130706433`) dan trailing-dot FQDN tidak dijanjikan tertangkap; (3) IPv6
//!   non-bracketed ditangani longgar dan tanpa strip port (fail-closed: bentuk aneh
//!   tidak akan cocok dengan allowlist); (4) port TIDAK diperiksa (allowlist berbasis
//!   host). Karena itu guard ini **bukan pengganti** egress control jaringan.
//! - **Redirect:** crate ini tidak menyediakan cara mengikuti redirect (tidak ada
//!   client). Pemanggil yang memakai HTTP client WAJIB mematikan follow-redirect;
//!   guard ini tidak dapat dan tidak akan memvalidasi target redirect.
//! - **API key:** `api_key_secret_ref` HANYA boleh berisi secret reference
//!   (`secret://...`); key nyata tidak pernah berada di crate/schema ini (§7.2 wajib #1).
//! - **Default profil = mati total** (semua false/disabled, retries 0) sesuai §7.2.
//!
//! Std-only, tanpa `unsafe`, tanpa panic di library path, tanpa dependency apa pun.

#![forbid(unsafe_code)]

pub mod agents;

/// Protokol provider AI (kontrak SPEC-CONTRACT I-1; contoh §7.2 `openai-compatible`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderProtocol {
    /// Endpoint kompatibel API OpenAI (base URL + key kustom; kompatibilitas API tidak
    /// membuktikan endpoint tepercaya — §7.2).
    OpenAiCompatible,
    /// Provider kustom yang diverifikasi operator (kompatibilitas API wajib diuji — §7.2).
    Custom,
}

/// Klasifikasi data yang boleh dikirim ke provider (FR-11, §7.2 wajib #5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataClass {
    /// Dokumentasi publik.
    PublicDocs,
    /// Metadata simulasi yang sudah direduksi (tanpa rahasia signer/alamat sensitif/PII).
    RedactedSimulationMetadata,
}

/// Profil provider AI (schema §7.2; kontrak SPEC-CONTRACT I-1).
///
/// `api_key_secret_ref` adalah **secret reference** (`secret://...`) — key nyata tidak
/// pernah disimpan di sini. Default = profil mati total.
#[derive(Clone, Debug, PartialEq)]
pub struct AiProfile {
    /// ID profil administratif (mis. `research-provider-1`).
    pub id: String,
    /// Protokol provider.
    pub protocol: ProviderProtocol,
    /// Base URL — wajib lolos [`OriginGuard::validate`] terhadap allowlist operator
    /// sebelum profil boleh diaktifkan. Tidak boleh berasal dari output model/prompt
    /// (§7.2 wajib #3).
    pub base_url: String,
    /// Secret reference (`secret://...`) — TIDAK boleh berisi key nyata (§7.2 wajib #1).
    pub api_key_secret_ref: String,
    /// Model yang diizinkan operator (default kosong = tidak ada model).
    pub allowed_models: Vec<String>,
    /// Kelas data yang diizinkan (default kosong = tidak ada data dikirim).
    pub allowed_data_classes: Vec<DataClass>,
    /// Timeout request (ms). Default 0 = tidak dikonfigurasi (fail-closed).
    pub timeout_ms: u64,
    /// Retry maksimum — rendah sesuai §7.2; default 0 = tanpa retry.
    pub max_retries: u32,
    /// Tools AI — default `false` (read-only AI plane, §8).
    pub tools_enabled: bool,
    /// Kemampuan sign — default `false` dan HARUS tetap `false`; key ada di luar
    /// proses AI (§8.1, §12 rule 7).
    pub can_sign: bool,
    /// Kemampuan submit transaksi — default `false` (§7.1 L3 gate, §12 rule 7).
    pub can_submit_transactions: bool,
    /// Profil aktif — default `false` (semua profil disabled sampai persetujuan owner).
    pub enabled: bool,
}

impl Default for AiProfile {
    /// Default = profil mati total (§7.2): tidak enabled, tanpa tools, tidak boleh
    /// sign/submit, tanpa model/klas data, tanpa base URL, retries 0.
    fn default() -> Self {
        Self {
            id: String::new(),
            protocol: ProviderProtocol::Custom,
            base_url: String::new(),
            api_key_secret_ref: String::new(),
            allowed_models: Vec::new(),
            allowed_data_classes: Vec::new(),
            timeout_ms: 0,
            max_retries: 0,
            tools_enabled: false,
            can_sign: false,
            can_submit_transactions: false,
            enabled: false,
        }
    }
}

/// Kesalahan validasi origin [`OriginGuard::validate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardError {
    /// URL tidak dapat diparse tekstual (tanpa `://`, authority kosong, IPv6 tanpa `]`).
    MalformedUrl,
    /// Skema bukan `https` (HTTPS-only wajib, §7.2).
    NotHttps,
    /// Authority mengandung userinfo (`user@host`) — ditolak (§7.2: blokir bentuk
    /// yang dapat menyembunyikan host asli).
    UserinfoPresent,
    /// Host berbentuk loopback/private/link-local/unspecified — SSRF block (§7.2/§8).
    HostForbidden(&'static str),
    /// Host tidak tercantum di allowlist administrator (allowlist kosong juga gagal
    /// dengan varian ini — fail-closed).
    HostNotAllowlisted,
}

impl std::fmt::Display for GuardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GuardError::MalformedUrl => {
                write!(f, "base_url malformed (expect https://host[:port]/path)")
            }
            GuardError::NotHttps => {
                write!(f, "base_url scheme must be https (HTTPS-only, section 7.2)")
            }
            GuardError::UserinfoPresent => write!(
                f,
                "base_url authority contains userinfo@ (rejected, section 7.2)"
            ),
            GuardError::HostForbidden(tag) => write!(
                f,
                "base_url host forbidden: {tag} (SSRF guard, section 7.2/8)"
            ),
            GuardError::HostNotAllowlisted => {
                write!(
                    f,
                    "base_url host is not in the administrator allowlist (section 7.2)"
                )
            }
        }
    }
}

impl std::error::Error for GuardError {}

/// Guard origin SSRF (§7.2/§8): HTTPS-only, allowlist host, tolak userinfo, tolak
/// host loopback/private/link-local/unspecified — semua **cek tekstual** (lihat batas
/// di header crate). Tanpa state, tanpa I/O.
#[derive(Clone, Copy, Debug, Default)]
pub struct OriginGuard;

impl OriginGuard {
    /// Validasi `base_url` terhadap `allowlist` (daftar host, dibandingkan case-
    /// insensitive, exact match tanpa wildcard/subdomain — fail-closed).
    ///
    /// Urutan pemeriksaan: parse/skema → userinfo → host terlarang (SSRF; berjalan
    /// TERLEPAS dari isi allowlist) → keanggotaan allowlist. `Ok(())` berarti lolos
    /// guard tekstual ini — BUKAN jaminan keamanan penuh (lihat batas di header crate).
    pub fn validate(&self, base_url: &str, allowlist: &[String]) -> Result<(), GuardError> {
        let host = parse_https_host(base_url)?;
        let lowered = host.to_ascii_lowercase();
        if let Some(tag) = forbidden_reason(&lowered) {
            return Err(GuardError::HostForbidden(tag));
        }
        if allowlist.is_empty() {
            return Err(GuardError::HostNotAllowlisted);
        }
        if allowlist
            .iter()
            .any(|entry| entry.trim().to_ascii_lowercase() == lowered)
        {
            Ok(())
        } else {
            Err(GuardError::HostNotAllowlisted)
        }
    }
}

/// Parse tekstual `https://[host][:port][/path][?query][#frag]` dan kembalikan host.
///
/// Skema case-insensitive; hanya `https` diterima. Userinfo (`@`) ditolak. Port
/// di-strip hanya untuk bentuk `host:port` single-colon (hostname); IPv6 wajib
/// bracketed untuk strip port. Tanpa panic: semua pemotongan pada batas byte ASCII.
fn parse_https_host(raw: &str) -> Result<&str, GuardError> {
    let sep = raw.find("://").ok_or(GuardError::MalformedUrl)?;
    let scheme = &raw[..sep];
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(GuardError::NotHttps);
    }
    let rest = &raw[sep + 3..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return Err(GuardError::MalformedUrl);
    }
    if authority.contains('@') {
        return Err(GuardError::UserinfoPresent);
    }
    let host = if let Some(inner) = authority.strip_prefix('[') {
        // Bentuk bracketed IPv6: "[::1]:443" → host "::1".
        let close = inner.find(']').ok_or(GuardError::MalformedUrl)?;
        &inner[..close]
    } else {
        // Strip ":port" hanya bila tepat satu ':' sebelum port berupa digit.
        // IPv6 non-bracketed (banyak ':') tidak di-strip → fail-closed (tidak cocok
        // allowlist) dan tetap diperiksa oleh aturan prefix IPv6 di `forbidden_reason`.
        match authority.rfind(':') {
            Some(pos)
                if pos > 0
                    && authority[pos + 1..].bytes().all(|b| b.is_ascii_digit())
                    && !authority[..pos].contains(':') =>
            {
                &authority[..pos]
            }
            _ => authority,
        }
    };
    if host.is_empty() {
        return Err(GuardError::MalformedUrl);
    }
    Ok(host)
}

/// Klasifikasi tekstual host terlarang (SSRF, §7.2/§8). Range: `0.0.0.0/8`,
/// `10.0.0.0/8`, `127.0.0.0/8`, `169.254.0.0/16` (termasuk metadata service),
/// `172.16.0.0/12`, `192.168.0.0/16`, `::1`, `::` (unspecified), `fc00::/7`,
/// `fe80::/10`, plus hostname `localhost` dan IPv4-mapped IPv6 (`::ffff:a.b.c.d`)
/// bila bagian IPv4-nya terlarang.
fn forbidden_reason(h: &str) -> Option<&'static str> {
    if h == "localhost" || h.ends_with(".localhost") {
        return Some("loopback hostname (localhost)");
    }
    if let Some(octets) = parse_ipv4(h) {
        return classify_ipv4(&octets);
    }
    if let Some(mapped) = h.strip_prefix("::ffff:") {
        if let Some(octets) = parse_ipv4(mapped) {
            return classify_ipv4(&octets);
        }
    }
    if h == "::1" {
        return Some("IPv6 loopback (::1)");
    }
    if h == "::" {
        return Some("IPv6 unspecified address (::)");
    }
    if h.contains(':') {
        // Cek prefix hanya pada bentuk IPv6-like (mengandung ':') agar hostname
        // biasa yang kebetulan berawalan "fc"/"fd"/"fe8.." tidak salah ditolak.
        if h.starts_with("fc") || h.starts_with("fd") {
            return Some("IPv6 unique-local (fc00::/7)");
        }
        if h.starts_with("fe8")
            || h.starts_with("fe9")
            || h.starts_with("fea")
            || h.starts_with("feb")
        {
            return Some("IPv6 link-local (fe80::/10)");
        }
    }
    None
}

/// Parse bentuk IPv4 dotted-quad tekstual yang ketat (4 oktet, masing-masing 0..=255,
/// tanpa bagian kosong). Bentuk non-standar tidak dijanjikan (batas di header crate).
fn parse_ipv4(h: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = h.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return None;
        }
        out[i] = part.parse::<u8>().ok()?;
    }
    Some(out)
}

/// Klasifikasi oktet IPv4 terlarang (dua oktet pertama cukup untuk range di bawah).
fn classify_ipv4(o: &[u8; 4]) -> Option<&'static str> {
    let (a, b) = (o[0], o[1]);
    if a == 0 {
        Some("IPv4 0.0.0.0/8 (this-network/unspecified)")
    } else if a == 10 {
        Some("IPv4 private (10.0.0.0/8)")
    } else if a == 127 {
        Some("IPv4 loopback (127.0.0.0/8)")
    } else if a == 169 && b == 254 {
        Some("IPv4 link-local (169.254.0.0/16, incl. metadata service)")
    } else if a == 172 && (16..=31).contains(&b) {
        Some("IPv4 private (172.16.0.0/12)")
    } else if a == 192 && b == 168 {
        Some("IPv4 private (192.168.0.0/16)")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowlist(host: &str) -> Vec<String> {
        vec![host.to_string()]
    }

    fn assert_forbidden(url: &str) {
        // Allowlist sengaja memuat host yang sama: guard SSRF wajib menang TERLEPAS
        // dari isi allowlist yang salah konfigurasi (fail-closed).
        let host = url
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .unwrap_or("");
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let allow = allowlist(host);
        match OriginGuard.validate(url, &allow) {
            Err(GuardError::HostForbidden(tag)) => assert!(!tag.is_empty()),
            other => panic!("expected HostForbidden for {url}, got {other:?}"),
        }
    }

    // ---------- Terima: host allowlisted https ----------

    #[test]
    fn https_allowlisted_host_accepted() {
        assert_eq!(
            OriginGuard.validate(
                "https://provider.example/v1",
                &allowlist("provider.example")
            ),
            Ok(())
        );
    }

    #[test]
    fn scheme_and_host_case_insensitive() {
        assert_eq!(
            OriginGuard.validate(
                "HTTPS://PROVIDER.EXAMPLE/v1",
                &allowlist("provider.example")
            ),
            Ok(())
        );
    }

    #[test]
    fn port_is_stripped_for_host_allowlist_match() {
        assert_eq!(
            OriginGuard.validate(
                "https://provider.example:8443/v1",
                &allowlist("provider.example")
            ),
            Ok(())
        );
    }

    #[test]
    fn root_url_without_path_accepted() {
        assert_eq!(
            OriginGuard.validate("https://provider.example", &allowlist("provider.example")),
            Ok(())
        );
    }

    // ---------- Tolak: http ----------

    #[test]
    fn http_is_rejected() {
        assert_eq!(
            OriginGuard.validate("http://provider.example/v1", &allowlist("provider.example")),
            Err(GuardError::NotHttps)
        );
    }

    #[test]
    fn ftp_and_unknown_schemes_rejected() {
        assert_eq!(
            OriginGuard.validate("ftp://provider.example", &allowlist("provider.example")),
            Err(GuardError::NotHttps)
        );
    }

    // ---------- Tolak: host tidak di allowlist / allowlist kosong ----------

    #[test]
    fn host_not_in_allowlist_rejected() {
        assert_eq!(
            OriginGuard.validate(
                "https://attacker.example/v1",
                &allowlist("provider.example")
            ),
            Err(GuardError::HostNotAllowlisted)
        );
    }

    #[test]
    fn empty_allowlist_rejected_fail_closed() {
        assert_eq!(
            OriginGuard.validate("https://provider.example/v1", &[]),
            Err(GuardError::HostNotAllowlisted)
        );
    }

    #[test]
    fn subdomain_of_allowlisted_host_rejected() {
        // Exact match: wildcard/subdomain tidak diizinkan (fail-closed).
        assert_eq!(
            OriginGuard.validate(
                "https://evil.provider.example/v1",
                &allowlist("provider.example")
            ),
            Err(GuardError::HostNotAllowlisted)
        );
    }

    // ---------- Tolak: userinfo ----------

    #[test]
    fn userinfo_rejected() {
        assert_eq!(
            OriginGuard.validate(
                "https://user:pass@provider.example/v1",
                &allowlist("provider.example")
            ),
            Err(GuardError::UserinfoPresent)
        );
    }

    // ---------- Tolak: URL malformed ----------

    #[test]
    fn malformed_urls_rejected() {
        assert_eq!(
            OriginGuard.validate("provider.example", &allowlist("provider.example")),
            Err(GuardError::MalformedUrl)
        );
        assert_eq!(
            OriginGuard.validate("https:///v1", &allowlist("provider.example")),
            Err(GuardError::MalformedUrl)
        );
        assert_eq!(
            OriginGuard.validate("https://[::1/v1", &allowlist("::1")),
            Err(GuardError::MalformedUrl)
        );
    }

    // ---------- Tolak: IPv4 loopback/private/link-local/unspecified ----------

    #[test]
    fn forbidden_ipv4_addresses_rejected_even_if_allowlisted() {
        for host in [
            "127.0.0.1",
            "127.255.255.255",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "0.1.2.3",
        ] {
            assert_forbidden(&format!("https://{host}/v1"));
        }
    }

    #[test]
    fn forbidden_ipv6_addresses_rejected_even_if_allowlisted() {
        for host in [
            "[::1]",
            "::1",
            "[::]",
            "::",
            "[fc00::1]",
            "fc00::1",
            "fd12:3456::1",
            "[fe80::1]",
            "fe80::1",
            "febf::1",
        ] {
            assert_forbidden(&format!("https://{host}/v1"));
        }
    }

    #[test]
    fn localhost_hostname_rejected_even_if_allowlisted() {
        assert_forbidden("https://localhost/v1");
        assert_forbidden("https://api.localhost/v1");
    }

    #[test]
    fn ipv4_mapped_ipv6_loopback_rejected() {
        assert_forbidden("https://[::ffff:127.0.0.1]/v1");
        assert_forbidden("https://::ffff:10.0.0.5/v1");
    }

    #[test]
    fn boundary_172_32_is_not_forbidden_but_must_be_allowlisted() {
        // 172.32.0.1 di luar 172.16/12 → bukan HostForbidden; tetap ditolak karena
        // tidak ada di allowlist (urutan cek: forbidden dulu, lalu allowlist).
        assert_eq!(
            OriginGuard.validate("https://172.32.0.1/v1", &[]),
            Err(GuardError::HostNotAllowlisted)
        );
    }

    #[test]
    fn hostname_with_fc_prefix_but_not_ipv6_is_not_forbidden_by_ip_rules() {
        // "fc-admin.example" tidak mengandung ':' → tidak masuk aturan prefix IPv6;
        // tetap ditolak karena tidak allowlisted.
        assert_eq!(
            OriginGuard.validate("https://fc-admin.example/v1", &[]),
            Err(GuardError::HostNotAllowlisted)
        );
    }

    // ---------- Profil default mati total ----------

    #[test]
    fn default_profile_is_fully_disabled() {
        let p = AiProfile::default();
        assert!(!p.enabled);
        assert!(!p.can_sign);
        assert!(!p.can_submit_transactions);
        assert!(!p.tools_enabled);
        assert!(p.allowed_models.is_empty());
        assert!(p.allowed_data_classes.is_empty());
        assert!(p.base_url.is_empty());
        assert!(p.api_key_secret_ref.is_empty());
        assert_eq!(p.timeout_ms, 0);
        assert_eq!(p.max_retries, 0);
    }

    #[test]
    fn profile_schema_matches_blueprint_section_7_2_example_shape() {
        // Contoh §7.2 (tools/can_sign/can_submit semuanya false) — nilai fixture uji,
        // bukan endpoint/provider yang disetujui.
        let p = AiProfile {
            id: "research-provider-fixture".to_string(),
            protocol: ProviderProtocol::OpenAiCompatible,
            base_url: "https://provider.example/v1".to_string(),
            api_key_secret_ref: "secret://flash-loan-hunter/research-provider-fixture".to_string(),
            allowed_models: vec!["model-id-approved-by-operator".to_string()],
            allowed_data_classes: vec![
                DataClass::PublicDocs,
                DataClass::RedactedSimulationMetadata,
            ],
            timeout_ms: 15_000,
            max_retries: 1,
            tools_enabled: false,
            can_sign: false,
            can_submit_transactions: false,
            enabled: false,
        };
        assert!(!p.can_sign);
        assert!(!p.can_submit_transactions);
        assert!(!p.tools_enabled);
        assert!(!p.enabled);
        assert!(p.api_key_secret_ref.starts_with("secret://"));
    }

    #[test]
    fn guard_error_display_is_descriptive() {
        assert!(GuardError::NotHttps.to_string().contains("https"));
        assert!(GuardError::HostForbidden("IPv4 loopback (127.0.0.0/8)")
            .to_string()
            .contains("127.0.0.0/8"));
    }
}
