//! `flh-simulator` — simulator transaksi penuh deterministik (offline, fixture-scoped).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §4.1 (rumus kelayakan: pembulatan konservatif — fee KE ATAS, output KE BAWAH),
//! §6.3.4 (komponen simulator: transaksi penuh, callback, repayment, fees, balance invariant,
//! slippage, hasil stres; simulasi TIDAK membuktikan inclusion atau profit), FR-05 (simulasi
//! penuh: borrow → legs → repayment → fee/rounding → batas output → kondisi revert), FR-06 /
//! §16.2.2–3 (invariant konservasi saldo; net profit konservatif; input tidak diketahui →
//! tidak lolos), §12.4 (tidak ada fee hard-coded sebagai fakta universal).
//! Kontrak API: `docs/evidence/SPEC-CONTRACT.md` (bagian `flh-simulator`).
//!
//! Fail-closed: fee yang tidak diketahui → `None` → REJECT di gate (simulator TIDAK
//! menambal/mengarang nilai); aritmetika 100% checked (tanpa panic, tanpa overflow diam-diam);
//! ketidakcocokan satuan/decimals/route → error atau hasil `legs_ok=false` yang dapat diaudit.

#![forbid(unsafe_code)]

use flh_domain::{Amount, AssetId, Candidate, CostBreakdown};
use std::fmt;

/// Error simulator (fail-closed; tanpa panic di library).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimError {
    /// Aritmetika checked gagal (overflow/underflow/nilai tidak valid).
    Arithmetic(String),
    /// Ketidakcocokan satuan (decimals) antar nilai yang dioperasikan; konteks diberi label.
    DecimalsMismatch(&'static str),
    /// Token akhir/principal bukan numeraire kandidat (§4.1: satu numeraire eksplisit).
    NumeraireMismatch,
    /// Route tidak kontinu (token masuk leg tidak cocok dengan token keluar leg sebelumnya).
    RouteMismatch(String),
    /// Kandidat tanpa leg tidak dapat disimulasikan (FR-05).
    EmptyRoute,
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimError::Arithmetic(s) => {
                write!(f, "arithmetic error (checked math, fail-closed): {s}")
            }
            SimError::DecimalsMismatch(ctx) => write!(f, "decimals mismatch: {ctx}"),
            SimError::NumeraireMismatch => write!(
                f,
                "numeraire mismatch: token akhir/principal bukan numeraire kandidat (§4.1 satu numeraire eksplisit)"
            ),
            SimError::RouteMismatch(s) => write!(f, "route mismatch: {s}"),
            SimError::EmptyRoute => {
                write!(f, "route kosong: kandidat tanpa leg tidak dapat disimulasikan (FR-05)")
            }
        }
    }
}

impl std::error::Error for SimError {}

/// Input satu leg untuk [`LegModel`] (kontrak).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegInput {
    /// Saldo masuk ke leg ini.
    pub amount_in: Amount,
    /// Token asal.
    pub from: AssetId,
    /// Token tujuan.
    pub to: AssetId,
    /// Kutipan gross fixture untuk leg ini (berlabel uji).
    ///
    /// `simulate_full` mengisi passthrough berlabel (`== amount_in`) karena kandidat tidak
    /// membawa harga; model uji lain (trait publik) bebas memakai harga fixture sebenarnya.
    /// Angka ini BUKAN tarif protokol (§12.4).
    pub fixture_quote: Amount,
}

/// Output satu leg dari [`LegModel`] (kontrak).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegOutput {
    /// Jumlah keluar aktual yang diterima ke saldo (sudah dikurangi fee oleh model).
    pub amount_out: Amount,
    /// Fee leg (satuan token asal, dibulatkan KE ATAS oleh model konservatif).
    pub fee: Amount,
}

/// Model simulasi satu leg (kontrak). Implementasi harus deterministik dan tanpa I/O.
pub trait LegModel {
    /// Simulasikan satu leg; `Err` berarti leg revert (ditangkap [`simulate_full`] menjadi
    /// `SimulationResult { legs_ok: false, revert_reason: Some(..) }`).
    fn simulate(&self, input: &LegInput) -> Result<LegOutput, SimError>;
}

/// Model leg kutipan-tetap dari fixture uji (kontrak; satu-satunya impl bawaan crate ini).
///
/// **PERINGATAN §12.4 (tegas):** harga dan parameter fee pada model ini adalah **fixture uji
/// berlabel** — BUKAN tarif protokol, BUKAN fee resmi Aave/Balancer/Uniswap/Kamino/Solend,
/// dan BUKAN fakta universal. Tidak ada fee yang di-hard-code sebagai "fakta universal";
/// fee protokol aktual hanya boleh berasal dari deployment terverifikasi (§5, §17.1-I1)
/// atau fixture yang diberi label uji.
///
/// Semantik (deterministik, konservatif):
/// - `fee = ceil(amount_in × fee_num / fee_den)` (pembulatan fee KE ATAS — kontrak #5),
/// - `amount_out = fixture_quote - fee` (fee diambil dari kutipan; tanpa pembulatan optimis).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedQuoteLegModel {
    fee_num: u128,
    fee_den: u128,
}

impl FixedQuoteLegModel {
    /// Model dengan parameter fee fixture `(fee_num, fee_den)` BERLABEL UJI.
    /// BUKAN tarif protokol apa pun (§12.4). `fee_den == 0` ditolak saat `simulate`.
    pub fn new(fee_num: u128, fee_den: u128) -> Self {
        FixedQuoteLegModel { fee_num, fee_den }
    }
}

impl LegModel for FixedQuoteLegModel {
    fn simulate(&self, input: &LegInput) -> Result<LegOutput, SimError> {
        if self.fee_den == 0 {
            return Err(SimError::Arithmetic(
                "fee_den == 0 (parameter fixture tidak valid)".to_string(),
            ));
        }
        if input.amount_in.decimals() != input.fixture_quote.decimals() {
            return Err(SimError::DecimalsMismatch(
                "fixed-quote: fixture_quote vs amount_in",
            ));
        }
        let fee_raw = if self.fee_num == 0 {
            0u128
        } else {
            let prod = input
                .amount_in
                .raw()
                .checked_mul(self.fee_num)
                .ok_or_else(|| {
                    SimError::Arithmetic("fee: amount_in * fee_num overflow".to_string())
                })?;
            ceil_div_u128(prod, self.fee_den)
                .ok_or_else(|| SimError::Arithmetic("fee: pembagi nol".to_string()))?
        };
        let fee = Amount::new(fee_raw, input.amount_in.decimals());
        let amount_out = input.fixture_quote.checked_sub(&fee).ok_or_else(|| {
            SimError::Arithmetic("fixed-quote: quote < fee (underflow)".to_string())
        })?;
        Ok(LegOutput { amount_out, fee })
    }
}

/// Hasil simulasi penuh (kontrak).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationResult {
    /// Semua leg selesai tanpa revert dan tanpa pelanggaran `min_out`.
    pub legs_ok: bool,
    /// `final_balance >= est_repayment` (pinjaman flash bisa dilunasi pada transaksi yang sama).
    pub repayment_ok: bool,
    /// Saldo akhir dalam satuan token akhir route (== numeraire bila `legs_ok`).
    pub final_balance: Amount,
    /// Rincian biaya §4.1; field `None` = tidak diketahui = REJECT di gate (fail-closed).
    pub costs: CostBreakdown,
    /// Alasan revert (terisi saat model `Err` atau `min_out` dilanggar); `None` bila semua ok.
    pub revert_reason: Option<String>,
}

/// Simulasikan kandidat penuh: borrow → tiap leg → repayment → fee/rounding → batas output
/// → kondisi revert (FR-05), dengan matematika konservatif §4.1 dan konservasi saldo checked
/// (§16.2.2–3).
///
/// Logika:
/// 1. Validasi fail-closed: route tidak kosong; `principal == numeraire` (satu numeraire §4.1);
///    `est_repayment >= principal_amount` (premium flash tidak boleh negatif).
/// 2. Untuk tiap [`flh_domain::RouteLeg`] (berurutan): leg diproses oleh `model`; saldo berjalan
///    hanya lewat checked math. Kesalahan model / pelanggaran `min_out` → `Ok(SimulationResult)`
///    dengan `legs_ok=false`, `revert_reason` terisi, `final_value=None` (fail-closed; revert
///    mengembalikan state — saldo akhir = principal; §16.2.1 tidak ada "berhasil sebagian").
/// 3. Fee KE ATAS (ceil) ditanggung model; output dari model dipakai apa adanya (tanpa
///    pembulatan optimis). `swap_fees` = jumlah fee seluruh leg; agregasi lintas leg menuntut
///    decimals seragam (fixture-scoped) — jika tidak, fail-closed `Err(DecimalsMismatch)`.
/// 4. `slippage_buffer` = margin leg TERAKHIR (`amount_out - min_out`, satuan numeraire —
///    satu-satunya margin yang jujur satu-satuan tanpa rate konversi; margin leg perantara
///    bersatuan token perantara dan tidak dijumlahkan tanpa rate, fail-closed §12.4). Nilai
///    integer persis (tanpa pembulatan optimis; "ceil" pada bilangan bulat = identitas).
/// 5. `repayment_ok = final_balance >= est_repayment` (kekurangan BUKAN error — dilaporkan
///    `repayment_ok=false` untuk keputusan gate).
/// 6. `flash_premium = est_repayment - principal_amount`; `final_value` = saldo akhir bila
///    token akhir == numeraire, selain itu `Err(SimError::NumeraireMismatch)`.
/// 7. `gas_or_compute` dan `inclusion` di-pass-through apa adanya: `None` → field `None`
///    (fail-closed di gate; simulator TIDAK menambal nilai). `failure_cost_allowance`,
///    `op_costs`, `risk_buffer` = `None` (angka ambang menunggu keputusan owner ADR-007;
///    `failure_cost_allowance` tidak punya parameter pada signature kontrak).
pub fn simulate_full(
    candidate: &Candidate,
    model: &dyn LegModel,
    gas_or_compute: Option<Amount>,
    inclusion: Option<Amount>,
) -> Result<SimulationResult, SimError> {
    if candidate.route.is_empty() {
        return Err(SimError::EmptyRoute);
    }
    if candidate.principal != candidate.numeraire {
        return Err(SimError::NumeraireMismatch);
    }
    if candidate.principal_amount.decimals() != candidate.est_repayment.decimals() {
        return Err(SimError::DecimalsMismatch(
            "principal_amount vs est_repayment",
        ));
    }
    let premium = candidate
        .est_repayment
        .checked_sub(&candidate.principal_amount)
        .ok_or_else(|| {
            SimError::Arithmetic(
                "est_repayment < principal_amount (premium flash negatif)".to_string(),
            )
        })?;

    let mut balance = candidate.principal_amount;
    let mut prev_token = candidate.principal.clone();
    let mut fees_acc: Option<Amount> = None;
    let mut final_margin: Option<Amount> = None;

    for (idx, leg) in candidate.route.iter().enumerate() {
        if leg.from != prev_token {
            return Err(SimError::RouteMismatch(format!(
                "leg {idx}: token masuk tidak cocok dengan saldo berjalan"
            )));
        }
        if leg.min_out.decimals() != leg.to.decimals() {
            return Err(SimError::DecimalsMismatch("min_out vs leg.to"));
        }
        let input = LegInput {
            amount_in: balance,
            from: leg.from.clone(),
            to: leg.to.clone(),
            // Passthrough berlabel (lihat doc `LegInput::fixture_quote`): kandidat tidak
            // membawa harga; harga nyata datang dari model/fixture uji.
            fixture_quote: balance,
        };
        let out = match model.simulate(&input) {
            Ok(o) => o,
            Err(e) => {
                return Ok(reverted_result(
                    candidate,
                    premium,
                    gas_or_compute,
                    inclusion,
                    format!("leg {idx} reverted: {e}"),
                ));
            }
        };
        if out.amount_out.decimals() != leg.to.decimals() {
            return Err(SimError::DecimalsMismatch("amount_out vs leg.to"));
        }
        if out.fee.decimals() != leg.from.decimals() {
            return Err(SimError::DecimalsMismatch("fee vs leg.from"));
        }
        // FR-05: batas output. margin = amount_out - min_out; None = out < min_out (revert).
        let margin = match out.amount_out.checked_sub(&leg.min_out) {
            Some(m) => m,
            None => {
                return Ok(reverted_result(
                    candidate,
                    premium,
                    gas_or_compute,
                    inclusion,
                    format!(
                        "leg {idx} min_out violated: out_raw={} < min_raw={}",
                        out.amount_out.raw(),
                        leg.min_out.raw()
                    ),
                ));
            }
        };
        final_margin = Some(margin);
        fees_acc = Some(match fees_acc {
            None => out.fee,
            Some(acc) => match acc.checked_add(&out.fee) {
                Some(x) => x,
                None => {
                    return Err(SimError::DecimalsMismatch(
                        "swap_fees: decimals fee tidak seragam antar leg (agregasi ditolak, fail-closed)",
                    ));
                }
            },
        });
        balance = out.amount_out;
        prev_token = leg.to.clone();
    }

    if prev_token != candidate.numeraire {
        return Err(SimError::NumeraireMismatch);
    }
    // decimals final_balance == numeraire.decimals (equality di atas) dan
    // est_repayment.decimals == principal.decimals (cek awal) → perbandingan raw valid.
    let repayment_ok = balance.raw() >= candidate.est_repayment.raw();
    let costs = CostBreakdown {
        final_value: Some(balance),
        principal: Some(candidate.principal_amount),
        flash_premium: Some(premium),
        swap_fees: fees_acc,
        gas_or_compute,
        inclusion_costs: inclusion,
        slippage_buffer: final_margin,
        failure_cost_allowance: None,
        op_costs: None,
        risk_buffer: None,
        numeraire: candidate.numeraire.clone(),
    };
    Ok(SimulationResult {
        legs_ok: true,
        repayment_ok,
        final_balance: balance,
        costs,
        revert_reason: None,
    })
}

/// Hasil saat leg revert: seluruh transaksi atomik kembali (§16.2.1 — tidak ada "berhasil
/// sebagian"); borrow dibatalkan sehingga saldo akhir = principal; nilai akhir tidak diketahui
/// (fail-closed `final_value=None` → gate wajib menolak).
fn reverted_result(
    candidate: &Candidate,
    premium: Amount,
    gas_or_compute: Option<Amount>,
    inclusion: Option<Amount>,
    reason: String,
) -> SimulationResult {
    SimulationResult {
        legs_ok: false,
        repayment_ok: false,
        final_balance: candidate.principal_amount,
        costs: CostBreakdown {
            final_value: None,
            principal: Some(candidate.principal_amount),
            flash_premium: Some(premium),
            swap_fees: None,
            gas_or_compute,
            inclusion_costs: inclusion,
            slippage_buffer: None,
            failure_cost_allowance: None,
            op_costs: None,
            risk_buffer: None,
            numeraire: candidate.numeraire.clone(),
        },
        revert_reason: Some(reason),
    }
}

/// Pembagian bulat KE ATAS untuk u128; `None` bila pembagi nol.
fn ceil_div_u128(value: u128, d: u128) -> Option<u128> {
    if d == 0 {
        return None;
    }
    if value == 0 {
        return Some(0);
    }
    Some((value - 1) / d + 1)
}

// ---------------------------------------------------------------------------
// Tests (kontrak #8: happy path + fail-closed + edge/overflow; offline deterministik).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::{ChainId, ChainRef, ProtocolKind, RouteLeg, SnapshotRef, VenueRef};

    const DEC: u8 = 6;

    fn evm() -> ChainRef {
        ChainRef::Evm(ChainId(1))
    }

    fn asset(addr: &str, sym: &str) -> AssetId {
        AssetId {
            chain: evm(),
            address_or_mint: addr.to_string(),
            symbol: sym.to_string(),
            decimals: DEC,
        }
    }

    fn amt(raw: u128) -> Amount {
        Amount::new(raw, DEC)
    }

    fn leg(from: AssetId, to: AssetId, min_out: u128) -> RouteLeg {
        RouteLeg {
            venue: VenueRef {
                protocol: ProtocolKind::UniswapV2,
                address: "0xfixture-venue".to_string(),
            },
            from,
            to,
            min_out: Amount::new(min_out, DEC),
        }
    }

    fn candidate(route: Vec<RouteLeg>, principal_amount: u128, est_repayment: u128) -> Candidate {
        let a = asset("0xaaa", "AAA");
        Candidate {
            id: "fixture-candidate".to_string(),
            chain: evm(),
            route,
            principal: a.clone(),
            principal_amount: Amount::new(principal_amount, DEC),
            est_repayment: Amount::new(est_repayment, DEC),
            est_net_profit: Amount::new(0, DEC),
            numeraire: a,
            snapshot: SnapshotRef {
                chain: evm(),
                block_or_slot: 100,
                captured_at_ms: 1_000,
                provider: "fixture-test".to_string(),
            },
            created_at_ms: 1_500,
            expiry_ms: 5_000,
            source: "fixture".to_string(),
        }
    }

    /// Model uji berlabel: out_gross = in × num / den (truncation), fee = ceil(in × fee_num / fee_den).
    /// Semua parameter adalah fixture uji — BUKAN tarif protokol (§12.4).
    struct GrowthModel {
        num: u128,
        den: u128,
        fee_num: u128,
        fee_den: u128,
    }

    impl GrowthModel {
        /// Replikasi langkah model untuk verifikasi identitas konservasi di property test.
        fn step(&self, in_raw: u128) -> Option<(u128, u128, u128)> {
            let gross = in_raw.checked_mul(self.num)? / self.den;
            let fee = if self.fee_num == 0 {
                0u128
            } else {
                ceil_div_u128(in_raw.checked_mul(self.fee_num)?, self.fee_den)?
            };
            let out = gross.checked_sub(fee)?;
            Some((gross, fee, out))
        }
    }

    impl LegModel for GrowthModel {
        fn simulate(&self, input: &LegInput) -> Result<LegOutput, SimError> {
            if self.den == 0 || self.fee_den == 0 {
                return Err(SimError::Arithmetic(
                    "parameter model tidak valid".to_string(),
                ));
            }
            match self.step(input.amount_in.raw()) {
                Some((_gross, fee, out)) => Ok(LegOutput {
                    amount_out: Amount::new(out, DEC),
                    fee: Amount::new(fee, DEC),
                }),
                None => Err(SimError::Arithmetic(
                    "growth-model: overflow/underflow".to_string(),
                )),
            }
        }
    }

    struct ErrModel;

    impl LegModel for ErrModel {
        fn simulate(&self, _input: &LegInput) -> Result<LegOutput, SimError> {
            Err(SimError::Arithmetic("boom fixture".to_string()))
        }
    }

    fn two_leg_route(min0: u128, min1: u128) -> Vec<RouteLeg> {
        vec![
            leg(asset("0xaaa", "AAA"), asset("0xbbb", "BBB"), min0),
            leg(asset("0xbbb", "BBB"), asset("0xaaa", "AAA"), min1),
        ]
    }

    #[test]
    fn happy_path_two_legs_conserves_balance() {
        // Fixture berlabel: gain 1% per leg (101/100), tanpa fee; est_repayment = 1_010_000
        // (premium 10_000). BUKAN tarif protokol (§12.4).
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let cand = candidate(two_leg_route(1_000_000, 1_000_000), 1_000_000, 1_010_000);
        let res = simulate_full(&cand, &model, None, None)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert!(res.legs_ok);
        assert!(res.repayment_ok);
        assert!(res.revert_reason.is_none());
        // leg1: 1_000_000 × 101/100 = 1_010_000; leg2: 1_010_000 × 101/100 = 1_020_100.
        assert_eq!(res.final_balance.raw(), 1_020_100);
        assert_eq!(res.final_balance.decimals(), DEC);
        let c = &res.costs;
        assert_eq!(c.final_value.as_ref().map(|a| a.raw()), Some(1_020_100));
        assert_eq!(c.principal.as_ref().map(|a| a.raw()), Some(1_000_000));
        assert_eq!(c.flash_premium.as_ref().map(|a| a.raw()), Some(10_000));
        assert_eq!(c.swap_fees.as_ref().map(|a| a.raw()), Some(0));
        // slippage_buffer = margin leg terakhir (satuan numeraire): 1_020_100 - 1_000_000.
        assert_eq!(c.slippage_buffer.as_ref().map(|a| a.raw()), Some(20_100));
        // Konservasi (kontrak property): final = principal + Σδ − Σfee; δ1=10_000, δ2=10_100.
        let sum_fee = 0u128;
        assert_eq!(1_000_000 + 10_000 + 10_100 - sum_fee, 1_020_100);
    }

    #[test]
    fn fees_are_ceiled_and_summed_across_legs() {
        // Fixture berlabel: gain 1%, fee 0.3% (3/1000) — parameter uji, BUKAN tarif protokol.
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 3,
            fee_den: 1_000,
        };
        let cand = candidate(two_leg_route(0, 0), 1_000_000, 1_010_000);
        let res = simulate_full(&cand, &model, None, None)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert!(res.legs_ok && res.repayment_ok);
        // leg1: gross 1_010_000, fee ceil(1_000_000×3/1000)=3_000 → out 1_007_000.
        // leg2: gross 1_017_070, fee ceil(1_007_000×3/1000)=ceil(3021)=3021 → out 1_014_049.
        assert_eq!(res.final_balance.raw(), 1_014_049);
        assert_eq!(res.costs.swap_fees.as_ref().map(|a| a.raw()), Some(6_021));
        // Konservasi: principal + Σδ(10_000 + 10_070) − Σfee(6_021).
        assert_eq!(1_000_000 + 10_000 + 10_070 - 6_021, 1_014_049);
    }

    #[test]
    fn none_costs_stay_none_fail_closed() {
        let model = FixedQuoteLegModel::new(0, 1);
        let cand = candidate(two_leg_route(0, 0), 1_000_000, 1_000_000);
        let res = simulate_full(&cand, &model, None, None)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        let c = &res.costs;
        assert!(
            c.gas_or_compute.is_none(),
            "None input → field None (fail-closed)"
        );
        assert!(
            c.inclusion_costs.is_none(),
            "None input → field None (fail-closed)"
        );
        assert!(c.failure_cost_allowance.is_none(), "menunggu ADR-007");
        assert!(c.op_costs.is_none(), "menunggu ADR-007");
        assert!(c.risk_buffer.is_none(), "menunggu ADR-007");
    }

    #[test]
    fn some_costs_pass_through_without_invention() {
        let model = FixedQuoteLegModel::new(0, 1);
        let cand = candidate(two_leg_route(0, 0), 1_000_000, 1_000_000);
        let res = simulate_full(&cand, &model, Some(amt(50_000)), Some(amt(1_000)))
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert_eq!(
            res.costs.gas_or_compute.as_ref().map(|a| a.raw()),
            Some(50_000)
        );
        assert_eq!(
            res.costs.inclusion_costs.as_ref().map(|a| a.raw()),
            Some(1_000)
        );
    }

    #[test]
    fn repayment_shortfall_reports_repayment_ok_false() {
        // est_repayment 2_000_000 > final 1_020_100 → repayment_ok=false (BUKAN error; gate yang menolak).
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let cand = candidate(two_leg_route(0, 0), 1_000_000, 2_000_000);
        let res = simulate_full(&cand, &model, None, None)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert!(res.legs_ok);
        assert!(!res.repayment_ok);
        assert!(res.costs.final_value.is_some());
    }

    #[test]
    fn negative_flash_premium_is_fail_closed() {
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let cand = candidate(two_leg_route(0, 0), 1_000_000, 900_000);
        match simulate_full(&cand, &model, None, None) {
            Err(SimError::Arithmetic(_)) => {}
            other => panic!("expected Arithmetic, got: {other:?}"),
        }
    }

    #[test]
    fn model_error_fills_revert_reason_and_stays_fail_closed() {
        let cand = candidate(two_leg_route(0, 0), 1_000_000, 1_000_000);
        let res = simulate_full(&cand, &ErrModel, None, None)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert!(!res.legs_ok);
        assert!(!res.repayment_ok);
        let reason = res
            .revert_reason
            .unwrap_or_else(|| panic!("revert_reason harus terisi saat model Err"));
        assert!(
            reason.contains("boom fixture"),
            "alasan tidak informatif: {reason}"
        );
        // Revert atomik (§16.2.1): borrow kembali → saldo akhir = principal.
        assert_eq!(res.final_balance.raw(), 1_000_000);
        assert!(
            res.costs.final_value.is_none(),
            "final_value None = fail-closed"
        );
        assert!(res.costs.swap_fees.is_none());
    }

    #[test]
    fn min_out_violation_fails_leg_with_reason() {
        // Model 1:1 (100/100) dengan min_out 1_500_000 > out 1_000_000 → leg gagal.
        let model = GrowthModel {
            num: 100,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let cand = candidate(two_leg_route(1_500_000, 0), 1_000_000, 1_000_000);
        let res = simulate_full(&cand, &model, None, None)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert!(!res.legs_ok);
        let reason = res
            .revert_reason
            .unwrap_or_else(|| panic!("revert_reason harus terisi"));
        assert!(reason.contains("min_out violated"), "alasan: {reason}");
        assert!(res.costs.final_value.is_none());
    }

    #[test]
    fn final_token_not_numeraire_is_error() {
        // Route A→B→A→B: token akhir B ≠ numeraire A → Err(NumeraireMismatch).
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let route = vec![
            leg(asset("0xaaa", "AAA"), asset("0xbbb", "BBB"), 0),
            leg(asset("0xbbb", "BBB"), asset("0xaaa", "AAA"), 0),
            leg(asset("0xaaa", "AAA"), asset("0xbbb", "BBB"), 0),
        ];
        let cand = candidate(route, 1_000_000, 1_000_000);
        match simulate_full(&cand, &model, None, None) {
            Err(SimError::NumeraireMismatch) => {}
            other => panic!("expected NumeraireMismatch, got: {other:?}"),
        }
        // principal ≠ numeraire juga ditolak (satu numeraire eksplisit, §4.1).
        let mut cand2 = candidate(two_leg_route(0, 0), 1_000_000, 1_000_000);
        cand2.numeraire = asset("0xccc", "CCC");
        match simulate_full(&cand2, &model, None, None) {
            Err(SimError::NumeraireMismatch) => {}
            other => panic!("expected NumeraireMismatch, got: {other:?}"),
        }
    }

    #[test]
    fn broken_route_continuity_is_error() {
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        // Leg pertama bertoken asal B sementara principal A → RouteMismatch.
        let route = vec![
            leg(asset("0xbbb", "BBB"), asset("0xaaa", "AAA"), 0),
            leg(asset("0xaaa", "AAA"), asset("0xbbb", "BBB"), 0),
        ];
        let cand = candidate(route, 1_000_000, 1_000_000);
        match simulate_full(&cand, &model, None, None) {
            Err(SimError::RouteMismatch(_)) => {}
            other => panic!("expected RouteMismatch, got: {other:?}"),
        }
    }

    #[test]
    fn empty_route_is_error() {
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let cand = candidate(vec![], 1_000_000, 1_000_000);
        match simulate_full(&cand, &model, None, None) {
            Err(SimError::EmptyRoute) => {}
            other => panic!("expected EmptyRoute, got: {other:?}"),
        }
    }

    #[test]
    fn decimals_mismatch_is_fail_closed() {
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 0,
            fee_den: 1,
        };
        let mut cand = candidate(two_leg_route(0, 0), 1_000_000, 1_000_000);
        cand.est_repayment = Amount::new(1_000_000, 8);
        match simulate_full(&cand, &model, None, None) {
            Err(SimError::DecimalsMismatch(_)) => {}
            other => panic!("expected DecimalsMismatch, got: {other:?}"),
        }
    }

    #[test]
    fn fixed_quote_leg_model_is_passthrough_minus_ceiled_fee() {
        let model = FixedQuoteLegModel::new(3, 1_000);
        let input = LegInput {
            amount_in: amt(1_000),
            from: asset("0xaaa", "AAA"),
            to: asset("0xbbb", "BBB"),
            fixture_quote: amt(1_000),
        };
        let out = model
            .simulate(&input)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert_eq!(
            out.fee.raw(),
            3,
            "fee ceil(1000×3/1000)=3 (parameter fixture)"
        );
        assert_eq!(out.amount_out.raw(), 997);
        assert_eq!(out.amount_out.decimals(), DEC);

        // Tanpa fee: passthrough penuh.
        let zero = FixedQuoteLegModel::new(0, 1);
        let out0 = zero
            .simulate(&input)
            .unwrap_or_else(|e| panic!("expected ok, got: {e}"));
        assert_eq!(out0.amount_out.raw(), 1_000);
        assert_eq!(out0.fee.raw(), 0);

        // fee_den = 0 → ditolak (fail-closed).
        let bad = FixedQuoteLegModel::new(1, 0);
        assert!(bad.simulate(&input).is_err());
        // quote < fee → underflow ditolak.
        let big_fee = FixedQuoteLegModel::new(2, 1);
        assert!(big_fee.simulate(&input).is_err());
    }

    /// Property test kontrak: konservasi saldo dengan checked math —
    /// `final == principal + Σ(delta) − Σ(fee)` untuk fixture yang feasible, TANPA overflow
    /// panic pada seluruh grid parameter (termasuk nilai ekstrem). Deterministik (tanpa rand).
    #[test]
    fn property_balance_conservation_no_overflow_panic() {
        let principals: [u128; 4] = [1_000_000, 999_983, 1_000_000_000_000_000_000, 1u128 << 100];
        let gains: [(u128, u128); 4] = [(101, 100), (110, 100), (100, 100), (99, 100)];
        let fees: [(u128, u128); 4] = [(0, 1), (3, 1_000), (1, 3), (7, 10)];
        let min_outs: [u128; 3] = [0, 500_000, u128::MAX];
        let mut ok_cases = 0u32;
        let mut fail_cases = 0u32;

        for &principal in &principals {
            for &(num, den) in &gains {
                for &(fnum, fden) in &fees {
                    for &min_out in &min_outs {
                        for &legs in &[2usize, 4usize] {
                            let model = GrowthModel {
                                num,
                                den,
                                fee_num: fnum,
                                fee_den: fden,
                            };
                            let mut route = Vec::new();
                            for i in 0..legs {
                                if i % 2 == 0 {
                                    route.push(leg(
                                        asset("0xaaa", "AAA"),
                                        asset("0xbbb", "BBB"),
                                        min_out,
                                    ));
                                } else {
                                    route.push(leg(
                                        asset("0xbbb", "BBB"),
                                        asset("0xaaa", "AAA"),
                                        min_out,
                                    ));
                                }
                            }
                            // est_repayment = principal + 10_000 (premium fixture berlabel).
                            let est = principal
                                .checked_add(10_000)
                                .unwrap_or_else(|| panic!("est overflow di test grid"));
                            let cand = candidate(route, principal, est);
                            let res = match simulate_full(&cand, &model, Some(amt(7)), None) {
                                Ok(r) => r,
                                Err(e) => panic!("grid tidak boleh Err tanpa alasan: {e}"),
                            };
                            // Replikasi rantai model di sisi test (fixture diketahui).
                            let mut in_raw = principal;
                            let mut sum_delta: i128 = 0;
                            let mut sum_fee: u128 = 0;
                            let mut feasible = true;
                            for _ in 0..legs {
                                match model.step(in_raw) {
                                    Some((gross, fee, out)) => {
                                        sum_delta += gross as i128 - in_raw as i128;
                                        sum_fee += fee;
                                        in_raw = out;
                                    }
                                    None => {
                                        feasible = false;
                                        break;
                                    }
                                }
                            }
                            if res.legs_ok {
                                ok_cases += 1;
                                assert!(feasible, "legs_ok tapi model test menganggap infeasible");
                                assert_eq!(
                                    res.final_balance.raw(),
                                    in_raw,
                                    "rantai saldo melenceng"
                                );
                                // Identitas kontrak: final = principal + Σδ − Σfee.
                                assert_eq!(
                                    res.final_balance.raw() as i128,
                                    principal as i128 + sum_delta - sum_fee as i128,
                                    "konservasi saldo dilanggar"
                                );
                                assert_eq!(
                                    res.repayment_ok,
                                    res.final_balance.raw() >= est,
                                    "repayment_ok tidak konsisten"
                                );
                                assert_eq!(
                                    res.costs.swap_fees.as_ref().map(|a| a.raw()),
                                    Some(sum_fee)
                                );
                                assert_eq!(
                                    res.costs.gas_or_compute.as_ref().map(|a| a.raw()),
                                    Some(7)
                                );
                                assert!(res.costs.inclusion_costs.is_none());
                                assert!(res.revert_reason.is_none());
                            } else {
                                fail_cases += 1;
                                let reason = res
                                    .revert_reason
                                    .clone()
                                    .unwrap_or_else(|| panic!("kegagalan wajib beralasan (FR-10)"));
                                assert!(res.costs.final_value.is_none(), "fail-closed final_value");
                                assert!(res.costs.swap_fees.is_none(), "revert → swap_fees None");
                                assert_eq!(
                                    res.final_balance.raw(),
                                    principal,
                                    "revert atomik: saldo kembali ke principal"
                                );
                                if feasible {
                                    assert!(
                                        reason.contains("min_out violated"),
                                        "model feasible tapi gagal → harus karena min_out: {reason}"
                                    );
                                    assert!(min_out > 0, "min_out=0 tidak mungkin dilanggar");
                                } else {
                                    assert!(
                                        reason.contains("reverted"),
                                        "kegagalan model harus tercatat sebagai revert: {reason}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            ok_cases > 0,
            "property test tanpa kasus sukses = tidak bermakna"
        );
        assert!(
            fail_cases > 0,
            "property test tanpa kasus gagal = tidak bermakna"
        );
    }

    #[test]
    fn extreme_values_do_not_panic() {
        // u128::MAX × fee_num overflow di model → Err ditangkap → legs_ok=false, tanpa panic.
        let model = GrowthModel {
            num: 101,
            den: 100,
            fee_num: 3,
            fee_den: 1_000,
        };
        let cand = candidate(two_leg_route(0, 0), u128::MAX, u128::MAX);
        // est_repayment == principal (premium 0) — checked_sub ok.
        let res = simulate_full(&cand, &model, None, None)
            .unwrap_or_else(|e| panic!("revert harus Ok, bukan Err: {e}"));
        assert!(!res.legs_ok);
        assert!(res.revert_reason.is_some());
    }
}
