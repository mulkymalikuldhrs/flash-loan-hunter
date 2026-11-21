//! `flh-ingestion` — ingestion data pasar read-only (fixture-only, OFFLINE).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.1 (alur: ingestion → state checkpoint & reconciliation), §6.3.1 (komponen ingestion dan
//! state tracking: block/slot cursor, deduplication, freshness), FR-02 (market state; data yang
//! tidak dapat divalidasi → penolakan), P-07 (block/slot tagging + freshness rule), §16.2
//! (invariant). Kontrak API: `docs/evidence/SPEC-CONTRACT.md` (bagian `flh-ingestion`).
//!
//! Fail-closed (§12.4; ENV-03): crate ini TIDAK melakukan I/O jaringan dan tidak memiliki
//! backend live. Satu-satunya implementasi [`MarketDataProvider`] adalah [`FixtureProvider`]
//! (snapshot fixture uji berlabel; angka di dalamnya BUKAN fakta market). Backend live
//! (RPC/subscription) baru boleh ditambahkan SETELAH ADR-008 (provider RPC/relay tepercaya)
//! disetujui owner dengan allowlist endpoint tercatat — penambahan backend adalah keputusan
//! tercatat (§18.2), bukan perubahan diam-diam.

#![forbid(unsafe_code)]

use flh_domain::{Amount, AssetId, ChainRef, SnapshotRef};
use std::collections::HashSet;
use std::fmt;

/// Error ingestion (fail-closed: kondisi tidak terverifikasi = error, bukan default optimis).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestionError {
    /// Tidak ada snapshot fixture untuk chain yang diminta.
    NoSnapshotForChain(String),
    /// Cursor checkpoint mencoba mundur; cursor block/slot wajib monotonik (§6.3.1).
    CheckpointRewind {
        chain: String,
        current: u64,
        attempted: u64,
    },
}

impl fmt::Display for IngestionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IngestionError::NoSnapshotForChain(c) => write!(
                f,
                "no snapshot fixture for chain {c} (offline fixture provider; backend live gated oleh ADR-008)"
            ),
            IngestionError::CheckpointRewind {
                chain,
                current,
                attempted,
            } => write!(
                f,
                "checkpoint rewind on chain {chain}: current={current} attempted={attempted} (cursor wajib monotonik)"
            ),
        }
    }
}

impl std::error::Error for IngestionError {}

/// Snapshot state pasar pada satu block/slot (FR-02, P-07).
///
/// Field `captured_at_ms` (top-level) dan `reference.captured_at_ms` wajib konsisten;
/// [`Snapshot::is_fresh`] menolak snapshot yang tidak konsisten (fail-closed). Angka
/// di dalam snapshot fixture adalah **data uji berlabel**, bukan fakta market (§12.4).
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// Referensi provenance block/slot (FR-02/P-07: setiap keputusan terkait block/slot
    /// harus dapat ditelusuri).
    pub reference: SnapshotRef,
    /// Waktu capture (ms); wajib == `reference.captured_at_ms`.
    pub captured_at_ms: u64,
    /// Batas umur data (ms) sebelum dianggap stale (P-07 freshness rule).
    pub freshness_limit_ms: u64,
    /// Pause/enable state market (FR-02); TIDAK bagian dari `is_fresh` — konsumen wajib
    /// memeriksa sendiri (mis. `flh_strategy::RouteSearch::discover` menolak `paused`).
    pub paused: bool,
    /// Likuiditas per aset yang terbaca pada block/slot ini.
    pub liquidity: Vec<(AssetId, Amount)>,
}

impl Snapshot {
    /// Freshness fail-closed (P-07). Fresh hanya bila SEMUA berlaku:
    /// 1. label `reference.provider` tidak kosong (provenance wajib — FR-02),
    /// 2. `captured_at_ms` top-level == `reference.captured_at_ms` (satu timestamp yang
    ///    dapat divalidasi; ketidakcocokan = data tidak dapat divalidasi → tolak),
    /// 3. `now_ms >= captured_at_ms` (snapshot bertanggal masa depan = anomali → tolak),
    /// 4. umur `now_ms - captured_at_ms <= freshness_limit_ms`.
    pub fn is_fresh(&self, now_ms: u64) -> bool {
        if self.reference.provider.is_empty() {
            return false;
        }
        if self.reference.captured_at_ms != self.captured_at_ms {
            return false;
        }
        if now_ms < self.captured_at_ms {
            return false;
        }
        now_ms - self.captured_at_ms <= self.freshness_limit_ms
    }
}

/// Sumber snapshot pasar (kontrak `flh-ingestion`).
///
/// Fase ini: satu-satunya implementasi adalah [`FixtureProvider`] (OFFLINE). Backend live
/// baru boleh ditambahkan setelah ADR-008 (allowlist endpoint owner) disetujui — lihat
/// doc crate.
pub trait MarketDataProvider {
    /// Snapshot terbaru untuk chain yang diminta, atau error fail-closed.
    fn latest_snapshot(&self, chain: &ChainRef) -> Result<Snapshot, IngestionError>;
}

/// Provider fixture uji (OFFLINE) — satu-satunya implementasi [`MarketDataProvider`] fase ini.
///
/// Snapshot yang disimpan harus berlabel uji (provenance jelas di `SnapshotRef.provider`).
/// Tidak ada I/O, tidak ada jaringan, tidak ada endpoint (ENV-03/§12.4).
#[derive(Debug, Clone)]
pub struct FixtureProvider {
    /// Kumpulan snapshot fixture (semua chain yang difixture-kan).
    pub snapshots: Vec<Snapshot>,
}

impl FixtureProvider {
    /// Bangun provider dari daftar snapshot fixture.
    pub fn new(snapshots: Vec<Snapshot>) -> Self {
        FixtureProvider { snapshots }
    }

    /// Provider kosong (fail-closed: setiap query → `NoSnapshotForChain`).
    pub fn empty() -> Self {
        FixtureProvider {
            snapshots: Vec::new(),
        }
    }
}

impl MarketDataProvider for FixtureProvider {
    /// Deterministik: pilih snapshot dengan `block_or_slot` tertinggi untuk chain diminta;
    /// tie-break dengan `captured_at_ms` tertinggi; tie berikutnya → entri pertama pada vector
    /// (urutan stabil). Chain tidak dikenal → `IngestionError::NoSnapshotForChain`.
    fn latest_snapshot(&self, chain: &ChainRef) -> Result<Snapshot, IngestionError> {
        let mut best: Option<&Snapshot> = None;
        for snap in &self.snapshots {
            if snap.reference.chain != *chain {
                continue;
            }
            best = Some(match best {
                None => snap,
                Some(current) => {
                    let cand = (snap.reference.block_or_slot, snap.captured_at_ms);
                    let cur = (current.reference.block_or_slot, current.captured_at_ms);
                    if cand > cur {
                        snap
                    } else {
                        current
                    }
                }
            });
        }
        match best {
            Some(s) => Ok(s.clone()),
            None => Err(IngestionError::NoSnapshotForChain(chain.encode())),
        }
    }
}

/// Checkpoint cursor block/slot per chain (§6.3.1: state checkpoint; FR-09 pemulihan).
///
/// Cursor monotonik: tidak boleh mundur (rewind = indikasi reorg/anomali yang harus
/// ditangani proses rekonsiliasi, bukan diam-diam oleh cursor).
#[derive(Debug, Clone)]
pub struct Checkpoint {
    /// Chain yang dicheckpoint.
    pub chain: ChainRef,
    /// Block/slot terakhir yang sudah diproses.
    pub last_block_or_slot: u64,
}

impl Checkpoint {
    /// Checkpoint baru pada chain tertentu.
    pub fn new(chain: ChainRef, last_block_or_slot: u64) -> Self {
        Checkpoint {
            chain,
            last_block_or_slot,
        }
    }

    /// Majukan cursor. `block_or_slot` >= nilai sekarang diterima (re-ack block yang sama
    /// bersifat idempoten); mundur → `IngestionError::CheckpointRewind` (fail-closed).
    pub fn advance(&mut self, block_or_slot: u64) -> Result<u64, IngestionError> {
        if block_or_slot < self.last_block_or_slot {
            return Err(IngestionError::CheckpointRewind {
                chain: self.chain.encode(),
                current: self.last_block_or_slot,
                attempted: block_or_slot,
            });
        }
        self.last_block_or_slot = block_or_slot;
        Ok(self.last_block_or_slot)
    }
}

/// Deduplication snapshot-id (§6.3.1) berbasis `HashSet<String>`.
///
/// ID snapshot (kontrak) = `provider|block_or_slot` (lihat [`SnapshotDedup::snapshot_id`]).
/// Catatan: label `provider` sebaiknya memuat konteks chain (mis. `fixture-evm-1`) agar
/// tidak terjadi kolisi lintas-chain dengan block/slot yang kebetulan sama.
#[derive(Debug, Clone)]
pub struct SnapshotDedup {
    seen: HashSet<String>,
}

impl SnapshotDedup {
    /// Dedup kosong.
    pub fn new() -> Self {
        SnapshotDedup {
            seen: HashSet::new(),
        }
    }

    /// ID snapshot sesuai kontrak: `provider|block_or_slot`.
    pub fn snapshot_id(reference: &SnapshotRef) -> String {
        format!("{}|{}", reference.provider, reference.block_or_slot)
    }

    /// Catat snapshot; return `true` bila ini kemunculan PERTAMA (belum pernah diproses),
    /// `false` bila duplikat (sudah pernah diproses — konsumen wajib melewatkannya).
    pub fn record(&mut self, snapshot: &Snapshot) -> bool {
        let id = SnapshotDedup::snapshot_id(&snapshot.reference);
        self.seen.insert(id)
    }

    /// Catat id mentah; semantik sama dengan [`SnapshotDedup::record`].
    pub fn record_id(&mut self, id: &str) -> bool {
        self.seen.insert(id.to_string())
    }

    /// Cek apakah snapshot sudah pernah dicatat (tanpa mencatat).
    pub fn is_seen(&self, reference: &SnapshotRef) -> bool {
        self.seen
            .contains(SnapshotDedup::snapshot_id(reference).as_str())
    }

    /// Jumlah id unik yang sudah dicatat.
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// True bila belum ada id sama sekali.
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

impl Default for SnapshotDedup {
    fn default() -> Self {
        SnapshotDedup::new()
    }
}

// ---------------------------------------------------------------------------
// Tests (kontrak #8: happy path + fail-closed + edge; offline, tanpa jaringan).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::ChainId;

    fn evm(id: u64) -> ChainRef {
        ChainRef::Evm(ChainId(id))
    }

    fn asset(chain: ChainRef, addr: &str, sym: &str, dec: u8) -> AssetId {
        AssetId {
            chain,
            address_or_mint: addr.to_string(),
            symbol: sym.to_string(),
            decimals: dec,
        }
    }

    fn snapshot(block: u64, captured: u64, limit: u64, paused: bool, chain: ChainRef) -> Snapshot {
        Snapshot {
            reference: SnapshotRef {
                chain,
                block_or_slot: block,
                captured_at_ms: captured,
                provider: "fixture-test-evm-1".to_string(),
            },
            captured_at_ms: captured,
            freshness_limit_ms: limit,
            paused,
            liquidity: vec![(asset(evm(1), "0xaaa", "AAA", 6), Amount::new(1_000_000, 6))],
        }
    }

    #[test]
    fn fixture_provider_returns_latest_snapshot_for_chain() {
        let older = snapshot(100, 1_000, 500, false, evm(1));
        let newer = snapshot(200, 2_000, 500, false, evm(1));
        let other_chain = snapshot(300, 3_000, 500, false, evm(99));
        let provider = FixtureProvider::new(vec![older, other_chain, newer]);

        let got = provider
            .latest_snapshot(&evm(1))
            .unwrap_or_else(|e| panic!("expected snapshot, got: {e}"));
        assert_eq!(got.reference.block_or_slot, 200);
        assert_eq!(got.captured_at_ms, 2_000);
        assert_eq!(got.liquidity.len(), 1);
        let (a, amt) = &got.liquidity[0];
        assert_eq!(a.address_or_mint, "0xaaa");
        assert_eq!(a.decimals, 6);
        assert_eq!(amt.raw(), 1_000_000);
        assert_eq!(amt.decimals(), 6);

        // Chain lain terisolasi (tidak tercampur).
        let other = provider
            .latest_snapshot(&evm(99))
            .unwrap_or_else(|e| panic!("expected snapshot, got: {e}"));
        assert_eq!(other.reference.block_or_slot, 300);
    }

    #[test]
    fn fixture_provider_unknown_chain_is_fail_closed() {
        let provider = FixtureProvider::empty();
        match provider.latest_snapshot(&evm(1)) {
            Err(err @ IngestionError::NoSnapshotForChain(_)) => {
                assert!(
                    err.to_string().contains("evm:1"),
                    "label chain tidak sesuai: {err}"
                );
            }
            Err(other) => panic!("unexpected ingestion error: {other}"),
            Ok(_) => panic!("expected NoSnapshotForChain, got snapshot"),
        }
    }

    #[test]
    fn stale_snapshot_is_detected_by_is_fresh() {
        // captured 1_000, limit 500.
        let s = snapshot(100, 1_000, 500, false, evm(1));
        assert!(s.is_fresh(1_400), "umur 400 <= 500 harus fresh");
        assert!(s.is_fresh(1_500), "umur tepat pada limit masih fresh");
        assert!(!s.is_fresh(1_501), "umur 501 > 500 = stale (P-07)");
        assert!(
            !s.is_fresh(999),
            "now < captured (tanggal masa depan) = anomali"
        );
    }

    #[test]
    fn snapshot_with_unverifiable_provenance_is_not_fresh() {
        let mut s = snapshot(100, 1_000, 500, false, evm(1));
        // Timestamp top-level vs reference tidak konsisten → tolak (fail-closed).
        s.captured_at_ms = 999;
        assert!(!s.is_fresh(1_100), "timestamp inkonsisten harus ditolak");

        let mut s2 = snapshot(100, 1_000, 500, false, evm(1));
        s2.reference.provider = String::new();
        assert!(!s2.is_fresh(1_100), "provenance kosong harus ditolak");
    }

    #[test]
    fn paused_flag_is_separate_from_freshness() {
        // paused TIDAK mengubah freshness (dokumen: konsumen memeriksa paused sendiri,
        // flh-strategy menolak snapshot paused per FR-02).
        let s = snapshot(100, 1_000, 500, true, evm(1));
        assert!(s.is_fresh(1_200));
    }

    #[test]
    fn dedup_counts_snapshot_once() {
        let mut dedup = SnapshotDedup::new();
        let s1 = snapshot(100, 1_000, 500, false, evm(1));
        assert!(dedup.record(&s1), "kemunculan pertama harus true");
        assert!(!dedup.record(&s1), "duplikat harus false");
        assert_eq!(dedup.len(), 1, "dedup menghitung snapshot yang sama 1x");

        let s2 = snapshot(101, 1_000, 500, false, evm(1));
        assert!(dedup.record(&s2), "block/slot berbeda = snapshot baru");
        assert_eq!(dedup.len(), 2);

        assert!(dedup.is_seen(&s1.reference));
        assert!(dedup.is_seen(&s2.reference), "s2 sudah dicatat → seen");
        assert_eq!(
            SnapshotDedup::snapshot_id(&s1.reference),
            "fixture-test-evm-1|100",
            "id = provider|block_or_slot sesuai kontrak"
        );
    }

    #[test]
    fn checkpoint_cursor_is_monotonic() {
        let mut cp = Checkpoint::new(evm(1), 0);
        assert_eq!(cp.advance(100).unwrap_or_else(|e| panic!("{e}")), 100);
        // Re-ack block yang sama = idempoten (bukan rewind).
        assert_eq!(cp.advance(100).unwrap_or_else(|e| panic!("{e}")), 100);
        assert_eq!(cp.advance(250).unwrap_or_else(|e| panic!("{e}")), 250);
        match cp.advance(249) {
            Err(err @ IngestionError::CheckpointRewind { .. }) => {
                assert!(
                    err.to_string().contains("current=250"),
                    "pesan rewind tidak informatif: {err}"
                );
            }
            other => panic!("expected CheckpointRewind, got: {other:?}"),
        }
    }
}
