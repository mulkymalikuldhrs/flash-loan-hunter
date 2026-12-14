//! # flh-risk-policy — fail-closed risk gate + kill switch
//!
//! **Provenance:** turunan `FLASH-LOAN-HUNTER-BLUEPRINT.md` **v0.4 (2026-11-22)**,
//! sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`.
//! Seksi rujukan:
//! - §4.1 — rumus kelayakan kandidat (`NetProfitConservative` dihitung via
//!   [`flh_domain::conservative_net_profit`] pada `sim.costs`; gate hanya membandingkan
//!   hasilnya dengan `min_net_profit` operator).
//! - §7.1 — tingkat otonomi L0–L4; gate adalah salah satu hard-limit yang wajib lulus
//!   sebelum L3 (policy-bounded execution). L4 dilarang.
//! - §8 — threat model: data RPC stale (freshness), biaya gagal, kill switch.
//! - §12 rule 4/6 — fee tidak hard-coded (limit datang dari operator, bukan kode),
//!   tidak ada transaksi live sebelum release gates.
//! - FR-06 (unknown → reject), FR-07 (limit operator), FR-10 (alasan keputusan wajib),
//!   FR-13 (kill switch).
//! - Kontrak API: `docs/evidence/SPEC-CONTRACT.md` (I-1) — signature wajib sama.
//!
//! ## Semantik fail-closed (WAJIB)
//! Semua keputusan adalah **REJECT** kecuali terbukti sebaliknya:
//! 1. kill switch engaged → REJECT (FR-13);
//! 2. `PolicyConfig::default()` = `enabled:false` + semua limit `None` → menolak SEMUA
//!    (kontrak SPEC-CONTRACT);
//! 3. limit wajib (`min_net_profit`, `max_gas_or_compute`, `freshness_limit_ms`) `None`
//!    → REJECT (§12.4: tidak ada default optimistis);
//! 4. snapshot stale (umur > limit) atau jam mundur (clock skew) → REJECT;
//! 5. kandidat kedaluwarsa (`now_ms >= expiry_ms`, batas fail-closed) → REJECT;
//! 6. simulasi tidak konsisten (`repayment_ok=false`, `legs_ok=false`, `revert_reason`)
//!    → REJECT;
//! 7. gas/compute aktual melebihi limit atau decimals tidak cocok → REJECT;
//! 8. net profit konservatif tidak terhitung (cost unknown/negative-underflow) atau
//!    `net < min_net_profit` → REJECT.
//!
//! Setiap penolakan mengembalikan `reasons: Vec<String>` deskriptif (FR-10) berisi
//! SELURUH pelanggaran yang ditemukan (bukan hanya pelanggaran pertama).
//!
//! ## Catatan integrasi (deviasi/klarifikasi kontrak — perlu change note integrator)
//! 1. `RiskGate::evaluate` menerima parameter tambahan `kill: &KillSwitch`. Prosa
//!    SPEC-CONTRACT ("gate WAJIB menolak bila kill switch engaged") dan FR-13
//!    menuntut pengecekan kill switch DI DALAM gate, sementara ringkasan signature
//!    tidak mencantumkan parameternya; parameter eksplisit dipilih agar tidak ada
//!    jalur evaluasi yang lolos tanpa pemeriksaan kill switch (fail-closed).
//! 2. `Cargo.toml` memuat `flh-simulator = { workspace = true }` (workspace path dep,
//!    bukan dependency eksternal): tipe `SimulationResult` dimiliki `flh-simulator`
//!    menurut kontrak I-1.
//! 3. Profit negatif tidak dapat direpresentasikan `Amount` (unsigned) — dalam kasus
//!    tersebut `conservative_net_profit` mengembalikan `Err` dan kandidat REJECT.
//! 4. `PolicyConfig.daily_loss_limit`, `max_slippage_bps`, dan `max_drawdown_bps`
//!    dipertahankan sesuai schema kontrak, tetapi tidak dievaluasi di `evaluate`
//!    (input riwayat loss, slippage aktual, dan equity tidak tersedia pada
//!    signature kontrak); penegakannya milik executor/telemetry. `None` pada
//!    field-field tersebut TIDAK menolak di gate ini (preflight executor yang menolak).
//! 5. `Amount` dibandingkan hanya bila `decimals` sama; perbedaan decimals → REJECT
//!    (fail-closed; konversi numeraire adalah tanggung jawab simulator/domain).
//!
//! Port dari QNA (MIT): modul [`drawdown`] adalah adaptasi fixed-point dari
//! `DrawdownMonitor` QNA (`C:\qna_main\quant_nanggroe\engine\risk\drawdown.py`);
//! provenance lengkap di header modul tersebut. Komponen itu mandiri dan belum
//! mengubah semantik [`RiskGate::evaluate`] — wiring membutuhkan keputusan
//! owner atas limit dan sumber equity.
//!
//! Crate ini std-only, tanpa `unsafe`, tanpa panic di library path, tanpa I/O jaringan,
//! tanpa key/secret, dan tanpa dependency eksternal (ENV-04, offline-buildable).

#![forbid(unsafe_code)]

use flh_domain::{conservative_net_profit, Amount, Candidate, PolicyDecision};
use flh_simulator::SimulationResult;

pub mod drawdown;

pub use drawdown::{DrawdownInfo, DrawdownMonitor, DrawdownSnapshot};

/// Konfigurasi kebijakan risiko operator (kontrak SPEC-CONTRACT I-1; FR-07).
///
/// Semua limit adalah `Option<T>`: `None` berarti "belum ditetapkan operator" dan
/// WAJIB menyebabkan penolakan (fail-closed, §12.4, FR-06). Angka ambang hanya boleh
/// diisi dari keputusan owner/ADR — bukan dari kode maupun fixture uji.
#[derive(Clone, Debug)]
pub struct PolicyConfig {
    /// Gerbang utama: `false` (default) menolak semua kandidat.
    pub enabled: bool,
    /// Minimum `NetProfitConservative` (§4.1). `None` → REJECT.
    pub min_net_profit: Option<Amount>,
    /// Batas slippage (bps) — dipertahankan untuk schema kontrak; penegakan di luar gate ini.
    pub max_slippage_bps: Option<u32>,
    /// Batas gas EVM / fee komputasi Solana. `None` → REJECT.
    pub max_gas_or_compute: Option<Amount>,
    /// Batas kerugian harian — dipertahankan untuk schema kontrak; penegakan di executor.
    pub daily_loss_limit: Option<Amount>,
    /// Batas drawdown dari peak equity (bps, `1..=10000`) — modul [`drawdown`];
    /// diedit di config file executor (`policy.max_drawdown_bps`), bukan di kode.
    /// `None` → preflight menolak start; penegakan nilai butuh sumber equity (H-02).
    pub max_drawdown_bps: Option<u32>,
    /// Umur maksimum snapshot (ms). `None` → REJECT.
    pub freshness_limit_ms: Option<u64>,
}

impl Default for PolicyConfig {
    /// Default = **menolak SEMUA** (`enabled:false`, semua limit `None`) — fail-closed
    /// sesuai kontrak SPEC-CONTRACT (I-1) dan §12.4.
    fn default() -> Self {
        Self {
            enabled: false,
            min_net_profit: None,
            max_slippage_bps: None,
            max_gas_or_compute: None,
            daily_loss_limit: None,
            max_drawdown_bps: None,
            freshness_limit_ms: None,
        }
    }
}

/// Kill switch global (FR-13, §8): satu saklar operator untuk menghentikan semua
/// keputusan gate secara fail-closed.
///
/// `engage` menuliskan alasan (catatan wajib), `release` hanya berhasil bila disertai
/// catatan persetujuan (`approver_note`) — release tanpa catatan ditolak dan state
/// tetap engaged. Catatan release direkam pada field `reason` untuk audit trail
/// (FR-10); alasan engage sebelumnya dianggap sudah terekam di telemetry/operator log.
#[derive(Clone, Debug)]
pub struct KillSwitch {
    /// `true` = semua keputusan gate WAJIB REJECT.
    pub engaged: bool,
    /// Alasan engage terakhir atau catatan release terakhir (audit trail).
    pub reason: String,
}

impl KillSwitch {
    /// Kill switch baru: tidak engaged (kondisi awal default).
    pub fn new() -> Self {
        Self {
            engaged: false,
            reason: String::new(),
        }
    }

    /// Engage kill switch dengan alasan wajib (FR-13). Idempotent; alasan terakhir
    /// menimpa alasan sebelumnya.
    pub fn engage(&mut self, reason: impl Into<String>) {
        self.engaged = true;
        self.reason = reason.into();
    }

    /// Release kill switch; HANYA berhasil bila `approver_note` non-kosong (fail-closed:
    /// pelepasan tanpa catatan tidak diizinkan). Bila gagal, state tetap engaged.
    pub fn release(&mut self, approver_note: &str) -> Result<(), KillSwitchReleaseError> {
        if approver_note.trim().is_empty() {
            return Err(KillSwitchReleaseError::MissingApproverNote);
        }
        self.engaged = false;
        self.reason = format!("released — approver note: {approver_note}");
        Ok(())
    }
}

impl Default for KillSwitch {
    fn default() -> Self {
        Self::new()
    }
}

/// Kesalahan pelepasan kill switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KillSwitchReleaseError {
    /// `approver_note` kosong/whitespace — pelepasan tanpa catatan ditolak (FR-10).
    MissingApproverNote,
}

impl std::fmt::Display for KillSwitchReleaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KillSwitchReleaseError::MissingApproverNote => {
                write!(
                    f,
                    "kill switch release rejected: approver note is required (FR-10)"
                )
            }
        }
    }
}

impl std::error::Error for KillSwitchReleaseError {}

/// Gate kebijakan risiko (stateless, FR-06/07/10/13).
#[derive(Clone, Copy, Debug, Default)]
pub struct RiskGate;

impl RiskGate {
    /// Evaluasi satu kandidat terhadap kebijakan operator (§4.1, FR-06/07/10/13).
    ///
    /// Tidak pernah panic, tidak memiliki state, tidak melakukan I/O, dan SELALU
    /// fail-closed: `Approved` hanya jika seluruh pemeriksaan lulus dan net profit
    /// konservatif terhitung serta ≥ `min_net_profit`. Semua alasan penolakan
    /// dikumpulkan sekaligus (FR-10).
    ///
    /// Urutan pemeriksaan (semua dijalankan; tidak ada early-return agar alasan
    /// lengkap):
    /// kill switch → enabled → limit `None` → freshness/clock skew → expiry →
    /// konsistensi simulasi → gas vs limit → net profit konservatif vs minimum.
    pub fn evaluate(
        &self,
        cand: &Candidate,
        sim: &SimulationResult,
        cfg: &PolicyConfig,
        kill: &KillSwitch,
        now_ms: u64,
    ) -> PolicyDecision {
        let mut reasons: Vec<String> = Vec::new();

        // 1. Kill switch (FR-13): menghentikan SEMUA keputusan tanpa kecuali.
        if kill.engaged {
            reasons.push(if kill.reason.is_empty() {
                "kill switch engaged (no reason recorded)".to_string()
            } else {
                format!("kill switch engaged: {}", kill.reason)
            });
        }

        // 2. Kebijakan harus di-enable eksplisit oleh operator (default = tolak semua).
        if !cfg.enabled {
            reasons.push(
                "risk policy disabled (enabled=false; fail-closed default rejects all candidates)"
                    .to_string(),
            );
        }

        // 3. Limit wajib diketahui — `None` = unknown = REJECT (FR-06, §12.4).
        let min_profit = match cfg.min_net_profit {
            Some(v) => Some(v),
            None => {
                reasons.push(
                    "min_net_profit not configured (None -> reject, fail-closed)".to_string(),
                );
                None
            }
        };
        let max_gas = match cfg.max_gas_or_compute {
            Some(v) => Some(v),
            None => {
                reasons.push(
                    "max_gas_or_compute not configured (None -> reject, fail-closed)".to_string(),
                );
                None
            }
        };
        let freshness = match cfg.freshness_limit_ms {
            Some(v) => Some(v),
            None => {
                reasons.push(
                    "freshness_limit_ms not configured (None -> reject, fail-closed)".to_string(),
                );
                None
            }
        };

        // 4. Freshness snapshot (§8: data RPC stale → kandidat tidak valid saat inclusion).
        if let Some(limit_ms) = freshness {
            match now_ms.checked_sub(cand.snapshot.captured_at_ms) {
                None => reasons.push(format!(
                    "snapshot age cannot be computed (now_ms {now_ms} < captured_at_ms {}); treated as stale (fail-closed)",
                    cand.snapshot.captured_at_ms
                )),
                Some(age_ms) if age_ms > limit_ms => reasons.push(format!(
                    "snapshot stale: age {age_ms} ms exceeds freshness_limit_ms {limit_ms} ms"
                )),
                Some(_) => {}
            }
        }

        // 5. Expiry kandidat (batas fail-closed: `now >= expiry` dianggap sudah lewat).
        if now_ms >= cand.expiry_ms {
            reasons.push(format!(
                "candidate expired: expiry_ms {} reached/passed by now_ms {now_ms}",
                cand.expiry_ms
            ));
        }

        // 6. Konsistensi hasil simulasi (FR-05).
        if !sim.repayment_ok {
            reasons.push("simulation: flash-loan repayment not satisfied".to_string());
        }
        if !sim.legs_ok {
            reasons.push("simulation: one or more route legs failed".to_string());
        }
        if let Some(r) = &sim.revert_reason {
            reasons.push(format!("simulation reverted: {r}"));
        }

        // 7. Gas/compute aktual vs limit (keduanya diketahui; kasus `None` tertangkap
        //    di langkah 3 atau oleh `conservative_net_profit` di langkah 8).
        if let (Some(max_gas), Some(actual_gas)) = (max_gas, sim.costs.gas_or_compute.as_ref()) {
            if actual_gas.decimals() != max_gas.decimals() {
                reasons.push(
                    "gas_or_compute decimals differ from configured max_gas_or_compute (fail-closed)"
                        .to_string(),
                );
            } else if actual_gas.raw() > max_gas.raw() {
                reasons.push(format!(
                    "gas_or_compute {} raw exceeds configured max {} raw (decimals {})",
                    actual_gas.raw(),
                    max_gas.raw(),
                    actual_gas.decimals()
                ));
            }
        }

        // 8. Net profit konservatif §4.1 — satu-satunya sumber angka profit (FR-06:
        //    unknown cost / underflow → Err → REJECT; tidak ada default optimistis).
        let computed_profit: Option<Amount> = match conservative_net_profit(&sim.costs) {
            Ok(np) => Some(np),
            Err(e) => {
                reasons.push(format!(
                    "conservative net profit not computable (fail-closed): {e}"
                ));
                None
            }
        };

        if let (Some(min), Some(np)) = (min_profit, computed_profit.as_ref()) {
            if np.decimals() != min.decimals() {
                reasons.push(
                    "net profit decimals differ from min_net_profit decimals (fail-closed)"
                        .to_string(),
                );
            } else if np.raw() < min.raw() {
                reasons.push(format!(
                    "conservative net profit {} raw below min_net_profit {} raw (decimals {})",
                    np.raw(),
                    min.raw(),
                    min.decimals()
                ));
            }
        }

        if reasons.is_empty() {
            if let Some(np) = computed_profit {
                return PolicyDecision::Approved {
                    net_profit: np,
                    reasons: vec![format!(
                        "approved: kill switch disengaged, policy enabled, all limits configured, \
snapshot fresh, candidate not expired, simulation consistent, gas within limit, \
conservative net profit {} raw (decimals {}) >= min_net_profit",
                        np.raw(),
                        np.decimals()
                    )],
                };
            }
            // Tidak tercapai secara logika (reasons kosong => profit terhitung);
            // tetap fail-closed tanpa panic.
            reasons.push(
                "internal invariant violation: profit missing while no rejection reasons recorded \
(fail-closed)"
                    .to_string(),
            );
        }
        PolicyDecision::Rejected { reasons }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::{
        AssetId, ChainId, ChainRef, CostBreakdown, NetProfitError, ProtocolKind, RouteLeg,
        SnapshotRef, VenueRef,
    };

    // ---------- Fixture (semua nilai adalah label uji, BUKAN tarif/alamat protokol) ----------

    const NOW_MS: u64 = 1_001_000;

    fn fixture_numeraire() -> AssetId {
        AssetId {
            chain: ChainRef::Evm(ChainId(1)),
            address_or_mint: "fixture:numeraire-usdc-6dec".to_string(),
            symbol: "FIXTURE-USDC".to_string(),
            decimals: 6,
        }
    }

    fn fixture_costs(gas_raw: u128) -> CostBreakdown {
        let dec = 6;
        CostBreakdown {
            final_value: Some(Amount::new(2_000_000, dec)),
            principal: Some(Amount::new(1_500_000, dec)),
            flash_premium: Some(Amount::new(10_000, dec)),
            swap_fees: Some(Amount::new(5_000, dec)),
            gas_or_compute: Some(Amount::new(gas_raw, dec)),
            inclusion_costs: Some(Amount::new(1_000, dec)),
            slippage_buffer: Some(Amount::new(2_000, dec)),
            failure_cost_allowance: Some(Amount::new(1_000, dec)),
            op_costs: Some(Amount::new(500, dec)),
            risk_buffer: Some(Amount::new(500, dec)),
            numeraire: fixture_numeraire(),
        }
    }

    /// Net profit fixture: 2,000,000 - 1,500,000 - 10,000 - 5,000 - 100,000 - 1,000
    ///                - 2,000 - 1,000 - 500 - 500 = 380,000 (raw, 6 decimals).
    const FIXTURE_NET_PROFIT_RAW: u128 = 380_000;

    fn fixture_candidate() -> Candidate {
        let numeraire = fixture_numeraire();
        Candidate {
            id: "fixture-candidate-001".to_string(),
            chain: ChainRef::Evm(ChainId(1)),
            route: vec![RouteLeg {
                venue: VenueRef {
                    protocol: ProtocolKind::Unknown("fixture-protocol".to_string()),
                    address: "fixture:venue".to_string(),
                },
                from: numeraire,
                to: fixture_numeraire(),
                min_out: Amount::new(1, 6),
            }],
            principal: fixture_numeraire(),
            principal_amount: Amount::new(1_500_000, 6),
            est_repayment: Amount::new(1_510_000, 6),
            est_net_profit: Amount::new(FIXTURE_NET_PROFIT_RAW, 6),
            numeraire: fixture_numeraire(),
            snapshot: SnapshotRef {
                chain: ChainRef::Evm(ChainId(1)),
                block_or_slot: 42,
                captured_at_ms: 1_000_000,
                provider: "fixture-provider".to_string(),
            },
            created_at_ms: 999_000,
            expiry_ms: 1_100_000,
            source: "fixture-strategy".to_string(),
        }
    }

    fn fixture_sim(costs: CostBreakdown) -> SimulationResult {
        SimulationResult {
            legs_ok: true,
            repayment_ok: true,
            final_balance: Amount::new(2_000_000, 6),
            costs,
            revert_reason: None,
        }
    }

    fn enabled_cfg() -> PolicyConfig {
        PolicyConfig {
            enabled: true,
            min_net_profit: Some(Amount::new(100_000, 6)),
            max_slippage_bps: Some(50),
            max_gas_or_compute: Some(Amount::new(150_000, 6)),
            daily_loss_limit: Some(Amount::new(1_000_000, 6)),
            max_drawdown_bps: Some(1_000),
            freshness_limit_ms: Some(2_000),
        }
    }

    fn disengaged() -> KillSwitch {
        KillSwitch::new()
    }

    fn rejected_reasons(dec: PolicyDecision) -> Vec<String> {
        match dec {
            PolicyDecision::Rejected { reasons } => reasons,
            PolicyDecision::Approved {
                net_profit,
                reasons,
            } => panic!(
                "expected REJECTED, got APPROVED with net_profit raw={} reasons={reasons:?}",
                net_profit.raw()
            ),
        }
    }

    fn reasons_contain(reasons: &[String], needle: &str) -> bool {
        reasons.iter().any(|r| r.contains(needle))
    }

    // ---------- 1. Default config menolak semua ----------

    #[test]
    fn default_config_rejects_everything() {
        let dec = RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &PolicyConfig::default(),
            &disengaged(),
            NOW_MS,
        );
        let reasons = rejected_reasons(dec);
        assert!(reasons_contain(&reasons, "risk policy disabled"));
        assert!(reasons_contain(&reasons, "min_net_profit not configured"));
        assert!(reasons_contain(
            &reasons,
            "max_gas_or_compute not configured"
        ));
        assert!(reasons_contain(
            &reasons,
            "freshness_limit_ms not configured"
        ));
    }

    // ---------- 2. Tiap kondisi penolakan satu per satu ----------

    #[test]
    fn rejects_when_kill_switch_engaged() {
        let mut kill = KillSwitch::new();
        kill.engage("operator pause: anomaly detected");
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &kill,
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "kill switch engaged"));
        assert!(reasons_contain(
            &reasons,
            "operator pause: anomaly detected"
        ));
    }

    #[test]
    fn rejects_when_policy_disabled() {
        let mut cfg = enabled_cfg();
        cfg.enabled = false;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &cfg,
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "risk policy disabled"));
    }

    #[test]
    fn rejects_when_min_net_profit_none() {
        let mut cfg = enabled_cfg();
        cfg.min_net_profit = None;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &cfg,
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "min_net_profit not configured"));
    }

    #[test]
    fn rejects_when_max_gas_or_compute_none() {
        let mut cfg = enabled_cfg();
        cfg.max_gas_or_compute = None;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &cfg,
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(
            &reasons,
            "max_gas_or_compute not configured"
        ));
    }

    #[test]
    fn rejects_when_freshness_limit_none() {
        let mut cfg = enabled_cfg();
        cfg.freshness_limit_ms = None;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &cfg,
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(
            &reasons,
            "freshness_limit_ms not configured"
        ));
    }

    #[test]
    fn rejects_when_snapshot_stale() {
        // Umur 2,001 ms > limit 2,000 ms → stale; batas persis 2,000 ms masih lulus.
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &disengaged(),
            1_000_000 + 2_001,
        ));
        assert!(reasons_contain(&reasons, "snapshot stale"));
    }

    #[test]
    fn rejects_when_clock_skewed_backward() {
        // now < captured_at → umur tak terdefinisi → fail-closed stale.
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &disengaged(),
            999_999,
        ));
        assert!(reasons_contain(&reasons, "snapshot age cannot be computed"));
    }

    #[test]
    fn rejects_when_candidate_expired() {
        let mut cand = fixture_candidate();
        cand.expiry_ms = NOW_MS; // batas fail-closed: now >= expiry → lewat
        let reasons = rejected_reasons(RiskGate.evaluate(
            &cand,
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "candidate expired"));
    }

    #[test]
    fn rejects_when_repayment_not_ok() {
        let mut sim = fixture_sim(fixture_costs(100_000));
        sim.repayment_ok = false;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &sim,
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "repayment not satisfied"));
    }

    #[test]
    fn rejects_when_legs_not_ok() {
        let mut sim = fixture_sim(fixture_costs(100_000));
        sim.legs_ok = false;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &sim,
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "route legs failed"));
    }

    #[test]
    fn rejects_when_revert_reason_present() {
        let mut sim = fixture_sim(fixture_costs(100_000));
        sim.revert_reason = Some("fixture: out of gas".to_string());
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &sim,
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "simulation reverted"));
        assert!(reasons_contain(&reasons, "out of gas"));
    }

    #[test]
    fn rejects_when_gas_exceeds_limit() {
        // 160,000 > max 150,000 (raw, 6 decimals).
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(160_000)),
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "exceeds configured max"));
    }

    #[test]
    fn rejects_when_profit_below_minimum() {
        let mut cfg = enabled_cfg();
        cfg.min_net_profit = Some(Amount::new(400_000, 6)); // 400,000 > 380,000 fixture
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &cfg,
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "below min_net_profit"));
    }

    #[test]
    fn rejects_when_cost_unknown_fail_closed() {
        // Satu biaya menjadi None → conservative_net_profit → UnknownCost → REJECT.
        let mut costs = fixture_costs(100_000);
        costs.slippage_buffer = None;
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(costs),
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "not computable"));
        assert!(reasons_contain(&reasons, "slippage_buffer"));
    }

    #[test]
    fn rejects_when_costs_exceed_final_value() {
        // Total biaya > final value → underflow Amount (unsigned) → Arithmetic → REJECT.
        let mut costs = fixture_costs(100_000);
        costs.final_value = Some(Amount::new(1, 6));
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(costs),
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "not computable"));
    }

    #[test]
    fn rejects_on_decimals_mismatch() {
        let mut cfg = enabled_cfg();
        cfg.min_net_profit = Some(Amount::new(100_000, 8)); // decimals beda vs profit (6)
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &cfg,
            &disengaged(),
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "decimals differ"));
    }

    // ---------- 3. Approved path dengan fixture lengkap ----------

    #[test]
    fn approved_path_with_full_fixture() {
        let dec = RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &disengaged(),
            NOW_MS,
        );
        match dec {
            PolicyDecision::Approved {
                net_profit,
                reasons,
            } => {
                assert_eq!(net_profit.raw(), FIXTURE_NET_PROFIT_RAW);
                assert_eq!(net_profit.decimals(), 6);
                assert!(!reasons.is_empty(), "FR-10: reasons wajib non-kosong");
            }
            PolicyDecision::Rejected { reasons } => {
                panic!("expected APPROVED, got REJECTED reasons={reasons:?}")
            }
        }
    }

    #[test]
    fn fresh_boundary_and_expiry_boundary_still_pass() {
        // Umur persis = limit (2,000 ms) dan expiry jauh di depan → lulus.
        let dec = RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &disengaged(),
            1_000_000 + 2_000,
        );
        assert!(matches!(dec, PolicyDecision::Approved { .. }));
    }

    // ---------- 4. Kill switch menghentikan; release dengan catatan ----------

    #[test]
    fn kill_switch_release_requires_note_and_stays_engaged_on_failure() {
        let mut kill = KillSwitch::new();
        kill.engage("incident: fixture anomaly");
        // Release tanpa catatan → gagal + tetap engaged + gate tetap menolak.
        assert_eq!(
            kill.release("   "),
            Err(KillSwitchReleaseError::MissingApproverNote)
        );
        assert!(kill.engaged);
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &kill,
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "kill switch engaged"));
    }

    #[test]
    fn kill_switch_release_with_note_reenables_gate() {
        let mut kill = KillSwitch::new();
        kill.engage("incident: fixture anomaly");
        kill.release("approved by risk owner; incident resolved")
            .expect("note non-empty");
        assert!(!kill.engaged);
        assert!(kill.reason.contains("approved by risk owner"));
        // Setelah release, kandidat fixture kembali dievaluasi normal (approved).
        let dec = RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &enabled_cfg(),
            &kill,
            NOW_MS,
        );
        assert!(matches!(dec, PolicyDecision::Approved { .. }));
    }

    #[test]
    fn engaged_kill_switch_overrides_everything() {
        // Kill switch menang meskipun semua limit juga None (default config).
        let mut kill = KillSwitch::new();
        kill.engage("global pause");
        let reasons = rejected_reasons(RiskGate.evaluate(
            &fixture_candidate(),
            &fixture_sim(fixture_costs(100_000)),
            &PolicyConfig::default(),
            &kill,
            NOW_MS,
        ));
        assert!(reasons_contain(&reasons, "kill switch engaged"));
        assert!(reasons_contain(&reasons, "risk policy disabled"));
    }

    #[test]
    fn unknown_cost_error_display_is_descriptive() {
        let e = NetProfitError::UnknownCost("gas_or_compute");
        assert!(e.to_string().contains("gas_or_compute"));
    }
}
