//! Tipe protokol, venue, route leg, snapshot, dan kandidat.
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §5 (matriks protokol), FR-02/P-07 (snapshot eksplisit), FR-03 (kandidat); kontrak
//! SPEC-CONTRACT.md (`ProtocolKind`, `VenueRef`, `RouteLeg`, `SnapshotRef`, `Candidate`).
//!
//! Catatan: semua alamat di tipe ini berasal dari fixture uji berlabel atau registry
//! yang sudah terverifikasi — crate ini tidak pernah memuat alamat live (§12.4, §6.3.2).

use crate::amount::Amount;
use crate::ids::{AssetId, ChainRef};

/// Jenis protokol yang dikenali (§5). `Unknown` menampung protokol lain secara eksplisit
/// (tidak pernah dipetakan diam-diam ke protokol yang sudah dikenal — fail-closed).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ProtocolKind {
    AaveV3,
    BalancerV2,
    UniswapV2,
    UniswapV3,
    Kamino,
    Solend,
    Unknown(String),
}

impl ProtocolKind {
    /// Encode kanonik untuk serializer KV (lowercase eksak; `unknown:<raw>` untuk
    /// varian [`ProtocolKind::Unknown`]).
    pub fn encode(&self) -> String {
        match self {
            ProtocolKind::AaveV3 => "aave-v3".to_string(),
            ProtocolKind::BalancerV2 => "balancer-v2".to_string(),
            ProtocolKind::UniswapV2 => "uniswap-v2".to_string(),
            ProtocolKind::UniswapV3 => "uniswap-v3".to_string(),
            ProtocolKind::Kamino => "kamino".to_string(),
            ProtocolKind::Solend => "solend".to_string(),
            ProtocolKind::Unknown(raw) => format!("unknown:{}", raw),
        }
    }

    /// Decode strict; token di luar daftar → `None` (fail-closed, tanpa normalisasi).
    pub fn decode(s: &str) -> Option<Self> {
        match s {
            "aave-v3" => Some(ProtocolKind::AaveV3),
            "balancer-v2" => Some(ProtocolKind::BalancerV2),
            "uniswap-v2" => Some(ProtocolKind::UniswapV2),
            "uniswap-v3" => Some(ProtocolKind::UniswapV3),
            "kamino" => Some(ProtocolKind::Kamino),
            "solend" => Some(ProtocolKind::Solend),
            _ => s
                .strip_prefix("unknown:")
                .map(|raw| ProtocolKind::Unknown(raw.to_string())),
        }
    }
}

/// Referensi venue deployment (protokol + alamat/pool/program). Pencocokan venue di
/// registry bersifat eksak terhadap kedua field.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VenueRef {
    pub protocol: ProtocolKind,
    pub address: String,
}

/// Satu langkah rute swap: venue, aset masuk, aset keluar, dan batas keluar minimum
/// (slippage guard; `min_out` wajib diisi oleh pembentuk rute).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteLeg {
    pub venue: VenueRef,
    pub from: AssetId,
    pub to: AssetId,
    pub min_out: Amount,
}

/// Referensi snapshot data pasar (FR-02/P-07): kandidat tanpa snapshot eksplisit
/// (chain, block/slot, waktu, provider) tidak valid.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SnapshotRef {
    pub chain: ChainRef,
    pub block_or_slot: u64,
    pub captured_at_ms: u64,
    pub provider: String,
}

/// Kandidat peluang flash loan (FR-03). Semua [`Amount`] di kandidat WAJIB memakai
/// satuan/decimals yang konsisten dengan [`Candidate::numeraire`] (perhitungan §4.1
/// pada satu numeraire eksplisit); validasi fail-closed dilakukan di
/// [`crate::costs::conservative_net_profit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub chain: ChainRef,
    pub route: Vec<RouteLeg>,
    pub principal: AssetId,
    pub principal_amount: Amount,
    pub est_repayment: Amount,
    pub est_net_profit: Amount,
    pub numeraire: AssetId,
    pub snapshot: SnapshotRef,
    pub created_at_ms: u64,
    pub expiry_ms: u64,
    pub source: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ChainId;

    #[test]
    fn protocol_kv_roundtrip() {
        let cases = [
            ProtocolKind::AaveV3,
            ProtocolKind::BalancerV2,
            ProtocolKind::UniswapV2,
            ProtocolKind::UniswapV3,
            ProtocolKind::Kamino,
            ProtocolKind::Solend,
            ProtocolKind::Unknown("x y=z".to_string()),
            ProtocolKind::Unknown(String::new()),
        ];
        for p in cases {
            let enc = p.encode();
            assert_eq!(ProtocolKind::decode(&enc), Some(p), "roundtrip `{}`", enc);
        }
    }

    #[test]
    fn protocol_decode_rejects_garbage() {
        for bad in ["", "aave", "aave-v2", "uniswap-v4", "KAMINO", "unknown"] {
            assert_eq!(ProtocolKind::decode(bad), None, "harus ditolak: `{}`", bad);
        }
        // prefix unknown tetap ditampung eksplisit
        assert_eq!(
            ProtocolKind::decode("unknown:"),
            Some(ProtocolKind::Unknown(String::new()))
        );
    }

    #[test]
    fn candidate_carries_snapshot_and_expiry() {
        let numeraire = AssetId {
            chain: ChainRef::Evm(ChainId(1)),
            address_or_mint: "0xTEST-NUMERAIRE-FIXTURE".to_string(),
            symbol: "TESTNUM".to_string(),
            decimals: 6,
        };
        let cand = Candidate {
            id: "cand-fixture-0001".to_string(),
            chain: ChainRef::Evm(ChainId(1)),
            route: Vec::new(),
            principal: numeraire.clone(),
            principal_amount: Amount::new(1_000, 6),
            est_repayment: Amount::new(1_005, 6),
            est_net_profit: Amount::new(5, 6),
            numeraire: numeraire.clone(),
            snapshot: SnapshotRef {
                chain: ChainRef::Evm(ChainId(1)),
                block_or_slot: 42,
                captured_at_ms: 1_700_000_000_000,
                provider: "fixture".to_string(),
            },
            created_at_ms: 1_700_000_000_000,
            expiry_ms: 1_700_000_030_000,
            source: "fixture-uji".to_string(),
        };
        assert_eq!(cand.snapshot.block_or_slot, 42);
        assert_eq!(cand.snapshot.provider, "fixture");
        assert!(cand.expiry_ms > cand.created_at_ms);
        assert_eq!(cand.principal, cand.numeraire);
    }
}
