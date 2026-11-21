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
    match (a, b) {
        (ChainRef::Evm(x), ChainRef::Evm(y)) => x.0 == y.0,
        (ChainRef::Solana(x), ChainRef::Solana(y)) => {
            std::mem::discriminant(x) == std::mem::discriminant(y)
        }
        _ => false,
    }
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
        None => format!(
            "receipt kosong: tanpa delta/fee tercatat; net=0 (receipt {})",
            r.submission_id
        ),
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
    fn included_with_zero_activity_is_zero_not_positive() {
        let r = receipt(FinalStatus::Included, vec![], vec![]);
        let pnl = reconcile(&r).expect("receipt kosong included → net 0");
        assert_eq!(pnl.net, 0);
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
