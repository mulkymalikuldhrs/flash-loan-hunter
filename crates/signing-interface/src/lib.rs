//! # flh-signing-interface — abstraksi signer + enforcement point kebijakan transaksi
//!
//! **Provenance:** turunan `FLASH-LOAN-HUNTER-BLUEPRINT.md` **v0.4 (2026-11-22)**,
//! sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`.
//! Seksi rujukan:
//! - §8.1 — prinsip signer dan dana (lihat blok "KEY TIDAK PERNAH ADA DI CRATE INI"
//!   di bawah): signer interface membatasi kebijakan transaksi (chain, target,
//!   selector/instruction, token, jumlah, gas/compute, recipient); pause menghentikan
//!   submission baru; dev/test/prod terpisah.
//! - §8 — threat model "kebocoran private key/API key" (least privilege, audit,
//!   rotasi, revoke, redaction).
//! - §7.1 — tingkat otonomi L0–L4: L3 hanya setelah security gate + kill switch lulus;
//!   L4 (AI memegang key) **DILARANG**.
//! - §12 rule 6/7 — tidak ada transaksi live sebelum release gates; AI tidak boleh
//!   menandatangani atau memegang key.
//! - FR-08 — signer permission terbatas kebijakan.
//! - Kontrak API: `docs/evidence/SPEC-CONTRACT.md` (I-1) — signature wajib sama.
//!
//! ## §8.1 — KEY TIDAK PERNAH ADA DI CRATE INI
//! Signing key / seed phrase / secret **TIDAK PERNAH** berada di crate ini: tidak ada
//! field key, tidak ada buffer key, tidak ada kode ekstraksi key, tidak ada koneksi ke
//! secret manager. `TransactionSigner` hanyalah **abstraksi** yang diimplementasikan
//! oleh signer TERPISAH di luar proses AI/model (KMS/HSM/proses khusus) — key hidup di
//! sana dan tidak pernah menjadi data prompt. `NoopSigner` adalah default produksi yang
//! SELALU menolak ([`SignError::Disabled`]): sistem tanpa signer terpasang tidak akan
//! pernah menghasilkan signature (fail-closed by construction).
//!
//! ## Semantik enforcement (fail-closed)
//! [`PolicyEnforcer::check`] menolak bila: kill switch engaged (FR-13) → kebijakan
//! `enabled=false` → limit operator `None` (`daily_loss_limit` / `max_gas_or_compute`,
//! §12.4: limit tidak diketahui = reject) → `amount_limit` melebihi `daily_loss_limit`
//! → `max_fee` melebihi `max_gas_or_compute` → decimals limit tidak cocok (perbandingan
//! yang tidak aman ditolak, bukan dibulatkan). Pemetaan ini adalah klarifikasi kontrak:
//! `SignRequest` membawa batas per-transaksi (`amount_limit`, `max_fee`) dan
//! `PolicyConfig` membawa batas operator; enforcer menegakkan `request <= policy`.
//!
//! Batas modul: crate ini TIDAK memeriksa format calldata/instruction dan TIDAK
//! menyimpan/mengirim apa pun — pemeriksaan format milik engine/adapter; pemeriksaan
//! freshness/profit milik [`flh_risk_policy::RiskGate`]. Std-only, tanpa `unsafe`,
//! tanpa panic di library path, tanpa I/O jaringan, tanpa dependency eksternal.

#![forbid(unsafe_code)]

use flh_domain::{Amount, AssetId, ChainRef, VenueRef};
use flh_risk_policy::{KillSwitch, PolicyConfig};

/// Permintaan penandatanganan yang membatasi kebijakan transaksi (§8.1; FR-08).
///
/// Struktur ini tidak mengandung payload mentah yang dapat ditandatangani langsung —
/// hanya deskripsi terbatas (chain, target, selector/instruction, token, batas jumlah,
/// batas fee, recipient) dan `payload_hash` dari payload yang sudah melewati pemeriksaan
/// format di lapisan engine/adapter.
pub struct SignRequest {
    /// Chain/cluster target (dev/test/prod terpisah; §8.1).
    pub chain: ChainRef,
    /// Venue/pool/program target yang disetujui registry (bukan alamat arbitrer).
    pub target: VenueRef,
    /// Selector fungsi EVM atau nama instruksi Solana.
    pub selector_or_instruction: String,
    /// Token/aset yang terlibat.
    pub token: AssetId,
    /// Batas jumlah maksimum transaksi ini (akan dibandingkan dengan
    /// `PolicyConfig::daily_loss_limit` oleh enforcer).
    pub amount_limit: Amount,
    /// Batas maksimum fee transaksi ini (akan dibandingkan dengan
    /// `PolicyConfig::max_gas_or_compute` oleh enforcer).
    pub max_fee: Amount,
    /// Penerima dana.
    pub recipient: String,
    /// Hash payload yang telah lolos pemeriksaan format (audit trail; bukan payload mentah).
    pub payload_hash: String,
}

/// Kesalahan signing/enforcement. Manual enum + `Display` + `std::error::Error`
/// (kontrak SPEC-CONTRACT, aturan keras #4; tanpa panic).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignError {
    /// Signer adalah `NoopSigner`/belum terpasang — default produksi SELALU menolak
    /// (fail-closed by construction; §8.1).
    Disabled,
    /// Kill switch engaged; berisi alasan engage (FR-13).
    KillSwitchEngaged(String),
    /// Kebijakan `enabled=false` (default fail-closed menolak semua).
    PolicyDisabled,
    /// Limit operator yang wajib tidak dikonfigurasi (`None` → reject, §12.4/FR-06);
    /// berisi nama limit.
    MissingLimit(&'static str),
    /// `amount_limit` melebihi `daily_loss_limit` operator.
    AmountOverLimit,
    /// `max_fee` melebihi `max_gas_or_compute` operator.
    FeeOverLimit,
    /// Decimals antara nilai request dan limit operator tidak cocok — perbandingan
    /// tidak aman sehingga ditolak (fail-closed); berisi nama pasangan yang ditolak.
    LimitDecimalsMismatch(&'static str),
}

impl std::fmt::Display for SignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignError::Disabled => {
                write!(f, "signer disabled: no external signer attached (NoopSigner default, section 8.1)")
            }
            SignError::KillSwitchEngaged(reason) => {
                write!(f, "kill switch engaged: {reason} (FR-13)")
            }
            SignError::PolicyDisabled => {
                write!(
                    f,
                    "signing policy disabled (enabled=false; fail-closed default)"
                )
            }
            SignError::MissingLimit(name) => {
                write!(
                    f,
                    "operator limit '{name}' not configured (None -> reject, fail-closed)"
                )
            }
            SignError::AmountOverLimit => {
                write!(f, "request amount_limit exceeds policy daily_loss_limit")
            }
            SignError::FeeOverLimit => {
                write!(f, "request max_fee exceeds policy max_gas_or_compute")
            }
            SignError::LimitDecimalsMismatch(name) => {
                write!(
                    f,
                    "decimals mismatch between request and policy limit '{name}' (fail-closed)"
                )
            }
        }
    }
}

impl std::error::Error for SignError {}

/// Abstraksi signer (§8.1): implementasi nyata berada di proses TERPISAH di luar
/// proses AI/model dan memegang key di sana. Trait ini tidak menyediakan — dan tidak
/// boleh disalahgunakan untuk menyediakan — akses key apa pun.
pub trait TransactionSigner {
    /// Tandatangani request yang telah lolos [`PolicyEnforcer::check`].
    ///
    /// Implementasi wajib menolak sendiri bila kebijakan internal signer tidak lulus.
    /// Satu-satunya implementasi di crate ini adalah [`NoopSigner`] yang selalu gagal.
    fn sign(&self, request: &SignRequest) -> Result<Vec<u8>, SignError>;
}

/// Default produksi: signer TIDAK terpasang — SELALU [`SignError::Disabled`] (§8.1).
///
/// Secara konstruksi tidak mungkin menghasilkan signature: tidak ada key, tidak ada
/// state, tidak ada efek samping. Pemisahan key dari proses AI ditegakkan di sini
/// secara tipe-level: crate ini tidak memiliki jalur menuju key apa pun.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopSigner;

impl TransactionSigner for NoopSigner {
    fn sign(&self, _request: &SignRequest) -> Result<Vec<u8>, SignError> {
        Err(SignError::Disabled)
    }
}

/// Enforcement point kebijakan transaksi (FR-08, FR-13, §8.1). Stateless, tanpa I/O.
#[derive(Clone, Copy, Debug, Default)]
pub struct PolicyEnforcer;

impl PolicyEnforcer {
    /// Periksa request terhadap kebijakan operator dan kill switch — WAJIB dipanggil
    /// sebelum `sign()`. Fail-closed: penolakan pada setiap kondisi tidak diketahui.
    ///
    /// Pemetaan batas (klarifikasi kontrak): `request.amount_limit <= cfg.daily_loss_limit`
    /// dan `request.max_fee <= cfg.max_gas_or_compute`; `None` pada limit operator
    /// menolak (bukan membebaskan).
    pub fn check(
        &self,
        request: &SignRequest,
        cfg: &PolicyConfig,
        kill: &KillSwitch,
    ) -> Result<(), SignError> {
        // 1. Kill switch (FR-13): menghentikan signing baru tanpa kecuali.
        if kill.engaged {
            let reason = if kill.reason.is_empty() {
                "(no reason recorded)".to_string()
            } else {
                kill.reason.clone()
            };
            return Err(SignError::KillSwitchEngaged(reason));
        }
        // 2. Kebijakan harus di-enable eksplisit oleh operator.
        if !cfg.enabled {
            return Err(SignError::PolicyDisabled);
        }
        // 3. Limit operator wajib diketahui (None → reject; §12.4, FR-06).
        let loss_cap = cfg
            .daily_loss_limit
            .ok_or(SignError::MissingLimit("daily_loss_limit"))?;
        let fee_cap = cfg
            .max_gas_or_compute
            .ok_or(SignError::MissingLimit("max_gas_or_compute"))?;
        // 4. amount_limit vs daily_loss_limit (decimals beda → reject, bukan dibulatkan).
        if request.amount_limit.decimals() != loss_cap.decimals() {
            return Err(SignError::LimitDecimalsMismatch(
                "amount_limit vs daily_loss_limit",
            ));
        }
        if request.amount_limit.raw() > loss_cap.raw() {
            return Err(SignError::AmountOverLimit);
        }
        // 5. max_fee vs max_gas_or_compute.
        if request.max_fee.decimals() != fee_cap.decimals() {
            return Err(SignError::LimitDecimalsMismatch(
                "max_fee vs max_gas_or_compute",
            ));
        }
        if request.max_fee.raw() > fee_cap.raw() {
            return Err(SignError::FeeOverLimit);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::{ChainId, ProtocolKind};

    // ---------- Fixture (nilai = label uji, BUKAN tarif/alamat protokol) ----------

    fn fixture_chain() -> ChainRef {
        ChainRef::Evm(ChainId(1))
    }

    fn fixture_token() -> AssetId {
        AssetId {
            chain: fixture_chain(),
            address_or_mint: "fixture:token-6dec".to_string(),
            symbol: "FIXTURE-TTK".to_string(),
            decimals: 6,
        }
    }

    fn fixture_venue() -> VenueRef {
        VenueRef {
            protocol: ProtocolKind::Unknown("fixture-protocol".to_string()),
            address: "fixture:venue".to_string(),
        }
    }

    fn fixture_request(
        amount_raw: u128,
        amount_dec: u8,
        fee_raw: u128,
        fee_dec: u8,
    ) -> SignRequest {
        SignRequest {
            chain: fixture_chain(),
            target: fixture_venue(),
            selector_or_instruction: "fixture:selector".to_string(),
            token: fixture_token(),
            amount_limit: Amount::new(amount_raw, amount_dec),
            max_fee: Amount::new(fee_raw, fee_dec),
            recipient: "fixture:recipient".to_string(),
            payload_hash: "fixture:payload-hash-0000000000000000".to_string(),
        }
    }

    fn approved_cfg() -> PolicyConfig {
        PolicyConfig {
            enabled: true,
            min_net_profit: Some(Amount::new(1, 6)),
            max_slippage_bps: Some(50),
            max_gas_or_compute: Some(Amount::new(2_000, 6)),
            daily_loss_limit: Some(Amount::new(100_000, 6)),
            max_drawdown_bps: Some(1_000),
            freshness_limit_ms: Some(2_000),
        }
    }

    fn disengaged() -> KillSwitch {
        KillSwitch::new()
    }

    // ---------- Approved path ----------

    #[test]
    fn enforcer_approves_request_within_limits() {
        let req = fixture_request(50_000, 6, 1_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Ok(())
        );
    }

    #[test]
    fn boundary_equals_limit_is_approved() {
        // Persis di batas (bukan melebihi) → lulus.
        let req = fixture_request(100_000, 6, 2_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Ok(())
        );
    }

    // ---------- Tolak: kill switch ----------

    #[test]
    fn enforcer_rejects_when_kill_switch_engaged() {
        let mut kill = KillSwitch::new();
        kill.engage("operator pause: fixture anomaly");
        let req = fixture_request(50_000, 6, 1_000, 6);
        match PolicyEnforcer.check(&req, &approved_cfg(), &kill) {
            Err(SignError::KillSwitchEngaged(reason)) => {
                assert!(reason.contains("fixture anomaly"))
            }
            other => panic!("expected KillSwitchEngaged, got {other:?}"),
        }
    }

    // ---------- Tolak: policy disabled / limit None ----------

    #[test]
    fn enforcer_rejects_when_policy_disabled() {
        let req = fixture_request(50_000, 6, 1_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &PolicyConfig::default(), &disengaged()),
            Err(SignError::PolicyDisabled)
        );
    }

    #[test]
    fn enforcer_rejects_when_daily_loss_limit_none() {
        let mut cfg = approved_cfg();
        cfg.daily_loss_limit = None;
        let req = fixture_request(50_000, 6, 1_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &cfg, &disengaged()),
            Err(SignError::MissingLimit("daily_loss_limit"))
        );
    }

    #[test]
    fn enforcer_rejects_when_max_gas_or_compute_none() {
        let mut cfg = approved_cfg();
        cfg.max_gas_or_compute = None;
        let req = fixture_request(50_000, 6, 1_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &cfg, &disengaged()),
            Err(SignError::MissingLimit("max_gas_or_compute"))
        );
    }

    // ---------- Tolak: melebihi amount_limit / max_fee ----------

    #[test]
    fn enforcer_rejects_amount_over_limit() {
        let req = fixture_request(100_001, 6, 1_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Err(SignError::AmountOverLimit)
        );
    }

    #[test]
    fn enforcer_rejects_fee_over_limit() {
        let req = fixture_request(50_000, 6, 2_001, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Err(SignError::FeeOverLimit)
        );
    }

    #[test]
    fn enforcer_rejects_decimals_mismatch_fail_closed() {
        let req = fixture_request(50_000, 8, 1_000, 6);
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Err(SignError::LimitDecimalsMismatch(
                "amount_limit vs daily_loss_limit"
            ))
        );
        let req = fixture_request(50_000, 6, 1_000, 18);
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Err(SignError::LimitDecimalsMismatch(
                "max_fee vs max_gas_or_compute"
            ))
        );
    }

    // ---------- NoopSigner selalu gagal ----------

    #[test]
    fn noop_signer_always_returns_disabled() {
        let req = fixture_request(50_000, 6, 1_000, 6);
        let signer = NoopSigner;
        // Bahkan bila policy lulus (Ok), NoopSigner TETAP menolak — defense in depth.
        assert_eq!(
            PolicyEnforcer.check(&req, &approved_cfg(), &disengaged()),
            Ok(())
        );
        assert_eq!(signer.sign(&req), Err(SignError::Disabled));
        let mut kill = KillSwitch::new();
        kill.engage("paused");
        assert_eq!(signer.sign(&req), Err(SignError::Disabled));
    }

    // ---------- Error API (aturan keras #4) ----------

    #[test]
    fn sign_error_display_and_std_error_impl() {
        let errors: Vec<SignError> = vec![
            SignError::Disabled,
            SignError::KillSwitchEngaged("paused".to_string()),
            SignError::PolicyDisabled,
            SignError::MissingLimit("daily_loss_limit"),
            SignError::AmountOverLimit,
            SignError::FeeOverLimit,
            SignError::LimitDecimalsMismatch("max_fee vs max_gas_or_compute"),
        ];
        for e in &errors {
            assert!(!e.to_string().is_empty(), "Display harus deskriptif: {e:?}");
            let _: &dyn std::error::Error = e; // impl std::error::Error wajib ada
        }
    }
}
