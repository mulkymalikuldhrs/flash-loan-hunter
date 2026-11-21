//! flh-adapter-aave — adapter Aave V3 (skeleton fail-closed, status Unsupported).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §5 baris matriks "Aave V3", FR-04, §12.3, §12.4, AC-SEC-01, AC-ATOM-01.
//!
//! # Perbedaan §5 yang WAJIB dipegang adapter ini (jangan diratakan dengan protokol lain)
//!
//! - `flashLoanSimple()` = jalur **satu reserve** dengan **kewajiban lunas**: pokok + premium
//!   wajib kembali pada akhir callback `executeOperation`, pada **aset yang sama**.
//! - `flashLoan()` = jalur **multi-aset**: dapat mengelola beberapa aset dan membuka **utang
//!   variabel** pada mode tertentu (`interestRateMode`) — repayment **tidak selalu** "bayar
//!   tunai dengan pola yang sama" (blueprint §4 poin 3). Jangan menyamakan seluruh fungsi
//!   Aave dengan satu perilaku repayment.
//! - Callback `executeOperation`; **Pool dapat menarik pokok + premium lewat allowance** →
//!   allowance wajib dibatasi persis (FR-04: jangan menutupi perbedaan allowance pull).
//! - **Premium dapat berubah** → hitung dari data aktual (§12.4); JANGAN pernah hard-code
//!   premium sebagai fakta universal.
//! - Aturan desain §5: validasi caller adalah Pool target, market/reserve dan payload cocok,
//!   hitung premium dari data aktual, batasi allowance.
//! - Batas bukti §5: mekanisme terdokumentasi; alamat, reserve borrowing-enabled, parameter
//!   premium, pause dan likuiditas live per chain **belum diverifikasi** → status tetap
//!   [`AdapterStatus::Unsupported`] (§12.3: adapter tidak aktif sampai deployment diverifikasi).
//!
//! Tidak ada alamat deployment konkret di kode — semua string alamat pada kode/test adalah
//! LABEL FIXTURE, bukan deployment live. Tanpa alloy, tanpa jaringan, tanpa key.

#![forbid(unsafe_code)]

use flh_domain::{Amount, AssetId, ChainRef, ProtocolKind, SnapshotRef, VenueRef};
use std::fmt;

/// Meniru `flh_registry::VerificationStatus` (§17.1 I-1). Didefinisikan lokal karena dependency
/// adapter dibatasi `flh-domain` (kontrak); integrator dapat memetakan 1:1 tanpa perubahan perilaku.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterStatus {
    Unsupported,
    Documented,
    VerifiedOnchain,
    StagingTested,
    ProductionApproved,
}

/// Identitas adapter untuk audit (FR-10).
#[derive(Debug, Clone)]
pub struct AdapterInfo {
    pub name: &'static str,
    pub protocol: ProtocolKind,
    pub status: AdapterStatus,
}

/// Konteks callback yang divalidasi adapter (AC-SEC-01: kasus palsu/invalid → fail-closed).
#[derive(Debug, Clone)]
pub struct CallbackContext {
    pub caller: VenueRef,
    pub chain: ChainRef,
    pub token: AssetId,
    pub amount: Amount,
    pub snapshot: SnapshotRef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    /// Encode tidak diimplementasikan pada skeleton (tanpa alloy, tanpa alamat live).
    NotImplemented,
    /// Callback caller protocol ≠ protokol adapter.
    ProtocolMismatch,
    /// Caller tidak ada di allowlist venue (konstruksi adapter) — spoof ditolak (AC-SEC-01).
    CallerNotAllowed,
    ChainMismatch,
    TokenMismatch,
    AmountMismatch,
    /// Snapshot stale atau bertimestamp masa depan → fail-closed (FR-02/P-07).
    StaleSnapshot,
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdapterError::NotImplemented => write!(
                f,
                "adapter aave: encode tidak diimplementasikan pada skeleton (fail-closed)"
            ),
            AdapterError::ProtocolMismatch => {
                write!(f, "callback ditolak: protocol caller bukan AaveV3")
            }
            AdapterError::CallerNotAllowed => write!(
                f,
                "callback ditolak: caller tidak ada di allowlist venue (AC-SEC-01)"
            ),
            AdapterError::ChainMismatch => write!(f, "callback ditolak: chain tidak cocok"),
            AdapterError::TokenMismatch => write!(f, "callback ditolak: token/reserve tidak cocok"),
            AdapterError::AmountMismatch => write!(f, "callback ditolak: amount tidak cocok"),
            AdapterError::StaleSnapshot => write!(
                f,
                "callback ditolak: snapshot stale atau bertimestamp masa depan (fail-closed)"
            ),
        }
    }
}

impl std::error::Error for AdapterError {}

/// Kontrak SPEC-CONTRACT: `trait FlashLoanAdapter { encode_flash_borrow; validate_callback; encode_repayment }`.
pub trait FlashLoanAdapter {
    fn encode_flash_borrow(
        &self,
        token: &AssetId,
        amount: &Amount,
    ) -> Result<Vec<u8>, AdapterError>;
    /// Validasi callback NYATA (fail-closed): protocol + venue caller, chain, token, amount,
    /// dan freshness snapshot (`captured_at_ms` vs `max_snapshot_age_ms` konstruktor).
    fn validate_callback(&self, ctx: &CallbackContext) -> Result<(), AdapterError>;
    fn encode_repayment(&self, token: &AssetId, amount: &Amount) -> Result<Vec<u8>, AdapterError>;
}

/// Adapter Aave V3. Ekspektasi callback (venue/chain/token/amount) + allowlist caller +
/// batas usia snapshot dibawa di konstruktor (kontrak: tanpa parameter allowlist pada trait).
pub struct AaveAdapter {
    expected_chain: ChainRef,
    venue_address: String,
    expected_token: AssetId,
    expected_amount: Amount,
    max_snapshot_age_ms: u64,
    now_ms: u64,
}

impl AaveAdapter {
    pub fn new(
        expected_chain: ChainRef,
        venue_address: String,
        expected_token: AssetId,
        expected_amount: Amount,
        max_snapshot_age_ms: u64,
        now_ms: u64,
    ) -> Self {
        Self {
            expected_chain,
            venue_address,
            expected_token,
            expected_amount,
            max_snapshot_age_ms,
            now_ms,
        }
    }

    pub fn info(&self) -> AdapterInfo {
        AdapterInfo {
            name: "aave-v3",
            protocol: ProtocolKind::AaveV3,
            status: AdapterStatus::Unsupported,
        }
    }

    /// Selalu Unsupported sampai deployment chain/market tertentu diverifikasi (§12.3).
    pub fn status(&self) -> AdapterStatus {
        AdapterStatus::Unsupported
    }
}

fn chain_ref_eq(a: &ChainRef, b: &ChainRef) -> bool {
    match (a, b) {
        (ChainRef::Evm(x), ChainRef::Evm(y)) => x.0 == y.0,
        (ChainRef::Solana(x), ChainRef::Solana(y)) => {
            std::mem::discriminant(x) == std::mem::discriminant(y)
        }
        _ => false,
    }
}

/// ProtocolKind tanpa PartialEq jaminan: bandingkan discriminant + string untuk Unknown.
fn protocol_eq(a: &ProtocolKind, b: &ProtocolKind) -> bool {
    match (a, b) {
        (ProtocolKind::Unknown(x), ProtocolKind::Unknown(y)) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

impl FlashLoanAdapter for AaveAdapter {
    fn encode_flash_borrow(
        &self,
        _token: &AssetId,
        _amount: &Amount,
    ) -> Result<Vec<u8>, AdapterError> {
        // Skeleton: tanpa alloy/ABI encoding; tidak ada alamat live (§12.3, ENV-04).
        Err(AdapterError::NotImplemented)
    }

    fn encode_repayment(
        &self,
        _token: &AssetId,
        _amount: &Amount,
    ) -> Result<Vec<u8>, AdapterError> {
        Err(AdapterError::NotImplemented)
    }

    fn validate_callback(&self, ctx: &CallbackContext) -> Result<(), AdapterError> {
        // 1) Protocol caller harus AaveV3.
        if !protocol_eq(&ctx.caller.protocol, &ProtocolKind::AaveV3) {
            return Err(AdapterError::ProtocolMismatch);
        }
        // 2) caller.address == venue yang diizinkan (allowlist konstruktor; byte-exact, fail-closed).
        if ctx.caller.address != self.venue_address {
            return Err(AdapterError::CallerNotAllowed);
        }
        // 3) Chain callback cocok dengan chain ekspektasi.
        if !chain_ref_eq(&ctx.chain, &self.expected_chain) {
            return Err(AdapterError::ChainMismatch);
        }
        // 4) Token cocok: chain token = chain callback, address_or_mint & decimals eksplisit.
        //    symbol diabaikan (label, bukan identitas).
        if !chain_ref_eq(&ctx.token.chain, &self.expected_chain)
            || ctx.token.address_or_mint != self.expected_token.address_or_mint
            || ctx.token.decimals != self.expected_token.decimals
        {
            return Err(AdapterError::TokenMismatch);
        }
        // 5) Amount cocok (raw + decimals).
        if ctx.amount.raw() != self.expected_amount.raw()
            || ctx.amount.decimals() != self.expected_amount.decimals()
        {
            return Err(AdapterError::AmountMismatch);
        }
        // 6) Snapshot: chain cocok + tidak stale (captured_at_ms vs max_age_ms konstruktor;
        //    timestamp masa depan juga ditolak — fail-closed).
        if !chain_ref_eq(&ctx.snapshot.chain, &self.expected_chain) {
            return Err(AdapterError::ChainMismatch);
        }
        if ctx.snapshot.captured_at_ms > self.now_ms {
            return Err(AdapterError::StaleSnapshot);
        }
        let age_ms = self.now_ms.saturating_sub(ctx.snapshot.captured_at_ms);
        if age_ms > self.max_snapshot_age_ms {
            return Err(AdapterError::StaleSnapshot);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flh_domain::{ChainId, Cluster};

    const NOW_MS: u64 = 1_700_000_000_000;
    const MAX_AGE_MS: u64 = 5_000;

    fn fixture_chain() -> ChainRef {
        ChainRef::Evm(ChainId(31_337)) // LABEL FIXTURE — bukan chain target keputusan owner
    }

    fn fixture_token() -> AssetId {
        AssetId {
            chain: fixture_chain(),
            address_or_mint: "fixture-usdc".to_string(),
            symbol: "USDC-F".to_string(),
            decimals: 6,
        }
    }

    fn fixture_adapter() -> AaveAdapter {
        AaveAdapter::new(
            fixture_chain(),
            "fixture-aave-v3-pool".to_string(), // LABEL FIXTURE — bukan alamat live
            fixture_token(),
            Amount::new(1_000_000, 6),
            MAX_AGE_MS,
            NOW_MS,
        )
    }

    fn fixture_ctx() -> CallbackContext {
        CallbackContext {
            caller: VenueRef {
                protocol: ProtocolKind::AaveV3,
                address: "fixture-aave-v3-pool".to_string(),
            },
            chain: fixture_chain(),
            token: fixture_token(),
            amount: Amount::new(1_000_000, 6),
            snapshot: SnapshotRef {
                chain: fixture_chain(),
                block_or_slot: 100,
                captured_at_ms: NOW_MS - 1_000,
                provider: "fixture".to_string(),
            },
        }
    }

    #[test]
    fn encode_paths_fail_closed() {
        let a = fixture_adapter();
        assert_eq!(
            a.encode_flash_borrow(&fixture_token(), &Amount::new(1, 6)),
            Err(AdapterError::NotImplemented)
        );
        assert_eq!(
            a.encode_repayment(&fixture_token(), &Amount::new(1, 6)),
            Err(AdapterError::NotImplemented)
        );
    }

    #[test]
    fn unknown_caller_rejected_ac_sec_01() {
        let mut ctx = fixture_ctx();
        ctx.caller.address = "fixture-evil-pool".to_string();
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::CallerNotAllowed)
        );
    }

    #[test]
    fn wrong_protocol_rejected() {
        let mut ctx = fixture_ctx();
        ctx.caller.protocol = ProtocolKind::BalancerV2;
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::ProtocolMismatch)
        );
    }

    #[test]
    fn chain_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.chain = ChainRef::Solana(Cluster::Localnet);
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::ChainMismatch)
        );
    }

    #[test]
    fn token_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.token.address_or_mint = "fixture-dai".to_string();
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::TokenMismatch)
        );
    }

    #[test]
    fn token_decimals_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.token.decimals = 18;
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::TokenMismatch)
        );
    }

    #[test]
    fn amount_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.amount = Amount::new(2_000_000, 6);
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::AmountMismatch)
        );
    }

    #[test]
    fn stale_or_future_snapshot_rejected() {
        let mut stale = fixture_ctx();
        stale.snapshot.captured_at_ms = NOW_MS - MAX_AGE_MS - 1;
        assert_eq!(
            fixture_adapter().validate_callback(&stale),
            Err(AdapterError::StaleSnapshot)
        );

        let mut future = fixture_ctx();
        future.snapshot.captured_at_ms = NOW_MS + 1;
        assert_eq!(
            fixture_adapter().validate_callback(&future),
            Err(AdapterError::StaleSnapshot)
        );
    }

    #[test]
    fn valid_callback_ok() {
        assert_eq!(fixture_adapter().validate_callback(&fixture_ctx()), Ok(()));
    }

    #[test]
    fn info_reports_unsupported() {
        let a = fixture_adapter();
        assert_eq!(a.status(), AdapterStatus::Unsupported);
        assert_eq!(a.info().protocol, ProtocolKind::AaveV3);
        assert_eq!(a.info().name, "aave-v3");
    }
}
