//! Rumus net profit konservatif §4.1 ([`conservative_net_profit`]) dan error-nya.
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §4.1 (rumus kelayakan kandidat), FR-06 (fail-closed), §16.2.3 (invariant fail-closed);
//! kontrak SPEC-CONTRACT.md (`CostBreakdown`, `NetProfitError`, `conservative_net_profit`).
//!
//! Semantik (fail-closed):
//! - Setiap field biaya `None` = biaya tidak diketahui → `Err(UnknownCost)` → kandidat
//!   WAJIB ditolak. Tidak ada default optimistis (§12.4).
//! - Semua `Amount` wajib memakai decimals yang sama dengan `numeraire.decimals`;
//!   mismatch = kesalahan satuan → `Err(Arithmetic)`.
//! - Overflow saat menjumlahkan biaya → `Err(Arithmetic)`.
//! - Underflow saat mengurangkan (total biaya > nilai akhir) → `Err(Arithmetic)`:
//!   kandidat TIDAK menguntungkan dan wajib di-REJECT di atas; kehilangan tidak bisa
//!   direpresentasikan dengan `Amount` unsigned, jadi ini sengaja fail-closed.

use std::fmt;

use crate::amount::Amount;
use crate::ids::AssetId;

/// Rincian biaya kandidat pada SATU numeraire eksplisit (§4.1). Setiap `None` =
/// tidak diketahui = reject (FR-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostBreakdown {
    /// Nilai hasil akhir yang dapat direalisasikan.
    pub final_value: Option<Amount>,
    /// Nilai pokok flash loan yang wajib dikembalikan.
    pub principal: Option<Amount>,
    /// Premium/fee flash loan aktual (bukan angka hard-coded — §12.4).
    pub flash_premium: Option<Amount>,
    /// Fee swap/protokol pada seluruh langkah.
    pub swap_fees: Option<Amount>,
    /// Gas EVM atau base/priority fee Solana.
    pub gas_or_compute: Option<Amount>,
    /// Tip/bid/relay/builder atau biaya inclusion bila digunakan.
    pub inclusion_costs: Option<Amount>,
    /// Slippage, price impact, dan buffer pembulatan.
    pub slippage_buffer: Option<Amount>,
    /// Biaya percobaan gagal/ulang yang dialokasikan.
    pub failure_cost_allowance: Option<Amount>,
    /// Biaya operasional yang ditagihkan ke strategi.
    pub op_costs: Option<Amount>,
    /// Risk buffer.
    pub risk_buffer: Option<Amount>,
    /// Aset pembilang (numeraire) eksplisit; semua Amount di atas wajib satu decimals dengannya.
    pub numeraire: AssetId,
}

/// Error rumus net profit (manual enum + Display + std::error::Error; tanpa panic).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetProfitError {
    /// Field biaya tidak diketahui (`None`) → fail-closed: reject kandidat (FR-06).
    UnknownCost(&'static str),
    /// Kesalahan aritmetika/satuan (mismatch decimals, overflow, atau underflow).
    Arithmetic(String),
}

impl fmt::Display for NetProfitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetProfitError::UnknownCost(field) => {
                write!(
                    f,
                    "unknown cost `{}` (fail-closed: reject candidate)",
                    field
                )
            }
            NetProfitError::Arithmetic(msg) => {
                write!(
                    f,
                    "arithmetic error: {} (fail-closed: reject candidate)",
                    msg
                )
            }
        }
    }
}

impl std::error::Error for NetProfitError {}

/// Rumus §4.1:
/// `NetProfitConservative = final_value - (principal + flash_premium + swap_fees +
/// gas_or_compute + inclusion_costs + slippage_buffer + failure_cost_allowance +
/// op_costs + risk_buffer)`.
///
/// Aritmetika seluruhnya checked ([`Amount::checked_add`] / [`Amount::checked_sub`]);
/// tidak ada pembulatan tambahan di sini karena input sudah integer — pembulatan
/// konservatif (ceil biaya, floor sisa) dilakukan pada titik konversi/kontrak
/// ([`Amount::ceil_div`] / [`Amount::floor_div`]).
pub fn conservative_net_profit(c: &CostBreakdown) -> Result<Amount, NetProfitError> {
    let num_dec = c.numeraire.decimals;

    let final_value = require(c.final_value, "final_value", num_dec)?;
    let principal = require(c.principal, "principal", num_dec)?;
    let flash_premium = require(c.flash_premium, "flash_premium", num_dec)?;
    let swap_fees = require(c.swap_fees, "swap_fees", num_dec)?;
    let gas_or_compute = require(c.gas_or_compute, "gas_or_compute", num_dec)?;
    let inclusion_costs = require(c.inclusion_costs, "inclusion_costs", num_dec)?;
    let slippage_buffer = require(c.slippage_buffer, "slippage_buffer", num_dec)?;
    let failure_cost_allowance =
        require(c.failure_cost_allowance, "failure_cost_allowance", num_dec)?;
    let op_costs = require(c.op_costs, "op_costs", num_dec)?;
    let risk_buffer = require(c.risk_buffer, "risk_buffer", num_dec)?;

    let parts = [
        flash_premium,
        swap_fees,
        gas_or_compute,
        inclusion_costs,
        slippage_buffer,
        failure_cost_allowance,
        op_costs,
        risk_buffer,
    ];
    let mut total_costs = principal;
    for part in parts {
        total_costs = total_costs.checked_add(&part).ok_or_else(|| {
            NetProfitError::Arithmetic("overflow menjumlahkan total biaya (§4.1)".to_string())
        })?;
    }

    // Underflow = total biaya melebihi nilai akhir → kandidat tidak menguntungkan;
    // sengaja Err (bukan 0) agar penelepon REJECT dengan alasan eksplisit (fail-closed).
    final_value.checked_sub(&total_costs).ok_or_else(|| {
        NetProfitError::Arithmetic(
            "underflow: total biaya melebihi final_value; kandidat tidak menguntungkan (wajib REJECT)"
                .to_string(),
        )
    })
}

/// Ambil field biaya: `None` → UnknownCost; decimals ≠ numeraire → Arithmetic (fail-closed).
fn require(
    value: Option<Amount>,
    field: &'static str,
    numeraire_decimals: u8,
) -> Result<Amount, NetProfitError> {
    let amount = value.ok_or(NetProfitError::UnknownCost(field))?;
    if amount.decimals() != numeraire_decimals {
        return Err(NetProfitError::Arithmetic(format!(
            "decimals mismatch pada `{}`: {} vs numeraire {}",
            field,
            amount.decimals(),
            numeraire_decimals
        )));
    }
    Ok(amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ChainId, ChainRef};

    fn numeraire(dec: u8) -> AssetId {
        AssetId {
            chain: ChainRef::Evm(ChainId(1)),
            address_or_mint: "0xTEST-NUMERAIRE-FIXTURE".to_string(),
            symbol: "TESTNUM".to_string(),
            decimals: dec,
        }
    }

    /// Urutan parts: [principal, flash_premium, swap_fees, gas_or_compute,
    /// inclusion_costs, slippage_buffer, failure_cost_allowance, op_costs, risk_buffer].
    fn breakdown(final_value: Option<u128>, parts: [Option<u128>; 9], dec: u8) -> CostBreakdown {
        let mk = |v: Option<u128>| v.map(|raw| Amount::new(raw, dec));
        CostBreakdown {
            final_value: final_value.map(|raw| Amount::new(raw, dec)),
            principal: mk(parts[0]),
            flash_premium: mk(parts[1]),
            swap_fees: mk(parts[2]),
            gas_or_compute: mk(parts[3]),
            inclusion_costs: mk(parts[4]),
            slippage_buffer: mk(parts[5]),
            failure_cost_allowance: mk(parts[6]),
            op_costs: mk(parts[7]),
            risk_buffer: mk(parts[8]),
            numeraire: numeraire(dec),
        }
    }

    #[test]
    fn happy_path_all_some() {
        // 1000 - (900+5+3+2+1+1+1+1+1) = 85
        let bd = breakdown(
            Some(1_000),
            [
                Some(900),
                Some(5),
                Some(3),
                Some(2),
                Some(1),
                Some(1),
                Some(1),
                Some(1),
                Some(1),
            ],
            6,
        );
        assert_eq!(conservative_net_profit(&bd), Ok(Amount::new(85, 6)));
    }

    #[test]
    fn zero_costs_leaves_final_value() {
        let bd = breakdown(Some(777), [Some(0); 9], 6);
        assert_eq!(conservative_net_profit(&bd), Ok(Amount::new(777, 6)));
    }

    #[test]
    fn any_none_is_unknown_cost_fail_closed() {
        let names = [
            "final_value",
            "principal",
            "flash_premium",
            "swap_fees",
            "gas_or_compute",
            "inclusion_costs",
            "slippage_buffer",
            "failure_cost_allowance",
            "op_costs",
            "risk_buffer",
        ];
        for idx in 0..names.len() {
            let mut parts: [Option<u128>; 9] = [Some(1); 9];
            let final_value = if idx == 0 { None } else { Some(10_000) };
            if idx > 0 {
                parts[idx - 1] = None;
            }
            let res = conservative_net_profit(&breakdown(final_value, parts, 6));
            assert_eq!(
                res,
                Err(NetProfitError::UnknownCost(names[idx])),
                "field ke-{}",
                idx
            );
        }
    }

    #[test]
    fn decimals_mismatch_is_arithmetic_error() {
        let mut bd = breakdown(Some(1_000), [Some(1); 9], 6);
        bd.principal = Some(Amount::new(5, 18)); // satuan salah
        match conservative_net_profit(&bd) {
            Err(NetProfitError::Arithmetic(msg)) => {
                assert!(msg.contains("decimals mismatch"), "{}", msg)
            }
            other => panic!("harusnya Arithmetic, dapat {:?}", other),
        }
    }

    #[test]
    fn cost_sum_overflow_is_arithmetic_error() {
        let bd = breakdown(
            Some(1_000),
            [
                Some(u128::MAX),
                Some(1),
                Some(0),
                Some(0),
                Some(0),
                Some(0),
                Some(0),
                Some(0),
                Some(0),
            ],
            6,
        );
        match conservative_net_profit(&bd) {
            Err(NetProfitError::Arithmetic(msg)) => assert!(msg.contains("overflow"), "{}", msg),
            other => panic!("harusnya Arithmetic, dapat {:?}", other),
        }
    }

    #[test]
    fn subtraction_underflow_is_arithmetic_error() {
        // total biaya 150 > final_value 100 → bukan profit, fail-closed Err
        let bd = breakdown(
            Some(100),
            [
                Some(100),
                Some(10),
                Some(10),
                Some(10),
                Some(10),
                Some(5),
                Some(3),
                Some(1),
                Some(1),
            ],
            6,
        );
        match conservative_net_profit(&bd) {
            Err(NetProfitError::Arithmetic(msg)) => assert!(msg.contains("underflow"), "{}", msg),
            other => panic!("harusnya Arithmetic, dapat {:?}", other),
        }
    }

    #[test]
    fn error_display_mentions_fail_closed() {
        let e = NetProfitError::UnknownCost("gas_or_compute");
        assert!(e.to_string().contains("fail-closed"));
        assert!(e.to_string().contains("gas_or_compute"));
    }
}
