//! flh-scanner — CLI read-only end-to-end pada fixture offline (§6.3.3, §6.4 apps/scanner, FR-10).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.3.3 (Opportunity scanner: hanya menghasilkan kandidat; TIDAK menandatangani atau
//! mengirim), §6.3.4 (simulator), §6.3.5 (risk/policy gate deterministik), FR-10 (audit log:
//! outcome + alasan untuk kandidat diterima MAUPUN ditolak), FR-02/03 (freshness/provenance),
//! §12.4 (fail-closed), §12.13 (blueprint = satu-satunya source of truth).
//!
//! Pipeline: fixture snapshot (embed const) → `RouteSearch::discover` → `simulate_full`
//! (FixedQuoteLegModel) → `RiskGate.evaluate` dengan `PolicyConfig::default()`.
//! `PolicyConfig::default()` = `enabled:false` → fail-closed, menolak SEMUA — hasil wajib
//! `REJECTED` untuk setiap kandidat (FR-06/FR-10). Kill switch fixture tidak engaged;
//! kontrol kill runtime = control plane (FR-13), bukan bagian scanner.
//!
//! Tanpa jaringan, tanpa signing, tanpa submission, tanpa alamat live — semua nilai fixture
//! berlabel uji (kontrak SPEC-CONTRACT #7; angka BUKAN tarif protokol, §12.4).

#![forbid(unsafe_code)]

use flh_domain::{
    Amount, AssetId, ChainId, ChainRef, PolicyDecision, ProtocolKind, SnapshotRef, VenueRef,
};
use flh_ingestion::Snapshot;
use flh_registry::{Registry, RegistryError, VenueEntry, VerificationStatus};
use flh_risk_policy::{KillSwitch, PolicyConfig, RiskGate};
use flh_simulator::{simulate_full, FixedQuoteLegModel};
use flh_strategy::{RouteSearch, SearchLimits};

/// Banner wajib (§6.4: apps/scanner "mode read-only") — dicetak `main` sebelum laporan.
pub const REPORT_BANNER: &str = "READ-ONLY scanner — no signing, no submission (blueprint §6.4)";

// ===== Fixture embed (const) =====
// Semua nilai adalah LABEL FIXTURE UJI (kontrak SPEC-CONTRACT #7: angka hanya di fixture
// berlabel; BUKAN tarif protokol, BUKAN chain/venue target keputusan owner, BUKAN alamat live).

pub const FIXTURE_CHAIN_ID: u64 = 31_337; // id chain local-dev, bukan chain live
pub const FIXTURE_BLOCK: u64 = 4_200_000;
pub const FIXTURE_CAPTURED_AT_MS: u64 = 1_700_000_000_000;
pub const FIXTURE_FRESHNESS_MS: u64 = 2_000;
pub const FIXTURE_VENUE_ADDRESS: &str = "fixture-aave-v3-pool";
pub const FIXTURE_PROVIDER: &str = "fixture-offline";
/// Rasio fee model kutipan FIXTURE (3/1000) — diberi label uji, BUKAN tarif protokol apa pun
/// (§12.4; konsisten fixture uji flh-simulator, bukan klaim fee 0,3% universal §5).
pub const FIXTURE_MODEL_FEE_NUM: u128 = 3;
pub const FIXTURE_MODEL_FEE_DEN: u128 = 1_000;
/// (address_or_mint, symbol, decimals, raw_liquidity) — diberi label fixture, bukan pasar nyata.
pub const FIXTURE_LIQUIDITY: [(&str, &str, u8, u128); 2] = [
    ("fixture-token-a", "FTA", 6, 1_000_000_000),
    ("fixture-token-b", "FTB", 6, 2_000_000_000),
];

fn fixture_asset(address_or_mint: &str, symbol: &str, decimals: u8) -> AssetId {
    AssetId {
        chain: ChainRef::Evm(ChainId(FIXTURE_CHAIN_ID)),
        address_or_mint: address_or_mint.to_string(),
        symbol: symbol.to_string(),
        decimals,
    }
}

fn fixture_assets() -> Vec<AssetId> {
    FIXTURE_LIQUIDITY
        .iter()
        .map(|(addr, sym, dec, _raw)| fixture_asset(addr, sym, *dec))
        .collect()
}

/// Snapshot fixture embed (dibangun dari konstanta di atas; String wajib runtime karena
/// `String::from` tidak konst — angka/identitas fixture tetap embed const).
fn fixture_snapshot() -> Snapshot {
    let liquidity = FIXTURE_LIQUIDITY
        .iter()
        .map(|(addr, sym, dec, raw)| (fixture_asset(addr, sym, *dec), Amount::new(*raw, *dec)))
        .collect();
    Snapshot {
        reference: SnapshotRef {
            chain: ChainRef::Evm(ChainId(FIXTURE_CHAIN_ID)),
            block_or_slot: FIXTURE_BLOCK,
            captured_at_ms: FIXTURE_CAPTURED_AT_MS,
            provider: FIXTURE_PROVIDER.to_string(),
        },
        captured_at_ms: FIXTURE_CAPTURED_AT_MS,
        freshness_limit_ms: FIXTURE_FRESHNESS_MS,
        paused: false,
        liquidity,
    }
}

/// Registry fixture dengan SATU venue berlabel fixture berstatus VerifiedOnchain
/// (minimum agar `is_venue_allowed` = true per kontrak). Entry ini BUKAN deployment live dan
/// BUKAN keputusan owner — hanya untuk jalur report offline.
fn fixture_registry() -> Result<Registry, RegistryError> {
    let entry = VenueEntry {
        venue: VenueRef {
            protocol: ProtocolKind::AaveV3,
            address: FIXTURE_VENUE_ADDRESS.to_string(),
        },
        market: "fixture-market".to_string(),
        token_allowlist: fixture_assets(),
        status: VerificationStatus::VerifiedOnchain,
        evidence_url: "fixture://scanner-selftest".to_string(),
        verified_at_ms: FIXTURE_CAPTURED_AT_MS,
        abi_or_idl_hash: "fixture-hash-not-real".to_string(),
        notes: "FIXTURE UJI OFFLINE — bukan deployment live; bukan keputusan owner (ADR-002/003)"
            .to_string(),
    };
    Registry::new(vec![entry])
}

/// Susun laporan akhir: baris FR-10 + ringkasan.
fn render(rows: Vec<String>, candidates: usize, approved: usize, rejected: usize) -> String {
    let mut out = String::new();
    for r in rows {
        out.push_str(&r);
        out.push('\n');
    }
    out.push_str(&format!(
        "SUMMARY | candidates={} approved={} rejected={} | policy=disabled_by_default_fail_closed (blueprint §6.4, FR-06/FR-10)",
        candidates, approved, rejected
    ));
    out
}

/// Jalankan pipeline read-only penuh pada fixture dan kembalikan laporan (FR-10).
/// Format baris: `APPROVED | <id> | <reasons>` atau `REJECTED | <id> | <reasons>`
/// diikuti baris `SUMMARY | ...`. Tanpa jaringan; tanpa signing; tanpa submission.
pub fn run_report() -> String {
    let mut rows: Vec<String> = Vec::new();
    let mut approved_count = 0usize;
    let mut rejected_count = 0usize;
    let now_ms = FIXTURE_CAPTURED_AT_MS.saturating_add(1_000);

    // Registry fixture — gagal konstruksi = fail-closed (tidak ada fallback optimistis).
    let registry = match fixture_registry() {
        Ok(r) => r,
        Err(e) => {
            rows.push(format!(
                "REJECTED | none | registry_fixture_invalid_fail_closed: {e}"
            ));
            rejected_count += 1;
            return render(rows, 0, approved_count, rejected_count);
        }
    };

    let snapshot = fixture_snapshot();
    let limits = SearchLimits {
        max_legs: 2,
        max_candidates: 8,
        expiry_ms: 60_000,
        now_ms,
    };
    let search = RouteSearch::new(registry);
    let candidates = search.discover(&snapshot, &limits);

    // Fail-closed: bila discovery tidak menghasilkan kandidat, rekam baris REJECTED eksplisit
    // (FR-10: outcome + alasan tetap tercatat) — tidak ada APPROVED yang diarikan.
    if candidates.is_empty() {
        rows.push("REJECTED | none | discovery_empty_fail_closed".to_string());
        rejected_count += 1;
    }

    // Model kutipan FIXTURE (3/1000, diberi label) — BUKAN tarif protokol (§12.4).
    let model = FixedQuoteLegModel::new(FIXTURE_MODEL_FEE_NUM, FIXTURE_MODEL_FEE_DEN);
    let gate = RiskGate;
    // Kill switch fixture: tidak engaged. Kontrol kill runtime berada di control plane (FR-13).
    let kill = KillSwitch::new();
    // PolicyConfig::default() = enabled:false → fail-closed menolak SEMUA (kontrak FLH-10).
    // Tidak ada angka ambang diarikan di sini — angka ambang adalah keputusan owner (ADR-007).
    let cfg = PolicyConfig::default();

    for candidate in &candidates {
        // Biaya gas/compute/inclusion TIDAK diketahui pada fixture → None (fail-closed §12.4;
        // tidak ada fee hard-coded). Simulator boleh Err/revert → tetap direkam sebagai REJECTED.
        let row = match simulate_full(candidate, &model, None, None) {
            Ok(sim) => match gate.evaluate(candidate, &sim, &cfg, &kill, now_ms) {
                PolicyDecision::Approved {
                    net_profit,
                    reasons,
                } => {
                    approved_count += 1;
                    let reason_text = if reasons.is_empty() {
                        format!("approved_net_profit_raw={}", net_profit.raw())
                    } else {
                        reasons.join("; ")
                    };
                    format!("APPROVED | {} | {}", candidate.id, reason_text)
                }
                PolicyDecision::Rejected { reasons } => {
                    rejected_count += 1;
                    format!("REJECTED | {} | {}", candidate.id, reasons.join("; "))
                }
            },
            Err(sim_error) => {
                rejected_count += 1;
                format!(
                    "REJECTED | {} | simulation_error_fail_closed: {sim_error}",
                    candidate.id
                )
            }
        };
        rows.push(row);
    }

    render(rows, candidates.len(), approved_count, rejected_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_contains_rejected_and_never_approved_under_default_policy() {
        let report = run_report();
        assert!(
            report.contains("REJECTED"),
            "default policy fail-closed wajib menghasilkan REJECTED:\n{report}"
        );
        assert!(
            !report.contains("APPROVED"),
            "PolicyConfig::default() enabled:false → tidak boleh ada APPROVED:\n{report}"
        );
    }

    #[test]
    fn report_rows_follow_fr10_line_format() {
        let report = run_report();
        for line in report.lines() {
            if line.starts_with("REJECTED") || line.starts_with("APPROVED") {
                let parts: Vec<&str> = line.split(" | ").collect();
                assert!(
                    parts.len() >= 3,
                    "baris FR-10 wajib 'STATUS | id | reasons': {line}"
                );
                assert!(!parts[1].is_empty(), "id tidak boleh kosong: {line}");
            }
        }
    }

    #[test]
    fn summary_line_present_and_counts_consistent() {
        let report = run_report();
        assert!(
            report.contains("SUMMARY | candidates="),
            "ringkasan wajib ada:\n{report}"
        );
        assert!(
            report.contains("rejected="),
            "jumlah reject wajib direkam (FR-10)"
        );
        assert!(
            report.contains("approved=0"),
            "default policy → approved harus 0:\n{report}"
        );
    }

    #[test]
    fn banner_constant_matches_blueprint_6_4() {
        assert!(REPORT_BANNER.contains("READ-ONLY"));
        assert!(REPORT_BANNER.contains("blueprint §6.4"));
    }
}
