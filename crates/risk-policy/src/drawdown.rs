//! # flh-risk-policy::drawdown — pantau drawdown peak-to-trough (port QNA)
//!
//! Provenance: port/adaptasi dari `DrawdownMonitor` QNA —
//! `C:\qna_main\quant_nanggroe\engine\risk\drawdown.py` (MIT License,
//! Copyright (c) 2024-2026 Quant-Nanggroe-AI Contributors; terakhir diubah
//! commit `01ef6254f9f03dbe3a4036037fa21c206acd21f2`, 2026-12-12; file bersih
//! dari modifikasi lokal pada HEAD `322bf4fea822eee2b190e90c2fc1cc64b1353268`
//! saat port ini dibuat, 2026-12-14). Repo yang sama-sama milik Dhaher Labs;
//! pencatatan sumber ini memenuhi syarat atribusi MIT.
//!
//! Semantik yang dipertahankan dari sumber QNA:
//! - lacak peak equity, current drawdown, max drawdown terobservasi, durasi
//!   (`bars_since_peak`), dan breach saat drawdown >= limit;
//! - equity tak terukur (None/nol) = breach fail-closed dan TIDAK meracuni
//!   peak yang sudah tercatat; equity valid berikutnya membersihkan flag
//!   `invalid_equity` tetapi peak lama tetap berlaku;
//! - `snapshot`/`restore` agar restart tidak melupakan peak: snapshot rusak
//!   (tanpa peak positif yang dapat direkonstruksi) me-latch `invalid_state`
//!   permanen — monitor tetap breached selamanya, bukan mulai dari nol.
//!
//! Adaptasi wajib invariant FLH (perbedaan disengaja dari sumber):
//! - float/pandas → [`Amount`] u128 fixed-point; drawdown dihitung dalam bps
//!   integer (`ceil` untuk deteksi breach: drawdown tidak pernah diremehkan);
//! - cap konstitusional 10% QNA (`MAX_DRAWDOWN_PCT`) TIDAK dibawa: angka ambang
//!   adalah keputusan owner (blueprint §12.4/§13), jadi limit wajib diberikan
//!   pemanggil sebagai `max_dd_bps` dalam rentang `1..=10000`. Nilai awal
//!   `1000` bps (10%, mengikuti preseden QNA) diratifikasi owner 2026-12-14
//!   dan BISA DIEDIT di config (`policy.max_drawdown_bps` di live.conf executor;
//!   contoh di `config/flh.example.toml`); default kode tetap `None` =
//!   preflight menolak start. Penegakan nilai terhadap equity aktual menunggu
//!   sumber equity (H-02);
//! - tidak ada re-baseline sentinel (nilai default 1_000_000 QNA): update valid
//!   pertama menetapkan peak;
//! - mismatch `decimals` antar-update diperlakukan sebagai equity tak terukur
//!   (fail-closed, tanpa konversi diam-diam);
//! - CVaR, risk-of-ruin, dan estimasi recovery-time TIDAK diport: statistik
//!   float tanpa konsumen di FLH saat ini.
//!
//! Modul ini komponen mandiri: belum di-wire ke [`super::RiskGate`]. Integrasi
//! (sumber equity + nilai limit) menunggu keputusan owner tercatat.

#![forbid(unsafe_code)]

use flh_domain::Amount;

/// Hasil satu update monitor (padanan `DrawdownInfo` QNA, versi bps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawdownInfo {
    /// Drawdown saat ini dalam bps (`10000` = 100%).
    pub current_drawdown_bps: u32,
    /// Drawdown terbesar yang pernah terobservasi (bps).
    pub max_drawdown_bps: u32,
    /// Jumlah update sejak peak terakhir.
    pub bars_since_peak: u64,
    /// `true` bila limit terlampaui atau state tidak terukur/rusak.
    pub is_breached: bool,
    /// Rasio equity/peak dalam bps (padanan `recovery_factor` QNA; 0 bila tak terukur).
    pub recovery_bps: u32,
}

/// Snapshot persistable monitor (padanan `snapshot()`/`restore()` QNA).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawdownSnapshot {
    pub peak: Option<Amount>,
    pub current: Option<Amount>,
    pub max_drawdown_bps_observed: u32,
    pub bars_since_peak: u64,
    pub invalid_equity: bool,
    pub invalid_state: bool,
}

/// Pantau drawdown dari peak equity; breach berfungsi sebagai veto fail-closed.
#[derive(Clone, Debug)]
pub struct DrawdownMonitor {
    max_dd_bps: u32,
    peak: Option<Amount>,
    current: Option<Amount>,
    bars_since_peak: u64,
    max_dd_bps_observed: u32,
    invalid_equity: bool,
    invalid_state: bool,
}

/// Drawdown bps = ceil((peak-current)*10000/peak); `None` bila overflow.
fn dd_bps(peak: Amount, current: Amount) -> Option<u32> {
    if current.raw() >= peak.raw() {
        return Some(0);
    }
    let diff = peak.checked_sub(&current)?.raw();
    let num = diff.checked_mul(10_000)?;
    let q = num / peak.raw();
    let r = num % peak.raw();
    let bps = if r == 0 { q } else { q.checked_add(1)? };
    Some(u32::try_from(bps).unwrap_or(10_000).min(10_000))
}

impl DrawdownMonitor {
    /// Monitor baru dengan limit dari operator. `None` bila `max_dd_bps`
    /// di luar `1..=10000` (konfigurasi tak valid = pemanggil wajib fail-closed).
    pub fn new(max_dd_bps: u32) -> Option<Self> {
        if !(1..=10_000).contains(&max_dd_bps) {
            return None;
        }
        Some(Self {
            max_dd_bps,
            peak: None,
            current: None,
            bars_since_peak: 0,
            max_dd_bps_observed: 0,
            invalid_equity: false,
            invalid_state: false,
        })
    }

    /// Limit drawdown (bps) yang diberikan operator.
    pub fn max_drawdown_bps(&self) -> u32 {
        self.max_dd_bps
    }

    /// Drawdown saat ini (bps). State tak terukur/rusak melaporkan limit
    /// (breached), sebelum update valid pertama melaporkan 0.
    pub fn current_drawdown_bps(&self) -> u32 {
        if self.invalid_state || self.invalid_equity {
            return self.max_dd_bps;
        }
        match (self.peak, self.current) {
            (Some(p), Some(c)) => dd_bps(p, c).unwrap_or(self.max_dd_bps),
            _ => 0,
        }
    }

    /// Drawdown terbesar yang pernah terobservasi (bps).
    pub fn max_drawdown_bps_observed(&self) -> u32 {
        self.max_dd_bps_observed
    }

    /// `true` bila drawdown saat ini >= limit, atau state tak terukur/rusak.
    pub fn is_breached(&self) -> bool {
        if self.invalid_state || self.invalid_equity {
            return true;
        }
        self.current_drawdown_bps() >= self.max_dd_bps
    }

    fn breached_info(&mut self) -> DrawdownInfo {
        self.max_dd_bps_observed = self.max_dd_bps_observed.max(self.max_dd_bps);
        DrawdownInfo {
            current_drawdown_bps: self.max_dd_bps,
            max_drawdown_bps: self.max_dd_bps_observed,
            bars_since_peak: self.bars_since_peak,
            is_breached: true,
            recovery_bps: 0,
        }
    }

    /// Update dengan equity terbaru. `None` (tak terukur), nol, atau decimals
    /// berbeda dari peak tercatat = jalur invalid fail-closed: peak tidak
    /// berubah, breach dilaporkan. Nilai valid membersihkan `invalid_equity`.
    pub fn update(&mut self, equity: Option<Amount>) -> DrawdownInfo {
        let equity = match equity {
            Some(e) if e.raw() > 0 => e,
            _ => {
                self.invalid_equity = true;
                self.bars_since_peak = self.bars_since_peak.saturating_add(1);
                return self.breached_info();
            }
        };
        if let Some(p) = self.peak {
            if p.decimals() != equity.decimals() {
                self.invalid_equity = true;
                self.bars_since_peak = self.bars_since_peak.saturating_add(1);
                return self.breached_info();
            }
        }
        self.invalid_equity = false;
        self.current = Some(equity);
        match self.peak {
            None => {
                self.peak = Some(equity);
                self.bars_since_peak = 0;
            }
            Some(p) if equity.raw() > p.raw() => {
                self.peak = Some(equity);
                self.bars_since_peak = 0;
            }
            Some(_) => {
                self.bars_since_peak = self.bars_since_peak.saturating_add(1);
            }
        }
        let p = self.peak.unwrap_or(equity);
        let c = equity;
        let dd = dd_bps(p, c).unwrap_or(self.max_dd_bps);
        if dd > self.max_dd_bps_observed {
            self.max_dd_bps_observed = dd;
        }
        // Informasional saja; overflow -> 0 (konservatif), gate memakai dd/breach.
        let recovery_bps = c
            .raw()
            .checked_mul(10_000)
            .map(|n| u32::try_from(n / p.raw()).unwrap_or(10_000))
            .unwrap_or(0);
        DrawdownInfo {
            current_drawdown_bps: dd,
            max_drawdown_bps: self.max_dd_bps_observed,
            bars_since_peak: self.bars_since_peak,
            is_breached: self.is_breached(),
            recovery_bps: recovery_bps.min(10_000),
        }
    }

    /// Snapshot state untuk persistensi lintas restart.
    pub fn snapshot(&self) -> DrawdownSnapshot {
        DrawdownSnapshot {
            peak: self.peak,
            current: self.current,
            max_drawdown_bps_observed: self.max_dd_bps_observed,
            bars_since_peak: self.bars_since_peak,
            invalid_equity: self.invalid_equity,
            invalid_state: self.invalid_state,
        }
    }

    /// Pulihkan snapshot. `None` = akun baru (false, state utuh). Snapshot
    /// dengan peak tak valid me-latch `invalid_state` permanen (false);
    /// peak hasil restore adalah peak asli sehingga update berikutnya tidak
    /// me-reset pengukuran.
    pub fn restore(&mut self, snap: Option<&DrawdownSnapshot>) -> bool {
        let Some(snap) = snap else { return false };
        let peak = match snap.peak {
            Some(p) if p.raw() > 0 => p,
            _ => {
                self.invalid_state = true;
                return false;
            }
        };
        self.peak = Some(peak);
        let current_valid =
            matches!(snap.current, Some(c) if c.raw() > 0 && c.decimals() == peak.decimals());
        self.current = Some(match snap.current {
            Some(c) if current_valid => c,
            _ => peak,
        });
        self.invalid_equity = snap.invalid_equity || !current_valid;
        self.invalid_state = self.invalid_state || snap.invalid_state;
        self.bars_since_peak = snap.bars_since_peak;
        self.max_dd_bps_observed = self
            .max_dd_bps_observed
            .max(snap.max_drawdown_bps_observed.min(10_000))
            .max(self.current_drawdown_bps());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amt(raw: u128) -> Amount {
        Amount::new(raw, 6)
    }

    #[test]
    fn new_rejects_zero_and_over_full_drawdown() {
        assert!(DrawdownMonitor::new(0).is_none());
        assert!(DrawdownMonitor::new(10_001).is_none());
        assert!(DrawdownMonitor::new(1).is_some());
        assert!(DrawdownMonitor::new(10_000).is_some());
    }

    #[test]
    fn first_update_baselines_and_peak_tracks() {
        let mut m = DrawdownMonitor::new(1_000).expect("valid");
        let info = m.update(Some(amt(1_000_000)));
        assert_eq!(info.current_drawdown_bps, 0);
        assert!(!info.is_breached);
        let info = m.update(Some(amt(1_100_000)));
        assert_eq!(info.current_drawdown_bps, 0);
        assert_eq!(info.bars_since_peak, 0);
        // 990_000 dari peak 1_100_000 = tepat 10% = 1000 bps -> breached (>=).
        let info = m.update(Some(amt(990_000)));
        assert_eq!(info.current_drawdown_bps, 1_000);
        assert!(info.is_breached);
        assert_eq!(info.bars_since_peak, 1);
    }

    #[test]
    fn max_observed_persists_after_recovery() {
        let mut m = DrawdownMonitor::new(5_000).expect("valid");
        m.update(Some(amt(1_000_000)));
        let bad = m.update(Some(amt(500_000)));
        assert!(bad.is_breached);
        assert_eq!(bad.max_drawdown_bps, 5_000);
        let ok = m.update(Some(amt(1_000_000)));
        assert!(!ok.is_breached);
        assert_eq!(ok.current_drawdown_bps, 0);
        assert_eq!(ok.max_drawdown_bps, 5_000);
        assert_eq!(m.max_drawdown_bps_observed(), 5_000);
    }

    #[test]
    fn invalid_equity_fails_closed_without_poisoning_peak() {
        let mut m = DrawdownMonitor::new(1_000).expect("valid");
        m.update(Some(amt(1_000_000)));
        let info = m.update(None);
        assert!(info.is_breached);
        assert_eq!(info.current_drawdown_bps, 1_000);
        assert_eq!(info.recovery_bps, 0);
        assert_eq!(m.snapshot().peak, Some(amt(1_000_000)));
        // Equity valid berikutnya di peak lama: DD 0, bukan re-baseline diam-diam.
        let info = m.update(Some(amt(1_000_000)));
        assert!(!info.is_breached);
        assert_eq!(info.current_drawdown_bps, 0);
        let info = m.update(Some(Amount::new(0, 6)));
        assert!(info.is_breached);
    }

    #[test]
    fn decimals_mismatch_is_invalid_not_converted() {
        let mut m = DrawdownMonitor::new(1_000).expect("valid");
        m.update(Some(amt(1_000_000)));
        let info = m.update(Some(Amount::new(1_000_000, 18)));
        assert!(info.is_breached);
        assert_eq!(m.snapshot().peak, Some(amt(1_000_000)));
        assert_eq!(m.snapshot().current, Some(amt(1_000_000)));
    }

    #[test]
    fn snapshot_restore_preserves_breach_across_restart() {
        let mut m1 = DrawdownMonitor::new(1_000).expect("valid");
        m1.update(Some(amt(1_000_000)));
        m1.update(Some(amt(600_000)));
        let snap = m1.snapshot();
        let mut m2 = DrawdownMonitor::new(1_000).expect("valid");
        assert!(m2.restore(Some(&snap)));
        // Tanpa update apa pun, monitor hasil restart tetap ingat breach.
        assert!(m2.is_breached());
        assert_eq!(m2.current_drawdown_bps(), 4_000);
        // Peak hasil restore tidak di-reset oleh update valid pertama.
        let info = m2.update(Some(amt(900_000)));
        assert_eq!(info.current_drawdown_bps, 1_000);
        assert_eq!(m2.snapshot().peak, Some(amt(1_000_000)));
    }

    #[test]
    fn restore_none_and_malformed_peak_latch() {
        let mut m = DrawdownMonitor::new(1_000).expect("valid");
        assert!(!m.restore(None));
        assert!(!m.is_breached());
        let bad = DrawdownSnapshot {
            peak: Some(amt(0)),
            current: None,
            max_drawdown_bps_observed: 0,
            bars_since_peak: 0,
            invalid_equity: false,
            invalid_state: false,
        };
        assert!(!m.restore(Some(&bad)));
        assert!(m.is_breached());
        // Latch permanen: update valid pun tidak membuka breach dari state rusak.
        let info = m.update(Some(amt(1_000_000)));
        assert!(info.is_breached);
        assert!(m.is_breached());
    }
}
