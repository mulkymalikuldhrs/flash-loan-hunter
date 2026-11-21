//! Identitas chain, cluster, dan asset.
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §6.2 (dua engine independen: EVM + Solana), §6.4; kontrak SPEC-CONTRACT.md (`ChainId`,
//! `Cluster`, `ChainRef`, `AssetId`, `Network`).
//!
//! Catatan: tidak ada default chain/cluster tersirat — semua identity eksplisit (fail-closed).
//! `encode`/`decode` dipakai serializer KV std-only (mis. flh-registry) dan mem-parse
//! secara strict: token tak dikenal → `None`.

/// ID chain EVM (chain id eksak; nilai nyata hanya melalui fixture uji berlabel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChainId(pub u64);

/// Cluster Solana (§6.2). Tidak ada mainnet tersirat sebagai default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cluster {
    MainnetBeta,
    Devnet,
    Testnet,
    Localnet,
}

impl Cluster {
    /// Token kanonik untuk serializer KV (lowercase eksak).
    pub const fn as_str(self) -> &'static str {
        match self {
            Cluster::MainnetBeta => "mainnet-beta",
            Cluster::Devnet => "devnet",
            Cluster::Testnet => "testnet",
            Cluster::Localnet => "localnet",
        }
    }

    /// Parse strict (cocok eksak, lowercase); `None` bila tidak dikenal (fail-closed).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "mainnet-beta" => Some(Cluster::MainnetBeta),
            "devnet" => Some(Cluster::Devnet),
            "testnet" => Some(Cluster::Testnet),
            "localnet" => Some(Cluster::Localnet),
            _ => None,
        }
    }
}

/// Referensi chain untuk snapshot, asset, dan kandidat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChainRef {
    Evm(ChainId),
    Solana(Cluster),
}

impl ChainRef {
    /// Encode kanonik: `evm:<chain_id>` atau `solana:<cluster>` (KV std-only).
    pub fn encode(&self) -> String {
        match self {
            ChainRef::Evm(id) => format!("evm:{}", id.0),
            ChainRef::Solana(c) => format!("solana:{}", c.as_str()),
        }
    }

    /// Decode strict: hanya format hasil [`ChainRef::encode`]; token tak dikenal,
    /// chain_id bukan digit murni, atau overflow u64 → `None` (fail-closed).
    pub fn decode(s: &str) -> Option<Self> {
        if let Some(rest) = s.strip_prefix("evm:") {
            if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                return rest
                    .parse::<u64>()
                    .ok()
                    .map(|id| ChainRef::Evm(ChainId(id)));
            }
            return None;
        }
        if let Some(rest) = s.strip_prefix("solana:") {
            return Cluster::parse(rest).map(ChainRef::Solana);
        }
        None
    }
}

/// Jaringan target transaksi (bentuk identik dengan [`ChainRef`]; dipakai layer
/// engine/signing sesuai kontrak). Dipisah agar maksimum semantik snapshot vs
/// target submission tetap eksplisit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Network {
    Evm(ChainId),
    Solana(Cluster),
}

/// Identitas aset: chain + alamat kontrak/mint + simbol + decimals.
///
/// Kesetaraan bersifat strict: dua `AssetId` dianggap sama HANYA bila keempat field
/// identik (mint sama dengan decimals/symbol berbeda = aset berbeda — fail-closed).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetId {
    pub chain: ChainRef,
    pub address_or_mint: String,
    pub symbol: String,
    pub decimals: u8,
}

impl AssetId {
    /// Aksesori kenyamanan `decimals` (ditambahkan FLH-02a; field tetap `pub` —
    /// keputusan kecil tercatat di laporan FLH-02a, tidak mengubah kontrak).
    pub fn decimals(&self) -> u8 {
        self.decimals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cluster_kv_roundtrip() {
        let all = [
            Cluster::MainnetBeta,
            Cluster::Devnet,
            Cluster::Testnet,
            Cluster::Localnet,
        ];
        for c in all {
            assert_eq!(Cluster::parse(c.as_str()), Some(c));
        }
        // token kanonik unik
        for a in 0..all.len() {
            for b in (a + 1)..all.len() {
                assert_ne!(all[a].as_str(), all[b].as_str());
            }
        }
        assert_eq!(Cluster::parse("mainnet"), None);
        assert_eq!(Cluster::parse("MAINNET-BETA"), None); // strict, tanpa normalisasi
    }

    #[test]
    fn chain_ref_encode_decode_roundtrip() {
        let cases = [
            ChainRef::Evm(ChainId(1)),
            ChainRef::Evm(ChainId(137)),
            ChainRef::Solana(Cluster::MainnetBeta),
            ChainRef::Solana(Cluster::Devnet),
        ];
        for c in cases {
            let enc = c.encode();
            assert_eq!(ChainRef::decode(&enc), Some(c), "roundtrip `{}`", enc);
        }
        assert_eq!(ChainRef::Evm(ChainId(1)).encode(), "evm:1");
        assert_eq!(
            ChainRef::Solana(Cluster::MainnetBeta).encode(),
            "solana:mainnet-beta"
        );
    }

    #[test]
    fn chain_ref_decode_rejects_garbage() {
        for bad in [
            "",
            "evm",
            "evm:",
            "evm:abc",
            "evm:+1",
            "evm:1x",
            "evm: 1",
            "evm:18446744073709551616",
            "solana",
            "solana:",
            "solana:nope",
            "solana:MAINNET-BETA",
            "btc:1",
            "EVM:1",
        ] {
            assert_eq!(ChainRef::decode(bad), None, "harus ditolak: `{}`", bad);
        }
    }

    #[test]
    fn asset_id_strict_equality() {
        let base = AssetId {
            chain: ChainRef::Evm(ChainId(1)),
            address_or_mint: "0xTEST-FIXTURE".to_string(),
            symbol: "TEST".to_string(),
            decimals: 6,
        };
        assert_eq!(base, base.clone());
        let mut diff_decimals = base.clone();
        diff_decimals.decimals = 18;
        assert_ne!(base, diff_decimals); // strict: decimals ikut dibandingkan
        let mut diff_chain = base.clone();
        diff_chain.chain = ChainRef::Solana(Cluster::Devnet);
        assert_ne!(base, diff_chain);
    }

    #[test]
    fn network_equality() {
        assert_eq!(Network::Evm(ChainId(137)), Network::Evm(ChainId(137)));
        assert_ne!(Network::Evm(ChainId(137)), Network::Evm(ChainId(1)));
        assert_eq!(
            Network::Solana(Cluster::Testnet),
            Network::Solana(Cluster::Testnet)
        );
    }
}
