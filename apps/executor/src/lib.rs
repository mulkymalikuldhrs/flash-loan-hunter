//! flh-executor — gate start disabled-by-default (§6.4, FR-13, §8.1).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.4 (`apps/executor # disabled by default; policy-gated`), FR-13 (pause & kill switch:
//! satu kontrol menghentikan pembuatan, signing dan submission baru), FR-08 (signing
//! terisolasi), §8.1 (prinsip signer dan dana), R1 (tidak ada transaksi live).
//!
//! `should_start` HANYA mengizinkan start bila **ketiganya** terpenuhi:
//! config eksplisit ada && enable flag eksplisit && kill switch TIDAK engaged.
//! Tanpa semuanya → `Err(RefuseReason::DisabledByDefault)` (fail-closed).
//! Crate ini TIDAK berisi signing, TIDAK berisi submission, TIDAK berisi jaringan.

#![forbid(unsafe_code)]

pub mod config;
pub mod guard;
pub mod journal;
pub mod runner;

use std::fmt;

/// Alasan start diizinkan (skeleton — tidak ada eksekusi nyata di belakangnya).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartReason {
    /// Config eksplisit ada, enable flag aktif, kill switch tidak engaged.
    Enabled,
}

/// Alasan start ditolak — selalu fail-closed (§6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefuseReason {
    /// Default: tanpa config eksplisit atau tanpa enable flag → jangan pernah start.
    DisabledByDefault,
    /// Kill switch engaged (FR-13) → menghentikan pembuatan/signing/submission baru.
    KillSwitchEngaged,
}

impl fmt::Display for RefuseReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RefuseReason::DisabledByDefault => {
                write!(f, "disabled-by-default (butuh FLH_EXECUTOR_CONFIG + FLH_EXECUTOR_ENABLE eksplisit)")
            }
            RefuseReason::KillSwitchEngaged => {
                write!(f, "kill switch engaged (FR-13)")
            }
        }
    }
}

/// Keputusan start deterministik (§6.4/FR-13):
/// `Ok(StartReason::Enabled)` hanya bila `cfg_present && enable_flag && !kill_engaged`.
/// Kill switch dicek DULU — engaged mengalahkan semua flag lain (FR-13: pause harus
/// menghentikan submission baru bila provider AI atau RPC bermasalah sekalipun).
pub fn should_start(
    cfg_present: bool,
    enable_flag: bool,
    kill_engaged: bool,
) -> Result<StartReason, RefuseReason> {
    if kill_engaged {
        return Err(RefuseReason::KillSwitchEngaged);
    }
    if cfg_present && enable_flag {
        Ok(StartReason::Enabled)
    } else {
        Err(RefuseReason::DisabledByDefault)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_without_anything_refuses_disabled_by_default() {
        assert_eq!(
            should_start(false, false, false),
            Err(RefuseReason::DisabledByDefault)
        );
    }

    #[test]
    fn cfg_and_enable_without_kill_is_ok() {
        assert_eq!(should_start(true, true, false), Ok(StartReason::Enabled));
    }

    #[test]
    fn kill_engaged_refuses_even_with_cfg_and_enable() {
        assert_eq!(
            should_start(true, true, true),
            Err(RefuseReason::KillSwitchEngaged)
        );
    }

    #[test]
    fn partial_flags_refuse_disabled_by_default() {
        assert_eq!(
            should_start(true, false, false),
            Err(RefuseReason::DisabledByDefault)
        );
        assert_eq!(
            should_start(false, true, false),
            Err(RefuseReason::DisabledByDefault)
        );
    }

    #[test]
    fn kill_engaged_wins_over_enable_only() {
        // Kill switch mengalahkan: config ada tapi enable belum → tetap DisabledByDefault;
        // enable tanpa kill baru Ok. Pastikan urutan gate: kill dicek lebih dulu.
        assert_eq!(
            should_start(false, true, true),
            Err(RefuseReason::KillSwitchEngaged)
        );
        assert_eq!(
            should_start(true, false, true),
            Err(RefuseReason::KillSwitchEngaged)
        );
    }
}
