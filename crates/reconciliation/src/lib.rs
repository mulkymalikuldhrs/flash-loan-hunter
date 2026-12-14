//! flh-reconciliation — receipt reconciler: realized PnL dari status final (§6.3.9, AC-ECON-02).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.3.9 (Receipt reconciler: delta aset, biaya, revert/failure → ledger), FR-09
//! (rekonsiliasi hasil; tangani timeout, reorg, blockhash kedaluwarsa, duplicate, status belum
//! final), AC-ECON-02 (no-inclusion/revert TIDAK PERNAH dicatat sebagai realized profit),
//! §4.1 (formula biaya), §12.4 (fail-closed bila tidak diketahui).
//!
//! Aturan WAJIB AC-ECON-02:
//! - [`FinalStatus::Included`] → net = sum(realized_deltas) − sum(fees_paid) (delta aktual).
//! - [`FinalStatus::Reverted`] / [`FinalStatus::Expired`] → net = (−sum fees) + delta aktual,
//!   dan TIDAK BOLEH menghasilkan realized profit positif: receipt yang mengklaim profit
//!   positif pada status non-sukses → [`ReconError::ImpossibleProfit`] (fail-closed).
//! - [`FinalStatus::Unknown`] → `Err(ReconError::StatusNotFinal)` (pilihan fail-closed dari dua
//!   opsi kontrak: Err ATAU net ≤ 0).
//!
//! Uang = fixed-point raw units per aset; tidak ada float (§16.2). Tidak ada jaringan.

#![forbid(unsafe_code)]

use flh_domain::{AssetId, ChainRef};
use std::fmt;

/// Status final receipt (FR-09). `Unknown` = belum final/tidak pasti — tidak boleh dihitung profit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalStatus {
    Included,
    Reverted,
    Expired,
    Unknown,
}

/// Model receipt dari broadcaster/monitoring (kontrak SPEC-CONTRACT).
#[derive(Debug, Clone)]
pub struct ReceiptModel {
    pub submission_id: String,
    pub final_status: FinalStatus,
    /// Delta aktual per aset (raw units, boleh negatif = outflow).
    pub realized_deltas: Vec<(AssetId, i128)>,
    /// Fee yang benar-benar dibayar per aset (raw units, selalu ≥ 0).
    pub fees_paid: Vec<(AssetId, u128)>,
}

/// Hasil rekonsiliasi (kontrak SPEC-CONTRACT): `net` tunggal dalam satuan raw numeraire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedPnl {
    pub net: i128,
    pub numeraire_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconError {
    /// Status receipt belum final → tidak ada PnL (AC-ECON-02).
    StatusNotFinal,
    /// Receipt tanpa delta DAN tanpa fee → data hilang, bukan nol (fail-closed).
    MissingData,
    /// Receipt multi-aset campur — `net: i128` tunggal tidak terdefinisi → fail-closed.
    MixedAssets,
    /// Status Reverted/Expired tetap mengklaim profit positif → ditolak (AC-ECON-02).
    ImpossibleProfit,
    /// Overflow/underflow aritmetika terdeteksi → fail-closed.
    Arithmetic(String),
}

impl fmt::Display for ReconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReconError::StatusNotFinal => {
                write!(
                    f,
                    "rekonsiliasi ditolak: status receipt belum final (Unknown) — AC-ECON-02"
                )
            }
            ReconError::MissingData => {
                write!(
                    f,
                    "receipt tidak lengkap: tanpa delta/fee — data tidak dapat dinilai"
                )
            }
            ReconError::MixedAssets => {
                write!(f, "rekonsiliasi ditolak: receipt campur aset tidak didukung skeleton (fail-closed)")
            }
            ReconError::ImpossibleProfit => {
                write!(f, "rekonsiliasi ditolak: status non-sukses tidak boleh menghasilkan profit positif (AC-ECON-02)")
            }
            ReconError::Arithmetic(s) => {
                write!(f, "rekonsiliasi ditolak: aritmetika overflow: {s}")
            }
        }
    }
}

impl std::error::Error for ReconError {}

/// Bandingkan identitas numeraire: chain + address_or_mint + decimals.
/// `symbol` sengaja diabaikan (label, bukan identitas aset).
fn chain_ref_eq(a: &ChainRef, b: &ChainRef) -> bool {
    a == b
}

fn asset_numeraire_eq(a: &AssetId, b: &AssetId) -> bool {
    chain_ref_eq(&a.chain, &b.chain)
        && a.address_or_mint == b.address_or_mint
        && a.decimals == b.decimals
}

/// Reconcile receipt → [`RealizedPnl`]. Fail-closed: status tidak final, aset campur,
/// atau aritmetika overflow menghasilkan `Err`; profit positif pada status non-sukses ditolak.
pub fn reconcile(r: &ReceiptModel) -> Result<RealizedPnl, ReconError> {
    // 1) Status gate (AC-ECON-02): Unknown TIDAK boleh menghasilkan PnL apa pun.
    if r.final_status == FinalStatus::Unknown {
        return Err(ReconError::StatusNotFinal);
    }

    // 1b) Gate kelengkapan data: tanpa delta DAN tanpa fee = data hilang, bukan nol.
    //     Fail-closed — net=0 untuk receipt kosong ambigu (bisa berarti benar-benar nol,
    //     atau data belum tersedia). Owner belum memutuskan; tolak dengan aman.
    if r.realized_deltas.is_empty() && r.fees_paid.is_empty() {
        return Err(ReconError::MissingData);
    }
    if r.submission_id.trim().is_empty() {
        return Err(ReconError::MissingData);
    }
    if r.realized_deltas
        .iter()
        .any(|(a, _)| a.address_or_mint.trim().is_empty())
        || r.fees_paid
            .iter()
            .any(|(a, _)| a.address_or_mint.trim().is_empty())
    {
        return Err(ReconError::MissingData);
    }

    // 2) Gate satu-numeraire: net adalah satu angka i128 → semua entri wajib aset sama.
    //    (Agregasi multi-aset memerlukan konversi nilai — butuh keputusan owner; fail-closed.)
    let mut anchor: Option<&AssetId> = None;
    for (asset, _delta) in &r.realized_deltas {
        match anchor {
            None => anchor = Some(asset),
            Some(a) => {
                if !asset_numeraire_eq(a, asset) {
                    return Err(ReconError::MixedAssets);
                }
            }
        }
    }
    for (asset, _fee) in &r.fees_paid {
        match anchor {
            None => anchor = Some(asset),
            Some(a) => {
                if !asset_numeraire_eq(a, asset) {
                    return Err(ReconError::MixedAssets);
                }
            }
        }
    }
    let numeraire_note = match anchor {
        Some(a) => format!(
            "numeraire={} decimals={} (raw units; receipt {})",
            a.address_or_mint, a.decimals, r.submission_id
        ),
        None => return Err(ReconError::MissingData),
    };

    // 3) Aritmetika checked (§16.2): overflow → Err, bukan saturate.
    let mut deltas_sum: i128 = 0;
    for (_asset, d) in &r.realized_deltas {
        deltas_sum = deltas_sum
            .checked_add(*d)
            .ok_or_else(|| ReconError::Arithmetic("sum realized_deltas overflow".to_string()))?;
    }
    let mut fees_sum: u128 = 0;
    for (_asset, f) in &r.fees_paid {
        fees_sum = fees_sum
            .checked_add(*f)
            .ok_or_else(|| ReconError::Arithmetic("sum fees_paid overflow".to_string()))?;
    }
    let fees_i128 = i128::try_from(fees_sum)
        .map_err(|_| ReconError::Arithmetic("fees_paid melebihi i128".to_string()))?;
    let raw_net = deltas_sum
        .checked_sub(fees_i128)
        .ok_or_else(|| ReconError::Arithmetic("net overflow".to_string()))?;

    // 4) Status-final PnL (AC-ECON-02).
    match r.final_status {
        FinalStatus::Included => Ok(RealizedPnl {
            net: raw_net,
            numeraire_note,
        }),
        FinalStatus::Reverted | FinalStatus::Expired => {
            // net = (−sum fees) + delta aktual; profit positif TIDAK sah → fail-closed.
            if raw_net > 0 {
                Err(ReconError::ImpossibleProfit)
            } else {
                Ok(RealizedPnl {
                    net: raw_net,
                    numeraire_note,
                })
            }
        }
        FinalStatus::Unknown => Err(ReconError::StatusNotFinal), // eksplisit; sudah di-gate di atas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_asset() -> AssetId {
        AssetId {
            chain: ChainRef::Evm(flh_domain::ChainId(31_337)), // LABEL FIXTURE, bukan chain target
            address_or_mint: "fixture-usdc".to_string(),
            symbol: "USDC-F".to_string(),
            decimals: 6,
        }
    }

    fn receipt(
        status: FinalStatus,
        deltas: Vec<(AssetId, i128)>,
        fees: Vec<(AssetId, u128)>,
    ) -> ReceiptModel {
        ReceiptModel {
            submission_id: "mock-0001-test".to_string(),
            final_status: status,
            realized_deltas: deltas,
            fees_paid: fees,
        }
    }

    #[test]
    fn included_profit_is_deltas_minus_fees() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Included,
            vec![(a.clone(), 5_000)],
            vec![(a, 200)],
        );
        let pnl = reconcile(&r).expect("included harus Ok");
        assert_eq!(pnl.net, 4_800);
        assert!(pnl.numeraire_note.contains("fixture-usdc"));
    }

    #[test]
    fn empty_deltas_and_fees_is_missing_data_not_zero() {
        // Receipt tanpa delta DAN tanpa fee = data hilang, bukan nol (fail-closed).
        let r = receipt(FinalStatus::Included, vec![], vec![]);
        assert_eq!(reconcile(&r), Err(ReconError::MissingData));
    }

    #[test]
    fn fees_only_single_asset_stays_ok_negative() {
        // Biaya gas-only: deltas kosong, fee ada, satu aset → net negatif tetap sah.
        let a = fixture_asset();
        let r = receipt(FinalStatus::Included, vec![], vec![(a, 300)]);
        let pnl = reconcile(&r).expect("fees-only harus Ok");
        assert_eq!(pnl.net, -300);
    }

    #[test]
    fn reverted_never_yields_profit() {
        let a = fixture_asset();
        // Revert: delta kosong (dana kembali), fee gas tetap terpakai → net negatif.
        let r = receipt(FinalStatus::Reverted, vec![], vec![(a.clone(), 300)]);
        let pnl = reconcile(&r).expect("reverted dengan fee → net ≤ 0");
        assert!(pnl.net <= 0);
        assert_eq!(pnl.net, -300);

        // Revert dengan delta kecil positif tapi lebih kecil dari fee → masih ≤ 0.
        let r2 = receipt(
            FinalStatus::Reverted,
            vec![(a.clone(), 100)],
            vec![(a, 500)],
        );
        let pnl2 = reconcile(&r2).expect("reverted net negatif");
        assert_eq!(pnl2.net, -400);
    }

    #[test]
    fn reverted_claiming_positive_profit_is_rejected_fail_closed() {
        let a = fixture_asset();
        // Receipt "berbohong": Reverted tapi delta profit — AC-ECON-02 melarang profit positif.
        let r = receipt(
            FinalStatus::Reverted,
            vec![(a.clone(), 1_000)],
            vec![(a, 100)],
        );
        assert_eq!(reconcile(&r), Err(ReconError::ImpossibleProfit));
    }

    #[test]
    fn expired_same_rule_as_reverted() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Expired,
            vec![(a.clone(), 50)],
            vec![(a.clone(), 300)],
        );
        let pnl = reconcile(&r).expect("expired net negatif");
        assert_eq!(pnl.net, -250);

        let r2 = receipt(
            FinalStatus::Expired,
            vec![(a.clone(), 900)],
            vec![(a.clone(), 10)],
        );
        assert_eq!(reconcile(&r2), Err(ReconError::ImpossibleProfit));
    }

    #[test]
    fn unknown_is_error_even_with_positive_deltas() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Unknown,
            vec![(a.clone(), 999_999)],
            vec![(a, 1)],
        );
        assert_eq!(reconcile(&r), Err(ReconError::StatusNotFinal));
    }

    #[test]
    fn mixed_assets_fail_closed() {
        let a = fixture_asset();
        let b = AssetId {
            chain: a.chain,
            address_or_mint: "fixture-weth".to_string(),
            symbol: "WETH-F".to_string(),
            decimals: 18,
        };
        let r = receipt(
            FinalStatus::Included,
            vec![(a, 5_000)],
            vec![(b, 300)], // fee pada aset berbeda → net i128 tidak terdefinisi
        );
        assert_eq!(reconcile(&r), Err(ReconError::MixedAssets));
    }

    #[test]
    fn break_even_and_included_loss() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Included,
            vec![(a.clone(), 500)],
            vec![(a.clone(), 500)],
        );
        assert_eq!(reconcile(&r).expect("break-even Ok").net, 0);
        let r2 = receipt(
            FinalStatus::Included,
            vec![(a.clone(), 100)],
            vec![(a, 300)],
        );
        assert_eq!(reconcile(&r2).expect("included loss Ok").net, -200);
    }

    #[test]
    fn same_asset_multi_entry_aggregates() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Included,
            vec![(a.clone(), 100), (a.clone(), 250)],
            vec![(a.clone(), 50), (a, 50)],
        );
        assert_eq!(reconcile(&r).expect("agregasi Ok").net, 250);
    }

    #[test]
    fn decimals_or_chain_mismatch_is_mixed_assets() {
        let a = fixture_asset();
        let diff_dec = AssetId {
            decimals: 18,
            ..a.clone()
        };
        let r = receipt(
            FinalStatus::Included,
            vec![(a.clone(), 100)],
            vec![(diff_dec, 10)],
        );
        assert_eq!(reconcile(&r), Err(ReconError::MixedAssets));
        let diff_chain = AssetId {
            chain: ChainRef::Evm(flh_domain::ChainId(999)),
            ..a.clone()
        };
        let r2 = receipt(
            FinalStatus::Included,
            vec![(a, 100)],
            vec![(diff_chain, 10)],
        );
        assert_eq!(reconcile(&r2), Err(ReconError::MixedAssets));
    }

    #[test]
    fn symbol_difference_same_identity_is_accepted() {
        // Identitas numeraire = chain+address+decimals; symbol hanya label.
        let a = fixture_asset();
        let renamed = AssetId {
            symbol: "RENAMED-F".to_string(),
            ..a.clone()
        };
        let r = receipt(
            FinalStatus::Included,
            vec![(renamed, 1_000)],
            vec![(a, 100)],
        );
        assert_eq!(reconcile(&r).expect("symbol beda tetap satu aset").net, 900);
    }

    #[test]
    fn fees_above_i128_max_is_arithmetic_error() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Included,
            vec![(a.clone(), 1)],
            vec![(a, u128::MAX)],
        );
        assert!(matches!(reconcile(&r), Err(ReconError::Arithmetic(_))));
    }

    #[test]
    fn overflow_fails_closed_with_arithmetic_error() {
        let a = fixture_asset();
        let r = receipt(
            FinalStatus::Included,
            vec![(a.clone(), i128::MAX), (a, 1)],
            vec![],
        );
        assert!(matches!(reconcile(&r), Err(ReconError::Arithmetic(_))));
    }
}
