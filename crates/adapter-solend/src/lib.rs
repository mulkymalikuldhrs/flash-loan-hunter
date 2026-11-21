//! flh-adapter-solend — adapter Solend / SPL token-lending (Solana; skeleton fail-closed).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §5 baris matriks "Solend / SPL token-lending", §6.4 (`adapter-solend/ # nonaktif sampai
//! deployment diverifikasi`), §12.3, FR-04, AC-SEC-01.
//!
//! # STATUS: unsupported — jangan aktifkan sampai deployment mainnet diverifikasi
//! # (blueprint §5, §12.3)
//!
//! - §6.4 secara eksplisit: `adapter-solend/` **nonaktif sampai deployment diverifikasi**;
//!   §12.3: **setiap protocol adapter tidak aktif sampai alamat dan versi deployment untuk
//!   chain/market tertentu diverifikasi**. Repository/interface yang dibuka **bukan** verifikasi
//!   bahwa program/reserve mainnet aktif saat ini — perlu pemeriksaan deployment dan slot
//!   on-chain sebelum status dinaikkan (hanya lewat registry + keputusan owner, §18.2).
//! - Perbedaan §5 yang wajib dipegang: SDK yang ditinjau menghubungkan instruksi flash
//!   borrow/repay **melalui indeks instruksi** borrow dan account tertentu; processor yang
//!   ditinjau memeriksa **reserve, fee receiver, dan repayment**; interface yang diriset
//!   menggunakan **SPL Token klasik** — jangan asumsikan Token-2022 atau status reserve
//!   mendukungnya.
//! - Aturan desain §5: validasi program, market, reserve, authority, token program, fee
//!   receiver, indeks instruksi dan saldo.
//!
//! Kode/test hanya memakai LABEL FIXTURE (bukan program ID live). Tanpa solana-sdk, tanpa
//! jaringan, tanpa key. `status()` selalu [`AdapterStatus::Unsupported`].

#![forbid(unsafe_code)]

use flh_domain::{Amount, AssetId, ChainRef, ProtocolKind, SnapshotRef, VenueRef};
use std::fmt;

/// Meniru `flh_registry::VerificationStatus` (§17.1 I-1); lokal karena dependency adapter
/// dibatasi `flh-domain` (kontrak); integrator dapat memetakan 1:1.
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

/// Konteks callback yang divalidasi adapter (AC-SEC-01).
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
    NotImplemented,
    ProtocolMismatch,
    CallerNotAllowed,
    ChainMismatch,
    TokenMismatch,
    AmountMismatch,
    StaleSnapshot,
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdapterError::NotImplemented => write!(
                f,
                "adapter solend: encode tidak diimplementasikan pada skeleton (fail-closed)"
            ),
            AdapterError::ProtocolMismatch => {
                write!(f, "callback ditolak: protocol caller bukan Solend")
            }
            AdapterError::CallerNotAllowed => write!(
                f,
                "callback ditolak: caller bukan program/market yang diizinkan (AC-SEC-01)"
            ),
            AdapterError::ChainMismatch => write!(f, "callback ditolak: chain/cluster tidak cocok"),
            AdapterError::TokenMismatch => write!(f, "callback ditolak: token/mint tidak cocok"),
            AdapterError::AmountMismatch => write!(f, "callback ditolak: amount tidak cocok"),
            AdapterError::StaleSnapshot => write!(
                f,
                "callback ditolak: snapshot stale atau bertimestamp masa depan (fail-closed)"
            ),
        }
    }
}

impl std::error::Error for AdapterError {}

/// Kontrak SPEC-CONTRACT: trait FlashLoanAdapter dengan encode_* → NotImplemented.
pub trait FlashLoanAdapter {
    fn encode_flash_borrow(
        &self,
        token: &AssetId,
        amount: &Amount,
    ) -> Result<Vec<u8>, AdapterError>;
    fn validate_callback(&self, ctx: &CallbackContext) -> Result<(), AdapterError>;
    fn encode_repayment(&self, token: &AssetId, amount: &Amount) -> Result<Vec<u8>, AdapterError>;
}

/// Adapter Solend. Ekspektasi callback + allowlist program/market + batas usia snapshot di
/// konstruktor (kontrak: tanpa parameter allowlist pada trait).
pub struct SolendAdapter {
    expected_chain: ChainRef,
    venue_address: String,
    expected_token: AssetId,
    expected_amount: Amount,
    max_snapshot_age_ms: u64,
    now_ms: u64,
}

impl SolendAdapter {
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
            name: "solend",
            protocol: ProtocolKind::Solend,
            status: AdapterStatus::Unsupported,
        }
    }

    /// SELALU Unsupported — jangan aktifkan sampai deployment mainnet diverifikasi
    /// (blueprint §5, §12.3, §6.4). Status hanya boleh berubah lewat registry + keputusan owner.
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

fn protocol_eq(a: &ProtocolKind, b: &ProtocolKind) -> bool {
    match (a, b) {
        (ProtocolKind::Unknown(x), ProtocolKind::Unknown(y)) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

impl FlashLoanAdapter for SolendAdapter {
    fn encode_flash_borrow(
        &self,
        _token: &AssetId,
        _amount: &Amount,
    ) -> Result<Vec<u8>, AdapterError> {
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
        // 1) Protocol caller harus Solend.
        if !protocol_eq(&ctx.caller.protocol, &ProtocolKind::Solend) {
            return Err(AdapterError::ProtocolMismatch);
        }
        // 2) caller.address == program/market yang diizinkan (allowlist konstruktor; byte-exact).
        if ctx.caller.address != self.venue_address {
            return Err(AdapterError::CallerNotAllowed);
        }
        // 3) Chain/cluster cocok.
        if !chain_ref_eq(&ctx.chain, &self.expected_chain) {
            return Err(AdapterError::ChainMismatch);
        }
        // 4) Token/mint cocok (authority, token program, fee receiver dan indeks instruksi
        //    wajib dicek pada implementasi nyata — aturan §5).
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
        // 6) Snapshot: chain cocok + tidak stale (fail-closed; masa depan ditolak).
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
    use flh_domain::Cluster;

    const NOW_MS: u64 = 1_700_000_000_000;
    const MAX_AGE_MS: u64 = 5_000;

    fn fixture_chain() -> ChainRef {
        ChainRef::Solana(Cluster::Localnet) // LABEL FIXTURE — cluster live butuh keputusan owner
    }

    fn fixture_token() -> AssetId {
        AssetId {
            chain: fixture_chain(),
            address_or_mint: "fixture-usdc-mint".to_string(),
            symbol: "USDC-F".to_string(),
            decimals: 6,
        }
    }

    fn fixture_adapter() -> SolendAdapter {
        SolendAdapter::new(
            fixture_chain(),
            "fixture-solend-market".to_string(), // LABEL FIXTURE — bukan alamat live
            fixture_token(),
            Amount::new(10_000_000, 6),
            MAX_AGE_MS,
            NOW_MS,
        )
    }

    fn fixture_ctx() -> CallbackContext {
        CallbackContext {
            caller: VenueRef {
                protocol: ProtocolKind::Solend,
                address: "fixture-solend-market".to_string(),
            },
            chain: fixture_chain(),
            token: fixture_token(),
            amount: Amount::new(10_000_000, 6),
            snapshot: SnapshotRef {
                chain: fixture_chain(),
                block_or_slot: 600,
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
        ctx.caller.address = "fixture-evil-program".to_string();
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::CallerNotAllowed)
        );
    }

    #[test]
    fn wrong_protocol_rejected() {
        let mut ctx = fixture_ctx();
        ctx.caller.protocol = ProtocolKind::Kamino;
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::ProtocolMismatch)
        );
    }

    #[test]
    fn chain_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.chain = ChainRef::Evm(flh_domain::ChainId(31_337));
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::ChainMismatch)
        );
    }

    #[test]
    fn token_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.token.address_or_mint = "fixture-usdt-mint".to_string();
        assert_eq!(
            fixture_adapter().validate_callback(&ctx),
            Err(AdapterError::TokenMismatch)
        );
    }

    #[test]
    fn amount_mismatch_rejected() {
        let mut ctx = fixture_ctx();
        ctx.amount = Amount::new(20_000_000, 6);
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
        assert_eq!(a.info().protocol, ProtocolKind::Solend);
        assert_eq!(a.info().name, "solend");
    }
}
