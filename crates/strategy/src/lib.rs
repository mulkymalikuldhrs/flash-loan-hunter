//! `flh-strategy` — discovery kandidat deterministik (read-only, allowlist-gated).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.1 (candidate discovery deterministik), §6.3.3 (opportunity scanner: HANYA menghasilkan
//! kandidat; tidak menandatangani atau mengirim transaksi), FR-02 (market state; data yang tidak
//! dapat divalidasi → penolakan kandidat), FR-03 (candidate discovery: kandidat menyimpan sumber
//! data, block/slot, token, venue, jumlah, perkiraan repayment, batas slippage, expiry),
//! §16.2.5 (venue/token hanya dari registry allowlist terversi; tidak ada auto-discovery §6.3.2),
//! P-07 (freshness rule), §12.4. Kontrak API: `docs/evidence/SPEC-CONTRACT.md` (bagian
//! `flh-strategy`).
//!
//! Fail-closed: snapshot stale (`!is_fresh`) atau paused → `vec![]`; venue dengan status
//! registry < VerifiedOnchain → dilewati; token di luar allowlist registry/venue → tidak
//! dihasilkan; aset lintas chain pada satu snapshot → data inkonsisten → dilewati.
//!
//! Catatan kejujuran angka (§12.4): pada tahap discovery TIDAK ADA harga/premium yang dapat
//! divalidasi (snapshot hanya berisi likuiditas, bukan harga; premium flash loan per protokol
//! harus diverifikasi per deployment §5). Maka `est_repayment` diisi floor kontraktual
//! (== `principal_amount`, premium ≥ 0) dan `est_net_profit` diisi 0 — angka floor konservatif,
//! BUKAN estimasi profit. Keputusan profitabilitas hanya boleh diambil oleh simulator + risk
//! gate dengan fee aktual dari fixture berlabel (FR-06); `flash_premium` hasil floor ini tidak
//! boleh dipakai sebagai dasar profit tanpa premium aktual.

#![forbid(unsafe_code)]

use flh_domain::{Amount, AssetId, Candidate, RouteLeg};
use flh_ingestion::Snapshot;
use flh_registry::Registry;

/// Batas pencarian (kontrak) + `now_ms`.
///
/// `now_ms` dimasukkan ke `SearchLimits` (BUKAN sebagai parameter `discover`) karena kontrak
/// mensyaratkan signature `discover(&self, &Snapshot, &SearchLimits) -> Vec<Candidate>` tetap
/// sama (SPEC-CONTRACT: "signature wajib sama").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchLimits {
    /// Panjang route maksimum yang boleh dihasilkan (route siklus 2-leg butuh ≥ 2).
    pub max_legs: usize,
    /// Jumlah kandidat maksimum (truncation SETELAH sort deterministik).
    pub max_candidates: usize,
    /// Umur kandidat (ms) sebelum dianggap kedaluwarsa; deadline efektif = `created_at_ms +
    /// expiry_ms` (FR-03).
    pub expiry_ms: u64,
    /// "Sekarang" (ms) untuk uji freshness snapshot (P-07) dan `created_at_ms` kandidat.
    pub now_ms: u64,
}

/// Pencarian route deterministik di atas venue/token yang diizinkan registry (FR-03).
#[derive(Debug, Clone)]
pub struct RouteSearch {
    /// Registry deployment/token allowlist (§16.2.5; tidak ada discovery otomatis §6.3.2).
    pub registry: Registry,
}

impl RouteSearch {
    /// RouteSearch dengan registry tertentu.
    pub fn new(registry: Registry) -> Self {
        RouteSearch { registry }
    }

    /// Discovery kandidat dari snapshot (deterministik):
    ///
    /// 1. Snapshot wajib fresh (`is_fresh(limits.now_ms)`, P-07) dan tidak paused (FR-02);
    ///    selain itu `vec![]`.
    /// 2. Hanya venue dengan `registry.is_venue_allowed` (status ≥ VerifiedOnchain, §16.2.5).
    /// 3. Hanya token dengan `registry.is_token_allowed` DAN tercantum pada
    ///    `token_allowlist` venue tersebut (venue harus benar-benar mendukung pasangan itu)
    ///    DAN tersedia likuiditasnya pada snapshot (FR-02) DAN chain-nya cocok dengan
    ///    snapshot (konsistensi data §3.5). Kesetaraan token strict (chain + mint + symbol +
    ///    decimals) — konsisten dengan `Registry::is_token_allowed`.
    /// 4. Route yang dihasilkan: siklus 2-leg pada venue yang sama maupun
    ///    lintas-venue arbitrase (leg1 venue A, leg balik venue B allowed lain)
    ///    `principal → partner → principal` (max_legs < 2 → `vec![]`).
    /// 5. Output diurutkan deterministik by `candidate.id`, LALU dipotong ke
    ///    `max_candidates` (subset deterministik).
    ///
    /// Scanner hanya menghasilkan kandidat — tidak signing, tidak submit (§6.3.3).
    pub fn discover(&self, snap: &Snapshot, limits: &SearchLimits) -> Vec<Candidate> {
        let mut out: Vec<Candidate> = Vec::new();
        // P-07: snapshot stale/tidak dapat divalidasi → tidak ada kandidat.
        if !snap.is_fresh(limits.now_ms) {
            return out;
        }
        // FR-02: market paused → tidak ada kandidat.
        if snap.paused {
            return out;
        }
        // Siklus 2-leg butuh max_legs >= 2; max_candidates = 0 → tidak ada output.
        if limits.max_legs < 2 || limits.max_candidates == 0 {
            return out;
        }
        for entry in self.registry.entries() {
            // §16.2.5: hanya venue berstatus >= VerifiedOnchain menurut registry.
            if !self.registry.is_venue_allowed(&entry.venue) {
                continue;
            }
            for (a, amt_a) in snap.liquidity.iter() {
                if !self.pair_eligible(a, entry, snap) {
                    continue;
                }
                for (b, _) in snap.liquidity.iter() {
                    if a == b {
                        continue;
                    }
                    if self.pair_eligible(b, entry, snap) {
                        out.push(build_candidate(entry, entry, a, amt_a, b, snap, limits));
                    }
                    // Arbitrase lintas-venue: leg balik di venue allowed lain.
                    for entry2 in self.registry.entries() {
                        if entry2.venue == entry.venue
                            || !self.registry.is_venue_allowed(&entry2.venue)
                        {
                            continue;
                        }
                        if self.pair_eligible(b, entry2, snap) {
                            out.push(build_candidate(entry, entry2, a, amt_a, b, snap, limits));
                        }
                    }
                }
            }
        }
        // Deterministik: id unik per (venue, pasangan token leg pertama) → urutan total.
        out.sort_by(|x, y| x.id.cmp(&y.id));
        out.truncate(limits.max_candidates);
        out
    }

    /// Eligibility pasangan token pada satu venue (fail-closed, lihat doc `discover` poin 2–3).
    fn pair_eligible(
        &self,
        token: &AssetId,
        entry: &flh_registry::VenueEntry,
        snap: &Snapshot,
    ) -> bool {
        // Konsistensi chain: aset harus berada pada chain snapshot (§3.5; data lintas chain
        // dalam satu snapshot = tidak dapat divalidasi → tolak).
        if token.chain != snap.reference.chain {
            return false;
        }
        // §16.2.5: token harus diizinkan registry.
        if !self.registry.is_token_allowed(token) {
            return false;
        }
        // Venue ini harus mendukung token (field §18.1 `token_allowlist`, equality strict).
        entry.token_allowlist.iter().any(|t| t == token)
    }
}

/// Bangun kandidat ber-provenance (FR-03): menyimpan snapshot ref, block/slot, token, venue,
/// jumlah, perkiraan repayment (floor — lihat doc crate), batas slippage (`min_out` per leg),
/// expiry, dan source.
fn build_candidate(
    entry: &flh_registry::VenueEntry,
    entry_ba: &flh_registry::VenueEntry,
    a: &AssetId,
    amt_a: &Amount,
    b: &AssetId,
    snap: &Snapshot,
    limits: &SearchLimits,
) -> Candidate {
    let leg_ab = RouteLeg {
        venue: entry.venue.clone(),
        from: a.clone(),
        to: b.clone(),
        // Batas slippage discovery = 0: discovery tidak memiliki harga yang dapat divalidasi
        // (§12.4 — mengarang batas harga = fakta palsu). Simulator menghitung margin aktual
        // dan risk gate menegakkan `max_slippage_bps` operator (FR-06/07).
        min_out: Amount::new(0, a.decimals),
    };
    let leg_ba = RouteLeg {
        venue: entry_ba.venue.clone(),
        from: b.clone(),
        to: a.clone(),
        min_out: Amount::new(0, b.decimals),
    };
    Candidate {
        // ID deterministik & unik per (provider, block/slot, protokol, venue, pasangan token).
        // Label protokol = encode kanonik KV `ProtocolKind` (reuse API flh-domain).
        // Lintas-venue: suffiks venue leg balik agar unik vs same-venue.
        id: if entry_ba.venue == entry.venue {
            format!(
                "disc|{}|{}|{}|{}|{}|{}",
                snap.reference.provider,
                snap.reference.block_or_slot,
                entry.venue.protocol.encode(),
                entry.venue.address,
                a.address_or_mint,
                b.address_or_mint
            )
        } else {
            format!(
                "disc|{}|{}|{}|{}|{}|{}|{}|{}",
                snap.reference.provider,
                snap.reference.block_or_slot,
                entry.venue.protocol.encode(),
                entry.venue.address,
                a.address_or_mint,
                b.address_or_mint,
                entry_ba.venue.protocol.encode(),
                entry_ba.venue.address
            )
        },
        chain: snap.reference.chain,
        route: vec![leg_ab, leg_ba],
        principal: a.clone(),
        // Floor konservatif (lihat doc crate): premium flash tidak diketahui saat discovery;
        // floor repayment kontraktual = principal (premium ≥ 0). BUKAN estimasi profit.
        principal_amount: *amt_a,
        est_repayment: *amt_a,
        // Floor profit = 0: simulator + gate yang menentukan profitabilitas (FR-06).
        est_net_profit: Amount::new(0, amt_a.decimals()),
        numeraire: a.clone(),
        // Provenance data (FR-02/P-07): block/slot, waktu capture, provider.
        snapshot: snap.reference.clone(),
        created_at_ms: limits.now_ms,
        // Deadline efektif = created_at_ms + expiry_ms (FR-03).
        expiry_ms: limits.expiry_ms,
        source: "strategy::discover".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Tests (kontrak #8: happy path + fail-closed + edge; offline, fixture berlabel).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::{ChainId, ChainRef, Cluster, ProtocolKind, VenueRef};
    use flh_registry::{VenueEntry, VerificationStatus};

    const A: &str = "0xaaa";
    const B: &str = "0xbbb";
    const C: &str = "0xccc";

    fn evm() -> ChainRef {
        ChainRef::Evm(ChainId(1))
    }

    fn asset(addr: &str, sym: &str) -> AssetId {
        AssetId {
            chain: evm(),
            address_or_mint: addr.to_string(),
            symbol: sym.to_string(),
            decimals: 6,
        }
    }

    fn amt(raw: u128) -> Amount {
        Amount::new(raw, 6)
    }

    fn entry(status: VerificationStatus, allow: Vec<AssetId>) -> VenueEntry {
        VenueEntry {
            venue: VenueRef {
                protocol: ProtocolKind::UniswapV2,
                address: "0xfixture-venue".to_string(),
            },
            market: "fixture-market".to_string(),
            token_allowlist: allow,
            status,
            evidence_url: "fixture://labeled-test-evidence".to_string(),
            verified_at_ms: 1,
            abi_or_idl_hash: "fixture-hash".to_string(),
            notes: "fixture uji berlabel; bukan deployment nyata".to_string(),
        }
    }

    fn make_registry(entries: Vec<VenueEntry>) -> Registry {
        Registry::new(entries).unwrap_or_else(|e| panic!("fixture registry valid: {e}"))
    }

    fn snapshot(liquidity: Vec<(AssetId, Amount)>, paused: bool) -> Snapshot {
        Snapshot {
            reference: flh_domain::SnapshotRef {
                chain: evm(),
                block_or_slot: 100,
                captured_at_ms: 1_000,
                provider: "fixture-test-evm-1".to_string(),
            },
            captured_at_ms: 1_000,
            freshness_limit_ms: 1_000,
            paused,
            liquidity,
        }
    }

    fn liq_snapshot() -> Snapshot {
        snapshot(
            vec![
                (asset(A, "AAA"), amt(1_000_000)),
                (asset(B, "BBB"), amt(2_000_000)),
                (asset(C, "CCC"), amt(500_000)),
            ],
            false,
        )
    }

    fn limits(now: u64, max_candidates: usize) -> SearchLimits {
        SearchLimits {
            max_legs: 2,
            max_candidates,
            expiry_ms: 5_000,
            now_ms: now,
        }
    }

    #[test]
    fn cross_venue_arbitrage_candidates_generated_and_gated() {
        let mut e1 = entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        );
        e1.venue.address = "0xvenue-a".to_string();
        let mut e2 = entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        );
        e2.venue.address = "0xvenue-b".to_string();
        let reg = make_registry(vec![e1.clone(), e2]);
        let out = RouteSearch::new(reg).discover(&liq_snapshot(), &limits(1_500, 50));
        // same-venue: 2 per venue x2 = 4; lintas-venue dua arah x2 pasangan luar = 4. Total 8.
        assert_eq!(out.len(), 8, "4 same-venue + 4 cross-venue");
        assert!(
            out.iter().any(|c| c.route[0].venue.address == "0xvenue-a"
                && c.route[1].venue.address == "0xvenue-b"
                && c.principal.address_or_mint == A),
            "kandidat arbitrase A->B lintas venue harus ada"
        );
        // Venue kedua hanya Documented: tanpa kandidat menyentuh venue-b.
        let mut e2b = e1.clone();
        e2b.venue.address = "0xvenue-b".to_string();
        e2b.status = VerificationStatus::Documented;
        let reg2 = make_registry(vec![e1, e2b]);
        let out2 = RouteSearch::new(reg2).discover(&liq_snapshot(), &limits(1_500, 50));
        assert!(
            out2.iter()
                .all(|c| c.route.iter().all(|l| l.venue.address != "0xvenue-b")),
            "venue belum VerifiedOnchain tidak boleh muncul di route mana pun"
        );
    }

    #[test]
    fn venue_not_allowed_yields_no_candidates() {
        // Status Documented < VerifiedOnchain → is_venue_allowed false → tidak ada kandidat
        // (§16.2.5, §17.1-I1).
        let reg = make_registry(vec![entry(
            VerificationStatus::Documented,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let out = search.discover(&liq_snapshot(), &limits(1_500, 10));
        assert!(
            out.is_empty(),
            "venue tidak allowed tidak boleh menghasilkan kandidat"
        );
    }

    #[test]
    fn token_not_allowed_yields_no_candidates_for_that_token() {
        // Registry/venue hanya mengizinkan A dan C; B (dalam likuiditas) tidak allowed →
        // tidak ada kandidat yang menyentuh B (§16.2.5).
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(C, "CCC")],
        )]);
        let search = RouteSearch::new(reg);
        let out = search.discover(&liq_snapshot(), &limits(1_500, 10));
        assert_eq!(out.len(), 2, "hanya siklus A↔C yang sah");
        for cand in &out {
            for leg in &cand.route {
                assert_ne!(
                    leg.from.address_or_mint, B,
                    "token tidak allowed bocor di from"
                );
                assert_ne!(leg.to.address_or_mint, B, "token tidak allowed bocor di to");
            }
        }
    }

    #[test]
    fn stale_snapshot_yields_empty_vec() {
        // captured 1_000, limit 1_000 → now 2_000 masih fresh (tepat batas); now 2_001 stale.
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);

        let boundary = search.discover(&liq_snapshot(), &limits(2_000, 10));
        assert_eq!(
            boundary.len(),
            2,
            "umur tepat pada limit masih fresh (P-07)"
        );

        let stale = search.discover(&liq_snapshot(), &limits(2_001, 10));
        assert!(stale.is_empty(), "snapshot stale → vec kosong (P-07)");
    }

    #[test]
    fn paused_snapshot_yields_empty_vec() {
        // FR-02: market paused → tidak ada kandidat.
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let snap = snapshot(
            vec![
                (asset(A, "AAA"), amt(1_000_000)),
                (asset(B, "BBB"), amt(2_000_000)),
            ],
            true,
        );
        let out = search.discover(&snap, &limits(1_500, 10));
        assert!(out.is_empty(), "snapshot paused → vec kosong");
    }

    #[test]
    fn discover_is_deterministic_across_calls() {
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let snap = liq_snapshot();
        let lim = limits(1_500, 10);

        let first = search.discover(&snap, &lim);
        let second = search.discover(&snap, &lim);
        assert_eq!(first, second, "dua panggilan harus identik (deterministik)");

        // Terurut by id.
        for w in first.windows(2) {
            assert!(w[0].id <= w[1].id, "output wajib terurut by candidate.id");
        }
        // ID deterministik & informatif (label protokol = encode kanonik).
        assert_eq!(
            first[0].id,
            "disc|fixture-test-evm-1|100|uniswap-v2|0xfixture-venue|0xaaa|0xbbb"
        );
        assert_eq!(
            first[1].id,
            "disc|fixture-test-evm-1|100|uniswap-v2|0xfixture-venue|0xbbb|0xaaa"
        );
    }

    #[test]
    fn candidates_respect_max_candidates() {
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let snap = liq_snapshot();

        assert_eq!(search.discover(&snap, &limits(1_500, 10)).len(), 2);
        let capped = search.discover(&snap, &limits(1_500, 1));
        assert_eq!(capped.len(), 1, "jumlah kandidat <= max_candidates");
        assert_eq!(
            capped[0].id, "disc|fixture-test-evm-1|100|uniswap-v2|0xfixture-venue|0xaaa|0xbbb",
            "truncation setelah sort → subset deterministik"
        );
        assert!(search.discover(&snap, &limits(1_500, 0)).is_empty());
    }

    #[test]
    fn max_legs_below_two_yields_empty() {
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let mut lim = limits(1_500, 10);
        lim.max_legs = 1;
        assert!(search.discover(&liq_snapshot(), &lim).is_empty());
    }

    #[test]
    fn candidate_carries_provenance_and_expiry() {
        // FR-03: sumber data, block/slot, token, venue, jumlah, perkiraan repayment, batas
        // slippage, expiry.
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let out = search.discover(&liq_snapshot(), &limits(1_500, 10));
        assert_eq!(out.len(), 2);
        let cand = &out[0];

        assert_eq!(
            cand.snapshot.block_or_slot, 100,
            "provenance block/slot (P-07)"
        );
        assert_eq!(cand.snapshot.provider, "fixture-test-evm-1");
        assert_eq!(cand.snapshot.captured_at_ms, 1_000);
        assert_eq!(cand.created_at_ms, 1_500);
        assert_eq!(
            cand.expiry_ms, 5_000,
            "deadline efektif = created_at_ms + expiry_ms"
        );
        assert_eq!(cand.source, "strategy::discover");
        assert_eq!(cand.route.len(), 2, "siklus 2-leg");
        assert_eq!(cand.principal_amount.raw(), 1_000_000);
        assert_eq!(
            cand.est_repayment.raw(),
            1_000_000,
            "floor repayment = principal (doc crate)"
        );
        assert_eq!(cand.est_net_profit.raw(), 0, "floor profit = 0 (doc crate)");
        assert_eq!(cand.principal.address_or_mint, A);
        assert_eq!(cand.numeraire.address_or_mint, A);
        // Venue hanya dari registry.
        for leg in &cand.route {
            assert_eq!(leg.venue.address, "0xfixture-venue");
            assert_eq!(
                leg.min_out.raw(),
                0,
                "batas slippage discovery = 0 (doc build_candidate)"
            );
        }
    }

    #[test]
    fn cross_chain_asset_in_snapshot_is_rejected() {
        // Data inkonsisten: aset chain lain pada snapshot EVM → dilewati (fail-closed).
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let mut snap = liq_snapshot();
        snap.liquidity[2].0.chain = ChainRef::Solana(Cluster::Devnet);
        let out = search.discover(&snap, &limits(1_500, 10));
        assert_eq!(
            out.len(),
            2,
            "hanya pasangan A↔B; aset lintas chain ditolak"
        );
        for cand in &out {
            for leg in &cand.route {
                assert_ne!(leg.from.address_or_mint, C);
                assert_ne!(leg.to.address_or_mint, C);
            }
        }
    }

    #[test]
    fn empty_liquidity_yields_empty_vec() {
        let reg = make_registry(vec![entry(
            VerificationStatus::VerifiedOnchain,
            vec![asset(A, "AAA"), asset(B, "BBB")],
        )]);
        let search = RouteSearch::new(reg);
        let out = search.discover(&snapshot(vec![], false), &limits(1_500, 10));
        assert!(out.is_empty());
    }
}
