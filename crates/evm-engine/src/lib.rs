//! flh-evm-engine — skeleton lifecycle EVM (kompilasi-only; tanpa jaringan, tanpa key).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.2 (Dua engine independen dengan control plane bersama), §6.3 (komponen 1/4/8),
//! §6.4 (`crates/evm-engine` — Alloy provider, nonce, gas, tx lifecycle), FR-04, FR-08, §8.1.
//!
//! # Trust boundary (§6.2 — WAJIB dipahami sebelum implementasi nyata)
//!
//! - Engine EVM dan engine Solana **TIDAK berbagi asumsi** tentang callback, fee, state
//!   finality, account model, signing, atau atomicity.
//! - **Dua transaksi pada dua chain BUKAN satu transaksi atomik lintas-chain.** Kegagalan di
//!   satu chain tidak membatalkan transaksi di chain lain — model biaya kegagalan (P-03)
//!   wajib dihitung per chain.
//! - EVM engine memiliki konfigurasi, nonce, gas, chain ID, contract registry, transaction
//!   simulation, callback executor dan submission KHUSUS EVM (§6.2).
//!
//! # §8.1 — signer dan dana
//!
//! Engine ini TIDAK menyimpan key dan TIDAK menandatangani. Signing hanya lewat komponen
//! signing terpisah (`flh-signing-interface`) dengan otorisasi eksplisit.
//!
//! # Endpoint
//!
//! `rpc_origin` default `None` — TIDAK ADA URL/endpoint default (ENV-03: belum ada allowlist
//! endpoint owner; §7.4: jangan memilih endpoint bebas).
//!
//! Skeleton: seluruh trait lifecycle mengembalikan [`EngineError::NotImplemented`] (§17.1 I-2:
//! tidak ada signing/submit pada fase ini).

#![forbid(unsafe_code)]

use flh_domain::{ChainId, ChainRef};
use std::fmt;

/// Konfigurasi EVM engine (kontrak SPEC-CONTRACT).
#[derive(Debug, Clone)]
pub struct EvmEngineConfig {
    pub chain_id: ChainId,
    /// Origin RPC yang DISETUJUI owner. `None` default — TIDAK ADA URL default.
    pub rpc_origin: Option<String>,
}

impl EvmEngineConfig {
    pub fn new(chain_id: ChainId) -> Self {
        Self {
            chain_id,
            rpc_origin: None,
        }
    }
}

impl Default for EvmEngineConfig {
    /// `chain_id` sentinel 0 = placeholder TIDAK VALID untuk pengiriman nyata; wajib diganti
    /// eksplisit dari konfigurasi ber-provenance (fail-closed). Skeleton menolak seluruh
    /// lifecycle, sehingga sentinel tidak pernah dipakai mengirim apa pun.
    fn default() -> Self {
        Self::new(ChainId(0))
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
    /// rpc_origin None — tanpa endpoint approved (ENV-03) → tidak boleh jaringan.
    NoRpcOrigin,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::NotImplemented => write!(
                f,
                "evm engine: lifecycle belum diimplementasikan (skeleton fail-closed)"
            ),
            EngineError::Disabled => write!(f, "evm engine: disabled (fail-closed)"),
            EngineError::InvalidIntent(s) => write!(f, "evm engine: intent tidak valid: {s}"),
            EngineError::NoRpcOrigin => write!(
                f,
                "evm engine: rpc_origin None — tidak ada endpoint approved (ENV-03)"
            ),
        }
    }
}

impl std::error::Error for EngineError {}

/// Intent eksekusi EVM dari control plane (belum berisi encoding nyata pada skeleton).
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

/// Referensi submission untuk rekonsiliasi (FR-09: simpan signature/hash + idempotency key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmissionRef {
    pub id: String,
}

/// Lifecycle EVM (§6.2/§6.3.8). Semua method pada skeleton → [`EngineError::NotImplemented`].
pub trait EngineLifecycle {
    fn plan(&self, intent: &ExecutionIntent) -> Result<Plan, EngineError>;
    fn simulate(&self, plan: &Plan) -> Result<SimReport, EngineError>;
    fn submit(&self, plan: &Plan) -> Result<SubmissionRef, EngineError>;
}

/// Satu-satunya impl pada skeleton: menolak seluruh lifecycle (fail-closed, tanpa jaringan).
pub struct StubEvmEngine;

impl EngineLifecycle for StubEvmEngine {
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
    fn config_default_has_no_rpc_origin() {
        let cfg = EvmEngineConfig::default();
        assert!(
            cfg.rpc_origin.is_none(),
            "TIDAK boleh ada URL default (ENV-03)"
        );
        assert_eq!(
            cfg.chain_id.0, 0,
            "sentinel chain id 0 — placeholder tidak valid"
        );
    }

    #[test]
    fn config_new_has_no_rpc_origin() {
        let cfg = EvmEngineConfig::new(ChainId(31_337)); // LABEL FIXTURE — bukan chain target owner
        assert!(cfg.rpc_origin.is_none());
        assert_eq!(cfg.chain_id.0, 31_337);
    }

    #[test]
    fn stub_engine_refuses_entire_lifecycle() {
        let engine = StubEvmEngine;
        let intent = ExecutionIntent {
            chain: ChainRef::Evm(ChainId(31_337)),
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
