//! flh-solana-engine — skeleton lifecycle Solana (kompilasi-only; tanpa jaringan, tanpa key).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.2 (Dua engine independen dengan control plane bersama), §5.1 (batas runtime Solana),
//! §6.3 (komponen 1/4/8), §6.4 (`crates/solana-engine` — Solana client, accounts, instructions,
//! blockhash), FR-04, FR-08, §8.1, P-03.
//!
//! # Trust boundary (§6.2 — WAJIB dipahami sebelum implementasi nyata)
//!
//! - Engine EVM dan engine Solana **TIDAK berbagi asumsi** tentang callback, fee, state
//!   finality, account model, signing, atau atomicity.
//! - **Dua transaksi pada dua chain BUKAN satu transaksi atomik lintas-chain.**
//! - Solana engine memiliki cluster, account/market registry, instruction composition,
//!   borrow/repay index, compute budget, blockhash, fee payer, simulation dan signature
//!   monitoring KHUSUS Solana (§6.2).
//!
//! # Batas runtime §5.1
//!
//! Ukuran transaksi, jumlah instruksi/CPI, compute units, prioritas, recent blockhash dan
//! versi runtime membatasi rute yang bisa dimuat; fee payer tetap membayar walaupun
//! transaksi gagal (P-03). Angka batas TIDAK boleh diasumsikan → semua limit pada config
//! adalah `Option` dengan default `None` (fail-closed) dan wajib diukur pada cluster target.
//!
//! # §8.1 — signer dan dana
//!
//! Engine ini TIDAK menyimpan key dan TIDAK menandatangani. Signing produksi Solana memakai
//! backend key-management yang sesuai (bukan key tertanam di source).
//!
//! Skeleton: seluruh trait lifecycle mengembalikan [`EngineError::NotImplemented`].

#![forbid(unsafe_code)]

use flh_domain::{ChainRef, Cluster};
use std::fmt;

/// Konfigurasi Solana engine (kontrak SPEC-CONTRACT).
#[derive(Debug, Clone)]
pub struct SolanaEngineConfig {
    /// Cluster target (§6.2). Default `Localnet` — offline; cluster live butuh keputusan owner.
    pub cluster: Cluster,
    /// Compute unit limit — `None` = tidak diketahui → fail-closed (jangan tebak; §5.1).
    pub compute_unit_limit: Option<u32>,
    /// Usia blockhash maksimum (detik) — `None` = tidak diketahui → fail-closed; angka wajib
    /// diperiksa ulang untuk cluster/runtime target sebelum implementasi (§5.1).
    pub blockhash_max_age_s: Option<u64>,
}

impl SolanaEngineConfig {
    pub fn new(cluster: Cluster) -> Self {
        Self {
            cluster,
            compute_unit_limit: None,
            blockhash_max_age_s: None,
        }
    }
}

impl Default for SolanaEngineConfig {
    /// Default = `Localnet` (offline, bukan cluster live) + semua limit `None` (fail-closed).
    fn default() -> Self {
        Self::new(Cluster::Localnet)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// Skeleton: lifecycle belum diimplementasikan (semua jalur fail-closed).
    NotImplemented,
    /// Dimatikan kebijakan/kill switch (FR-13).
    Disabled,
    /// Intent/plan tidak lolos pemeriksaan format/batas.
    InvalidIntent(String),
    /// Komposisi transaksi melebihi batas yang terukur (§5.1) — tidak boleh diteruskan.
    ExceedsRuntimeLimit(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::NotImplemented => write!(
                f,
                "solana engine: lifecycle belum diimplementasikan (skeleton fail-closed)"
            ),
            EngineError::Disabled => write!(f, "solana engine: disabled (fail-closed)"),
            EngineError::InvalidIntent(s) => write!(f, "solana engine: intent tidak valid: {s}"),
            EngineError::ExceedsRuntimeLimit(s) => {
                write!(f, "solana engine: melebihi batas runtime (§5.1): {s}")
            }
        }
    }
}

impl std::error::Error for EngineError {}

/// Intent eksekusi Solana dari control plane (skeleton: tidak pernah diproduksi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionIntent {
    pub chain: ChainRef,
    pub description: String,
}

/// Rencana transaksi hasil plan (skeleton: tidak pernah diproduksi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub chain: ChainRef,
    pub payload: Vec<u8>,
    pub notes: String,
}

/// Hasil simulasi transaksi penuh (§6.3.4: simulasi tidak membuktikan inclusion/profit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimReport {
    pub ok: bool,
    pub notes: String,
}

/// Referensi signature untuk rekonsiliasi (FR-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmissionRef {
    pub id: String,
}

/// Lifecycle Solana (§6.2/§6.3.8). Semua method pada skeleton → [`EngineError::NotImplemented`].
pub trait EngineLifecycle {
    fn plan(&self, intent: &ExecutionIntent) -> Result<Plan, EngineError>;
    fn simulate(&self, plan: &Plan) -> Result<SimReport, EngineError>;
    fn submit(&self, plan: &Plan) -> Result<SubmissionRef, EngineError>;
}

/// Satu-satunya impl pada skeleton: menolak seluruh lifecycle (fail-closed, tanpa jaringan).
pub struct StubSolanaEngine;

impl EngineLifecycle for StubSolanaEngine {
    fn plan(&self, _intent: &ExecutionIntent) -> Result<Plan, EngineError> {
        Err(EngineError::NotImplemented)
    }

    fn simulate(&self, _plan: &Plan) -> Result<SimReport, EngineError> {
        Err(EngineError::NotImplemented)
    }

    fn submit(&self, _plan: &Plan) -> Result<SubmissionRef, EngineError> {
        Err(EngineError::NotImplemented)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_default_limits_are_none_and_cluster_localnet() {
        let cfg = SolanaEngineConfig::default();
        assert!(
            cfg.compute_unit_limit.is_none(),
            "CU limit tidak diketahui → None (fail-closed)"
        );
        assert!(
            cfg.blockhash_max_age_s.is_none(),
            "blockhash age tidak diketahui → None (fail-closed)"
        );
        assert!(
            matches!(cfg.cluster, Cluster::Localnet),
            "default cluster = Localnet (offline)"
        );
    }

    #[test]
    fn config_new_keeps_none_defaults() {
        let cfg = SolanaEngineConfig::new(Cluster::MainnetBeta);
        assert!(cfg.compute_unit_limit.is_none());
        assert!(cfg.blockhash_max_age_s.is_none());
    }

    #[test]
    fn stub_engine_refuses_entire_lifecycle() {
        let engine = StubSolanaEngine;
        let intent = ExecutionIntent {
            chain: ChainRef::Solana(Cluster::Localnet),
            description: "fixture intent".to_string(),
        };
        assert_eq!(engine.plan(&intent), Err(EngineError::NotImplemented));

        let plan = Plan {
            chain: intent.chain,
            payload: vec![],
            notes: String::new(),
        };
        assert_eq!(engine.simulate(&plan), Err(EngineError::NotImplemented));
        assert_eq!(engine.submit(&plan), Err(EngineError::NotImplemented));
    }
}
