//! Tipe uang fixed-point [`Amount`] — satu-satunya representasi nilai finansial di
//! Flash Loan Hunter.
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §4.1 (rumus konservatif), §17.3 (uji fixed-point/overflow/rounding); kontrak
//! SPEC-CONTRACT.md aturan keras 5.
//!
//! Aturan:
//! - Representasi internal `raw: u128` + `decimals: u8` (fixed-point; TIDAK ADA f32/f64).
//! - HANYA operasi checked ([`Amount::checked_add`], [`Amount::checked_sub`],
//!   [`Amount::ceil_div`], [`Amount::floor_div`]); tidak ada aritmetika yang bisa
//!   panic atau membungkam overflow diam-diam (operator `+`/`-` sengaja tidak diimpl).
//! - Pembulatan konservatif: biaya/fee → `ceil_div` (KE ATAS), sisa output/profit →
//!   `floor_div` (KE BAWAH).
//! - Mismatch `decimals` pada operasi biner → `None` (fail-closed), bukan konversi diam-diam.

/// Nilai uang fixed-point: `raw` unit terkecil pada `decimals` tempat desimal.
///
/// Field dibuat privat agar seluruh aritmetika melewati operasi checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amount {
    raw: u128,
    decimals: u8,
}

impl Amount {
    /// Membuat `Amount` dari nilai mentah dan jumlah tempat desimal.
    pub const fn new(raw: u128, decimals: u8) -> Self {
        Amount { raw, decimals }
    }

    /// Nilai mentah (unit terkecil).
    pub fn raw(&self) -> u128 {
        self.raw
    }

    /// Jumlah tempat desimal.
    pub fn decimals(&self) -> u8 {
        self.decimals
    }

    /// Penjumlahan checked; `None` bila overflow ATAU `decimals` kedua nilai tidak sama.
    pub fn checked_add(&self, other: &Amount) -> Option<Amount> {
        if self.decimals != other.decimals {
            return None;
        }
        self.raw.checked_add(other.raw).map(|raw| Amount {
            raw,
            decimals: self.decimals,
        })
    }

    /// Pengurangan checked; `None` bila underflow ATAU `decimals` kedua nilai tidak sama.
    pub fn checked_sub(&self, other: &Amount) -> Option<Amount> {
        if self.decimals != other.decimals {
            return None;
        }
        self.raw.checked_sub(other.raw).map(|raw| Amount {
            raw,
            decimals: self.decimals,
        })
    }

    /// Pembagian dengan pembulatan KE ATAS (ceil) — untuk biaya/fee (konservatif:
    /// biaya tidak boleh lebih kecil dari nilai sebenarnya). `None` bila `d == 0`.
    pub fn ceil_div(&self, d: u128) -> Option<Amount> {
        if d == 0 {
            return None;
        }
        let q = self.raw / d;
        let r = self.raw % d;
        let raw = if r == 0 { q } else { q.checked_add(1)? };
        Some(Amount {
            raw,
            decimals: self.decimals,
        })
    }

    /// Pembagian dengan pembulatan KE BAWAH (floor) — untuk sisa output/profit
    /// (konservatif: keuntungan tidak boleh dilebih-lebihkan). `None` bila `d == 0`.
    pub fn floor_div(&self, d: u128) -> Option<Amount> {
        let raw = self.raw.checked_div(d)?;
        Some(Amount {
            raw,
            decimals: self.decimals,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: u128 = u128::MAX;

    #[test]
    fn accessors_carry_fields() {
        let a = Amount::new(123, 6);
        assert_eq!(a.raw(), 123);
        assert_eq!(a.decimals(), 6);
        assert_eq!(Amount::new(0, 18).raw(), 0);
    }

    #[test]
    fn checked_add_ok_and_overflow_none() {
        let near_max = Amount::new(MAX - 1, 18);
        assert_eq!(
            near_max.checked_add(&Amount::new(1, 18)),
            Some(Amount::new(MAX, 18))
        );
        // overflow → None (tidak ada panic, tidak ada wrap diam-diam)
        assert_eq!(near_max.checked_add(&Amount::new(2, 18)), None);
    }

    #[test]
    fn checked_add_decimals_mismatch_none() {
        // fail-closed: 1 unit 6-desimal ≠ 1 unit 18-desimal
        assert_eq!(Amount::new(1, 6).checked_add(&Amount::new(1, 18)), None);
    }

    #[test]
    fn checked_sub_ok_underflow_and_mismatch_none() {
        let a = Amount::new(5, 6);
        assert_eq!(a.checked_sub(&Amount::new(3, 6)), Some(Amount::new(2, 6)));
        // underflow → None
        assert_eq!(Amount::new(3, 6).checked_sub(&a), None);
        // mismatch decimals → None
        assert_eq!(Amount::new(3, 6).checked_sub(&Amount::new(3, 18)), None);
    }

    #[test]
    fn ceil_vs_floor_conservative() {
        let v = Amount::new(10, 6);
        // konservatif: biaya → ceil (3 ≥ 2.5), sisa/profit → floor (2 ≤ 2.5)
        assert_eq!(v.ceil_div(4).map(|a| a.raw()), Some(3));
        assert_eq!(v.floor_div(4).map(|a| a.raw()), Some(2));
        // pembagian eksak: ceil == floor
        assert_eq!(Amount::new(8, 6).ceil_div(4).map(|a| a.raw()), Some(2));
        assert_eq!(Amount::new(8, 6).floor_div(4).map(|a| a.raw()), Some(2));
        // div-by-zero → None (fail-closed)
        assert_eq!(v.ceil_div(0), None);
        assert_eq!(v.floor_div(0), None);
        // ceil pada batas atas tidak overflow
        assert_eq!(Amount::new(MAX, 6).ceil_div(1).map(|a| a.raw()), Some(MAX));
        // decimals dipertahankan
        assert_eq!(v.ceil_div(4).map(|a| a.decimals()), Some(6));
        assert_eq!(v.floor_div(4).map(|a| a.decimals()), Some(6));
    }

    #[test]
    fn zero_dividend_divides_to_zero() {
        assert_eq!(Amount::new(0, 6).ceil_div(7).map(|a| a.raw()), Some(0));
        assert_eq!(Amount::new(0, 6).floor_div(7).map(|a| a.raw()), Some(0));
    }
}
