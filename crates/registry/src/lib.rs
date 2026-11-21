//! # flh-registry — allowlist venue/token dengan status verifikasi bertahap
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §17.1-I1 (5 status verifikasi), §18.1 (field entri), §18.2 (change record), §12.3/§12.10
//! (adapter & token belum terverifikasi ditolak default), §6.3.2 (tanpa auto-discovery);
//! kontrak API antar-crate: docs/evidence/SPEC-CONTRACT.md.
//!
//! Aturan keras crate ini:
//! - Venue hanya diizinkan bila status >= [`VerificationStatus::VerifiedOnchain`] (fail-closed).
//! - Token hanya diizinkan bila identik dengan item `token_allowlist` pada entri venue yang
//!   berstatus >= `VerifiedOnchain` (keputusan FLH-02a: gating venue+token digabung agar
//!   token di venue belum terverifikasi tidak bisa lolos; lihat catatan pada
//!   [`Registry::is_token_allowed`]).
//! - TIDAK ADA fungsi yang menerima alamat arbitrer sebagai diizinkan; tidak ada
//!   auto-discovery (§6.3.2); tidak ada alamat kontrak live di crate ini.
//! - [`Registry::set_status`] wajib membawa change note (§12.12/§18.2); note kosong ditolak.
//! - ZERO dependency eksternal selain `flh-domain`; serializer KV std-only tanpa serde.

#![forbid(unsafe_code)]

use std::fmt;

use flh_domain::{AssetId, ChainRef, ProtocolKind, VenueRef};

/// Status verifikasi integrasi (§17.1-I1, §18.1). Urutan = kepercayaan menaik.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VerificationStatus {
    Unsupported,
    Documented,
    VerifiedOnchain,
    StagingTested,
    ProductionApproved,
}

impl VerificationStatus {
    /// Rank kepercayaan: `Unsupported`=0 … `ProductionApproved`=4.
    pub const fn rank(self) -> u8 {
        match self {
            VerificationStatus::Unsupported => 0,
            VerificationStatus::Documented => 1,
            VerificationStatus::VerifiedOnchain => 2,
            VerificationStatus::StagingTested => 3,
            VerificationStatus::ProductionApproved => 4,
        }
    }

    /// Syarat venue diizinkan: status >= `VerifiedOnchain` (§17.1-I1; fail-closed).
    pub const fn clears_venue_gate(self) -> bool {
        self.rank() >= VerificationStatus::VerifiedOnchain.rank()
    }

    /// Token kanonik untuk serializer KV (identik dengan daftar status §18.1).
    pub const fn as_str(self) -> &'static str {
        match self {
            VerificationStatus::Unsupported => "unsupported",
            VerificationStatus::Documented => "documented",
            VerificationStatus::VerifiedOnchain => "verified-onchain",
            VerificationStatus::StagingTested => "staging-tested",
            VerificationStatus::ProductionApproved => "production-approved",
        }
    }

    /// Parse strict (cocok eksak, lowercase); `None` bila tidak dikenal (fail-closed).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "unsupported" => Some(VerificationStatus::Unsupported),
            "documented" => Some(VerificationStatus::Documented),
            "verified-onchain" => Some(VerificationStatus::VerifiedOnchain),
            "staging-tested" => Some(VerificationStatus::StagingTested),
            "production-approved" => Some(VerificationStatus::ProductionApproved),
            _ => None,
        }
    }
}

/// Entri registry per venue. Field sesuai kontrak SPEC-CONTRACT.md (pemetaan §18.1
/// fase ini); field evidence register yang lebih kaya (factory/program ID, code hash,
/// verifier, parameter fee/pause) ditampung sementara lewat `notes`/`evidence_url`
/// sampai keputusan skema final (§18.1, owner decision).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenueEntry {
    pub venue: VenueRef,
    pub market: String,
    pub token_allowlist: Vec<AssetId>,
    pub status: VerificationStatus,
    pub evidence_url: String,
    pub verified_at_ms: u64,
    pub abi_or_idl_hash: String,
    pub notes: String,
}

/// Error registry (manual enum + Display + std::error::Error; tanpa panic di lib).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// Dua entri memakai (protocol, address) yang sama — ditolak saat konstruksi (fail-closed).
    DuplicateVenue { index: usize },
    /// Index entri tidak ada — ditolak, bukan diabaikan diam-diam.
    EntryIndexOutOfBounds { index: usize, len: usize },
    /// Change note kosong/whitespace — §12.12: setiap perubahan wajib beralasan.
    EmptyChangeNote,
    /// Serializer KV: input tidak valid (kunci/urutan/angka/escape salah) — fail-closed.
    Parse { line: usize, reason: String },
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::DuplicateVenue { index } => {
                write!(f, "duplicate venue pada index {} (fail-closed)", index)
            }
            RegistryError::EntryIndexOutOfBounds { index, len } => {
                write!(f, "entry index {} di luar jangkauan (len={})", index, len)
            }
            RegistryError::EmptyChangeNote => {
                write!(
                    f,
                    "change note kosong; setiap perubahan wajib beralasan (§12.12)"
                )
            }
            RegistryError::Parse { line, reason } => {
                write!(f, "parse KV gagal di baris {}: {}", line, reason)
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Catatan perubahan status (pola §18.2). Audit trail runtime pada instance registry;
/// tidak diserialisasi ke KV v1 (bukti perubahan lengkap — pemilik, tes, tanggal,
/// rollback — ada di docs/evidence sesuai §18.1/§18.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRecord {
    pub entry_index: usize,
    pub from: VerificationStatus,
    pub to: VerificationStatus,
    pub note: String,
}

/// Registry allowlist. Konstruksi menolak duplikat venue; pencocokan venue bersifat
/// eksak (protocol + address, case-sensitive) tanpa normalisasi — fail-closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    entries: Vec<VenueEntry>,
    change_log: Vec<ChangeRecord>,
}

impl Registry {
    /// Membangun registry; menolak entri dengan (protocol, address) duplikat
    /// (keputusan FLH-02a: duplikat = konfigurasi ambigu = ditolak, bukan didedup).
    pub fn new(entries: Vec<VenueEntry>) -> Result<Self, RegistryError> {
        for (i, a) in entries.iter().enumerate() {
            for (j, b) in entries.iter().enumerate().skip(i + 1) {
                if a.venue.protocol == b.venue.protocol && a.venue.address == b.venue.address {
                    return Err(RegistryError::DuplicateVenue { index: j });
                }
            }
        }
        Ok(Registry {
            entries,
            change_log: Vec::new(),
        })
    }

    /// Entri registry (read-only view).
    pub fn entries(&self) -> &[VenueEntry] {
        &self.entries
    }

    /// Audit trail perubahan status (§18.2) pada instance ini.
    pub fn change_log(&self) -> &[ChangeRecord] {
        &self.change_log
    }

    /// Venue diizinkan HANYA bila ada entri eksak (protocol + address) dengan status
    /// >= `VerifiedOnchain` (§17.1-I1). Registry kosong → selalu `false` (fail-closed).
    pub fn is_venue_allowed(&self, venue: &VenueRef) -> bool {
        self.entries.iter().any(|e| {
            e.venue.protocol == venue.protocol
                && e.venue.address == venue.address
                && e.status.clears_venue_gate()
        })
    }

    /// Token diizinkan HANYA bila identik penuh (chain + address_or_mint + symbol +
    /// decimals — equality strict `AssetId`) dengan item `token_allowlist` pada entri
    /// venue yang berstatus >= `VerifiedOnchain`. Konsekuensi keputusan FLH-02a:
    /// token di venue `Documented`/`Unsupported` TIDAK lolos meski tercantum di
    /// allowlist-nya (venue+token digabung; §12.10).
    pub fn is_token_allowed(&self, asset: &AssetId) -> bool {
        self.entries
            .iter()
            .any(|e| e.status.clears_venue_gate() && e.token_allowlist.iter().any(|t| t == asset))
    }

    /// Mengubah status entri `entry_index` dengan catatan perubahan (§18.2).
    /// Note kosong/whitespace ditolak (§12.12); index di luar jangkauan ditolak.
    /// Perubahan dicatat ke [`Registry::change_log`].
    pub fn set_status(
        &mut self,
        entry_index: usize,
        new_status: VerificationStatus,
        change_note: &str,
    ) -> Result<(), RegistryError> {
        let len = self.entries.len();
        let entry =
            self.entries
                .get_mut(entry_index)
                .ok_or(RegistryError::EntryIndexOutOfBounds {
                    index: entry_index,
                    len,
                })?;
        if change_note.trim().is_empty() {
            return Err(RegistryError::EmptyChangeNote);
        }
        let from = entry.status;
        entry.status = new_status;
        self.change_log.push(ChangeRecord {
            entry_index,
            from,
            to: new_status,
            note: change_note.to_string(),
        });
        Ok(())
    }

    /// Serialisasi KV std-only (format v1, deterministik, tanpa serde). Baris `#…`
    /// adalah komentar; nilai string di-escape (`\`, newline, CR) agar tetap satu
    /// baris fisik. Roundtrip [`Registry::from_kv_lines`]([`Registry::to_kv_lines`]())
    /// wajib identik untuk field entri.
    pub fn to_kv_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(
            "# flh-registry kv v1 (std-only; kontrak: docs/evidence/SPEC-CONTRACT.md)".to_string(),
        );
        lines.push(format!("entry.count={}", self.entries.len()));
        for (i, e) in self.entries.iter().enumerate() {
            lines.push(kv_line(
                &format!("e.{}.venue.protocol", i),
                &e.venue.protocol.encode(),
            ));
            lines.push(kv_line(&format!("e.{}.venue.address", i), &e.venue.address));
            lines.push(kv_line(&format!("e.{}.market", i), &e.market));
            lines.push(format!(
                "e.{}.allowlist.count={}",
                i,
                e.token_allowlist.len()
            ));
            for (j, t) in e.token_allowlist.iter().enumerate() {
                lines.push(kv_line(
                    &format!("e.{}.allowlist.{}.chain", i, j),
                    &t.chain.encode(),
                ));
                lines.push(kv_line(
                    &format!("e.{}.allowlist.{}.address", i, j),
                    &t.address_or_mint,
                ));
                lines.push(kv_line(
                    &format!("e.{}.allowlist.{}.symbol", i, j),
                    &t.symbol,
                ));
                lines.push(format!("e.{}.allowlist.{}.decimals={}", i, j, t.decimals));
            }
            lines.push(format!("e.{}.status={}", i, e.status.as_str()));
            lines.push(kv_line(&format!("e.{}.evidence_url", i), &e.evidence_url));
            lines.push(format!("e.{}.verified_at_ms={}", i, e.verified_at_ms));
            lines.push(kv_line(
                &format!("e.{}.abi_or_idl_hash", i),
                &e.abi_or_idl_hash,
            ));
            lines.push(kv_line(&format!("e.{}.notes", i), &e.notes));
        }
        lines
    }

    /// Parse KV v1 secara strict (fail-closed): kunci tidak sesuai urutan, baris
    /// berlebih, angka tidak valid, escape tidak dikenal, atau venue duplikat →
    /// `Err(RegistryError::Parse)`. Instance hasil mulai dengan `change_log` kosong.
    pub fn from_kv_lines(lines: &[String]) -> Result<Self, RegistryError> {
        let data: Vec<(usize, &str)> = lines
            .iter()
            .enumerate()
            .map(|(i, l)| (i + 1, l.as_str()))
            .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
            .collect();
        let mut pos = 0usize;

        let (ln, count_raw) = take_value(&data, &mut pos, "entry.count")?;
        let count: usize = count_raw
            .parse()
            .map_err(|_| parse_err(ln, "entry.count bukan usize valid", count_raw))?;

        let mut entries = Vec::new();
        for i in 0..count {
            let (ln, proto_raw) = take_value(&data, &mut pos, &format!("e.{}.venue.protocol", i))?;
            let proto_plain = unescape(proto_raw)
                .ok_or_else(|| parse_err(ln, "escape tidak valid", proto_raw))?;
            let protocol = ProtocolKind::decode(&proto_plain)
                .ok_or_else(|| parse_err(ln, "protocol tidak dikenal", &proto_plain))?;

            let (ln, addr_raw) = take_value(&data, &mut pos, &format!("e.{}.venue.address", i))?;
            let address =
                unescape(addr_raw).ok_or_else(|| parse_err(ln, "escape tidak valid", addr_raw))?;

            let (ln, market_raw) = take_value(&data, &mut pos, &format!("e.{}.market", i))?;
            let market = unescape(market_raw)
                .ok_or_else(|| parse_err(ln, "escape tidak valid", market_raw))?;

            let (ln, alen_raw) = take_value(&data, &mut pos, &format!("e.{}.allowlist.count", i))?;
            let allowlist_len: usize = alen_raw
                .parse()
                .map_err(|_| parse_err(ln, "allowlist.count bukan usize valid", alen_raw))?;

            let mut token_allowlist = Vec::new();
            for j in 0..allowlist_len {
                let (ln, chain_raw) =
                    take_value(&data, &mut pos, &format!("e.{}.allowlist.{}.chain", i, j))?;
                let chain_plain = unescape(chain_raw)
                    .ok_or_else(|| parse_err(ln, "escape tidak valid", chain_raw))?;
                let chain = ChainRef::decode(&chain_plain)
                    .ok_or_else(|| parse_err(ln, "chain tidak dikenal", &chain_plain))?;

                let (ln, tok_addr) =
                    take_value(&data, &mut pos, &format!("e.{}.allowlist.{}.address", i, j))?;
                let address_or_mint = unescape(tok_addr)
                    .ok_or_else(|| parse_err(ln, "escape tidak valid", tok_addr))?;

                let (ln, sym) =
                    take_value(&data, &mut pos, &format!("e.{}.allowlist.{}.symbol", i, j))?;
                let symbol =
                    unescape(sym).ok_or_else(|| parse_err(ln, "escape tidak valid", sym))?;

                let (ln, dec_raw) = take_value(
                    &data,
                    &mut pos,
                    &format!("e.{}.allowlist.{}.decimals", i, j),
                )?;
                let decimals: u8 = dec_raw
                    .parse()
                    .map_err(|_| parse_err(ln, "decimals bukan u8 valid", dec_raw))?;

                token_allowlist.push(AssetId {
                    chain,
                    address_or_mint,
                    symbol,
                    decimals,
                });
            }

            let (ln, st_raw) = take_value(&data, &mut pos, &format!("e.{}.status", i))?;
            let st_plain =
                unescape(st_raw).ok_or_else(|| parse_err(ln, "escape tidak valid", st_raw))?;
            let status = VerificationStatus::parse(&st_plain)
                .ok_or_else(|| parse_err(ln, "status tidak dikenal", &st_plain))?;

            let (ln, ev_raw) = take_value(&data, &mut pos, &format!("e.{}.evidence_url", i))?;
            let evidence_url =
                unescape(ev_raw).ok_or_else(|| parse_err(ln, "escape tidak valid", ev_raw))?;

            let (ln, ver_raw) = take_value(&data, &mut pos, &format!("e.{}.verified_at_ms", i))?;
            let verified_at_ms: u64 = ver_raw
                .parse()
                .map_err(|_| parse_err(ln, "verified_at_ms bukan u64 valid", ver_raw))?;

            let (ln, hash_raw) = take_value(&data, &mut pos, &format!("e.{}.abi_or_idl_hash", i))?;
            let abi_or_idl_hash =
                unescape(hash_raw).ok_or_else(|| parse_err(ln, "escape tidak valid", hash_raw))?;

            let (ln, notes_raw) = take_value(&data, &mut pos, &format!("e.{}.notes", i))?;
            let notes = unescape(notes_raw)
                .ok_or_else(|| parse_err(ln, "escape tidak valid", notes_raw))?;

            entries.push(VenueEntry {
                venue: VenueRef { protocol, address },
                market,
                token_allowlist,
                status,
                evidence_url,
                verified_at_ms,
                abi_or_idl_hash,
                notes,
            });
        }

        if pos < data.len() {
            let (lineno, line) = data[pos];
            return Err(parse_err(
                lineno,
                "baris berlebih setelah entri terakhir",
                line,
            ));
        }

        Registry::new(entries)
    }
}

/// Ambil satu baris `key=value` dengan kunci yang HARUS persis `expected_key`;
/// mengembalikan (nomor baris fisik 1-based, nilai mentah).
fn take_value<'a>(
    data: &[(usize, &'a str)],
    pos: &mut usize,
    expected_key: &str,
) -> Result<(usize, &'a str), RegistryError> {
    match data.get(*pos) {
        Some((lineno, line)) => {
            let (key, value) = match line.split_once('=') {
                Some(kv) => kv,
                None => return Err(parse_err(*lineno, "baris tanpa `=`", line)),
            };
            if key != expected_key {
                return Err(RegistryError::Parse {
                    line: *lineno,
                    reason: format!(
                        "kunci `{}` tidak sesuai; diharapkan `{}`",
                        key, expected_key
                    ),
                });
            }
            *pos += 1;
            Ok((*lineno, value))
        }
        None => Err(RegistryError::Parse {
            line: 0,
            reason: format!("input berakhir lebih awal; diharapkan `{}`", expected_key),
        }),
    }
}

fn parse_err(line: usize, reason: &str, raw: &str) -> RegistryError {
    let raw_short: String = raw.chars().take(80).collect();
    RegistryError::Parse {
        line,
        reason: format!("{}: `{}`", reason, raw_short),
    }
}

/// Satu baris KV dengan nilai ter-escape. Nilai boleh memuat `=` (parser membelah
/// pada `=` pertama; kunci yang dibangkitkan tidak pernah memuat `=`).
fn kv_line(key: &str, value: &str) -> String {
    format!("{}={}", key, escape(value))
}

/// Escape nilai string: `\` → `\\`, newline → `\n`, CR → `\r`.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

/// Kebalikan [`escape`]; escape sequence tak dikenal/menggantung → `None` (fail-closed).
fn unescape(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                let _ = other;
                return None;
            }
            None => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::{ChainId, Cluster};

    fn evm_token(address: &str, symbol: &str, decimals: u8) -> AssetId {
        AssetId {
            chain: ChainRef::Evm(ChainId(1)),
            address_or_mint: address.to_string(),
            symbol: symbol.to_string(),
            decimals,
        }
    }

    fn entry(
        protocol: ProtocolKind,
        address: &str,
        status: VerificationStatus,
        tokens: Vec<AssetId>,
    ) -> VenueEntry {
        VenueEntry {
            venue: VenueRef {
                protocol,
                address: address.to_string(),
            },
            market: "TEST-MARKET-FIXTURE".to_string(),
            token_allowlist: tokens,
            status,
            evidence_url: "https://example.test/evidence-fixture".to_string(),
            verified_at_ms: 1_700_000_000_000,
            abi_or_idl_hash: "sha256-fixture-deadbeef".to_string(),
            notes: "fixture uji — bukan deployment live".to_string(),
        }
    }

    fn aave_fixture(address: &str, status: VerificationStatus) -> VenueEntry {
        entry(
            ProtocolKind::AaveV3,
            address,
            status,
            vec![
                evm_token("0xTEST-USDC-FIXTURE", "USDC", 6),
                evm_token("0xTEST-WETH-FIXTURE", "WETH", 18),
            ],
        )
    }

    #[test]
    fn venue_gate_only_verified_onchain_and_above() {
        let registry = Registry::new(vec![
            aave_fixture("0xPOOL-UNSUPPORTED", VerificationStatus::Unsupported),
            aave_fixture("0xPOOL-DOCUMENTED", VerificationStatus::Documented),
            aave_fixture("0xPOOL-VERIFIED", VerificationStatus::VerifiedOnchain),
            aave_fixture("0xPOOL-STAGING", VerificationStatus::StagingTested),
            aave_fixture("0xPOOL-PROD", VerificationStatus::ProductionApproved),
        ])
        .expect("fixture valid");

        let venues = [
            ("0xPOOL-UNSUPPORTED", false),
            ("0xPOOL-DOCUMENTED", false),
            ("0xPOOL-VERIFIED", true),
            ("0xPOOL-STAGING", true),
            ("0xPOOL-PROD", true),
        ];
        for (addr, expected) in venues {
            let venue = VenueRef {
                protocol: ProtocolKind::AaveV3,
                address: addr.to_string(),
            };
            assert_eq!(registry.is_venue_allowed(&venue), expected, "{}", addr);
        }
        // address mirip tapi tidak sama → ditolak (pencocokan eksak)
        let spoof = VenueRef {
            protocol: ProtocolKind::AaveV3,
            address: "0xPOOL-VERIFIEDX".to_string(),
        };
        assert!(!registry.is_venue_allowed(&spoof));
        // protocol berbeda pada address sama → ditolak
        let wrong_proto = VenueRef {
            protocol: ProtocolKind::Unknown("unlisted".to_string()),
            address: "0xPOOL-VERIFIED".to_string(),
        };
        assert!(!registry.is_venue_allowed(&wrong_proto));
    }

    #[test]
    fn token_gate_allowlist_strict() {
        let registry = Registry::new(vec![
            aave_fixture("0xPOOL-VERIFIED", VerificationStatus::VerifiedOnchain),
            aave_fixture("0xPOOL-DOCUMENTED", VerificationStatus::Documented),
        ])
        .expect("fixture valid");

        let usdc = evm_token("0xTEST-USDC-FIXTURE", "USDC", 6);
        assert!(registry.is_token_allowed(&usdc));
        // token tidak ada di allowlist → ditolak
        assert!(!registry.is_token_allowed(&evm_token("0xTEST-OTHER", "OTHER", 6)));
        // token sama tapi decimals berbeda → ditolak (equality strict)
        assert!(!registry.is_token_allowed(&evm_token("0xTEST-USDC-FIXTURE", "USDC", 18)));
        // token tercantum di venue belum terverifikasi → ditolak
        let documented_entry = entry(
            ProtocolKind::Unknown("unlisted".to_string()),
            "0xUNLISTED-DOCUMENTED",
            VerificationStatus::Documented,
            vec![evm_token("0xTEST-ONLY-DOCUMENTED", "DOCU", 6)],
        );
        let registry2 = Registry::new(vec![
            aave_fixture("0xPOOL-VERIFIED", VerificationStatus::VerifiedOnchain),
            documented_entry,
        ])
        .expect("fixture valid");
        assert!(!registry2.is_token_allowed(&evm_token("0xTEST-ONLY-DOCUMENTED", "DOCU", 6)));
    }

    #[test]
    fn duplicate_venue_rejected() {
        let res = Registry::new(vec![
            aave_fixture("0xPOOL-DUP", VerificationStatus::VerifiedOnchain),
            aave_fixture("0xPOOL-DUP", VerificationStatus::Documented),
        ]);
        assert_eq!(res, Err(RegistryError::DuplicateVenue { index: 1 }));
    }

    #[test]
    fn empty_registry_allows_nothing() {
        let registry = Registry::new(Vec::new()).expect("registry kosong valid");
        let venue = VenueRef {
            protocol: ProtocolKind::AaveV3,
            address: "0xANY".to_string(),
        };
        assert!(!registry.is_venue_allowed(&venue));
        assert!(!registry.is_token_allowed(&evm_token("0xANY", "ANY", 6)));

        let lines = registry.to_kv_lines();
        let parsed = Registry::from_kv_lines(&lines).expect("roundtrip kosong");
        assert!(parsed.entries().is_empty());
        assert_eq!(parsed, registry);
    }

    #[test]
    fn set_status_records_change_note() {
        let mut registry = Registry::new(vec![aave_fixture(
            "0xPOOL-A",
            VerificationStatus::Documented,
        )])
        .expect("fixture valid");

        registry
            .set_status(
                0,
                VerificationStatus::VerifiedOnchain,
                "verifikasi onchain fixture #1 (bukti: docs/evidence)",
            )
            .expect("perubahan valid");
        assert_eq!(
            registry.entries()[0].status,
            VerificationStatus::VerifiedOnchain
        );
        assert_eq!(registry.change_log().len(), 1);
        let rec = &registry.change_log()[0];
        assert_eq!(rec.entry_index, 0);
        assert_eq!(rec.from, VerificationStatus::Documented);
        assert_eq!(rec.to, VerificationStatus::VerifiedOnchain);
        assert!(rec.note.contains("verifikasi onchain fixture #1"));

        // index di luar jangkauan → Err (fail-closed)
        assert_eq!(
            registry.set_status(9, VerificationStatus::Documented, "note"),
            Err(RegistryError::EntryIndexOutOfBounds { index: 9, len: 1 })
        );
        // note kosong/whitespace → Err (§12.12)
        assert_eq!(
            registry.set_status(0, VerificationStatus::Documented, "   "),
            Err(RegistryError::EmptyChangeNote)
        );
        assert_eq!(
            registry.set_status(0, VerificationStatus::Documented, ""),
            Err(RegistryError::EmptyChangeNote)
        );
    }

    #[test]
    fn kv_roundtrip_preserves_entries_and_is_stable() {
        let solana_token = AssetId {
            chain: ChainRef::Solana(Cluster::Devnet),
            address_or_mint: "So11111111111111111111111111111111111111112-fixture".to_string(),
            symbol: "WSOL".to_string(),
            decimals: 9,
        };
        let notes = "catatan dengan = tanda, \\ backslash,\nbaris kedua ✓ unicode。".to_string();
        let mut kamino_fixture = entry(
            ProtocolKind::Kamino,
            "KAMINO-FIXTURE-1",
            VerificationStatus::StagingTested,
            vec![solana_token],
        );
        kamino_fixture.notes = notes.clone();
        let unknown_proto = entry(
            ProtocolKind::Unknown("proto aneh = pertama\nbaris dua".to_string()),
            "0xUNKNOWN-POOL",
            VerificationStatus::VerifiedOnchain,
            Vec::new(),
        );
        let registry = Registry::new(vec![
            aave_fixture("0xPOOL-VERIFIED", VerificationStatus::VerifiedOnchain),
            kamino_fixture,
            unknown_proto,
        ])
        .expect("fixture valid");

        let lines = registry.to_kv_lines();
        let parsed = Registry::from_kv_lines(&lines).expect("roundtrip");
        assert_eq!(parsed.entries(), registry.entries());
        assert!(parsed.change_log().is_empty()); // audit trail runtime tidak di-KV

        // serialisasi deterministik: parse → serialize menghasilkan byte-line identik
        let lines2 = parsed.to_kv_lines();
        assert_eq!(lines2, lines);
        assert!(notes.contains('\n'));
    }

    #[test]
    fn kv_parse_rejects_corruption() {
        let registry = Registry::new(vec![aave_fixture(
            "0xPOOL-VERIFIED",
            VerificationStatus::VerifiedOnchain,
        )])
        .expect("fixture valid");
        let good = registry.to_kv_lines();

        // kunci tidak sesuai urutan
        let mut bad_key = good.clone();
        let idx = bad_key
            .iter()
            .position(|l| l.starts_with("entry.count="))
            .expect("ada");
        bad_key[idx] = "entry.jumlah=1".to_string();
        assert!(matches!(
            Registry::from_kv_lines(&bad_key),
            Err(RegistryError::Parse { .. })
        ));

        // baris tanpa '=' (menggantikan baris market di tengah urutan)
        let mut bad_line = good.clone();
        for l in bad_line.iter_mut() {
            if l.starts_with("e.0.market=") {
                *l = "e.0.market".to_string();
            }
        }
        assert!(matches!(
            Registry::from_kv_lines(&bad_line),
            Err(RegistryError::Parse { .. })
        ));

        // escape tidak dikenal pada nilai
        let mut bad_escape = good.clone();
        for l in bad_escape.iter_mut() {
            if l.starts_with("e.0.notes=") {
                *l = "e.0.notes=angka\\x aneh".to_string();
            }
        }
        assert!(matches!(
            Registry::from_kv_lines(&bad_escape),
            Err(RegistryError::Parse { .. })
        ));

        // baris berlebih setelah entri terakhir
        let mut extra = good.clone();
        extra.push("e.999.notes=phantom".to_string());
        assert!(matches!(
            Registry::from_kv_lines(&extra),
            Err(RegistryError::Parse { .. })
        ));

        // status/angka tidak valid
        let mut bad_status = good.clone();
        for l in bad_status.iter_mut() {
            if l.starts_with("e.0.status=") {
                *l = "e.0.status=verified-offchain".to_string();
            }
        }
        assert!(matches!(
            Registry::from_kv_lines(&bad_status),
            Err(RegistryError::Parse { .. })
        ));
    }

    #[test]
    fn status_kv_roundtrip() {
        let all = [
            VerificationStatus::Unsupported,
            VerificationStatus::Documented,
            VerificationStatus::VerifiedOnchain,
            VerificationStatus::StagingTested,
            VerificationStatus::ProductionApproved,
        ];
        for s in all {
            assert_eq!(VerificationStatus::parse(s.as_str()), Some(s));
        }
        assert_eq!(VerificationStatus::parse("verified"), None);
        assert_eq!(VerificationStatus::parse("VERIFIED-ONCHAIN"), None);
        // gate: hanya >= VerifiedOnchain
        assert!(!VerificationStatus::Unsupported.clears_venue_gate());
        assert!(!VerificationStatus::Documented.clears_venue_gate());
        assert!(VerificationStatus::VerifiedOnchain.clears_venue_gate());
        assert!(VerificationStatus::StagingTested.clears_venue_gate());
        assert!(VerificationStatus::ProductionApproved.clears_venue_gate());
    }

    #[test]
    fn error_display_is_informative() {
        assert_eq!(
            RegistryError::EmptyChangeNote.to_string(),
            "change note kosong; setiap perubahan wajib beralasan (§12.12)"
        );
        assert!(RegistryError::DuplicateVenue { index: 3 }
            .to_string()
            .contains("3"));
        assert!(RegistryError::Parse {
            line: 12,
            reason: "x".to_string()
        }
        .to_string()
        .contains("12"));
    }
}
