//! RLP + transaksi EIP-1559 (type `0x02`), std-only.
//!
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8, §8.1 (format
//! transaksi EVM), FR-09 (idempotency key = hash transaksi), R1 (modul ini
//! hanya membentuk/menghitung; pengiriman ada di bridge).
//!
//! Tidak ada alamat live, tidak ada key. Hash yang ditandatangani dihitung di
//! sini; signature datang dari signer eksternal (bridge).

#![forbid(unsafe_code)]

use crate::keccak::{from_hex, keccak256, to_hex};

/// Item RLP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rlp {
    Bytes(Vec<u8>),
    List(Vec<Rlp>),
}

impl Rlp {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Rlp::Bytes(b) => encode_bytes(b),
            Rlp::List(items) => {
                let mut payload = Vec::new();
                for item in items {
                    payload.extend_from_slice(&item.encode());
                }
                let mut out = encode_header(payload.len(), 0xc0);
                out.extend_from_slice(&payload);
                out
            }
        }
    }
}

fn encode_header(len: usize, offset: u8) -> Vec<u8> {
    if len <= 55 {
        vec![offset + len as u8]
    } else {
        let len_bytes = be_bytes(len as u128);
        let mut out = vec![offset + 55 + len_bytes.len() as u8];
        out.extend_from_slice(&len_bytes);
        out
    }
}

fn encode_bytes(bytes: &[u8]) -> Vec<u8> {
    if bytes.len() == 1 && bytes[0] < 0x80 {
        return vec![bytes[0]];
    }
    let mut out = encode_header(bytes.len(), 0x80);
    out.extend_from_slice(bytes);
    out
}

/// Big-endian minimal (0 → kosong, sesuai RLP).
pub fn be_bytes(value: u128) -> Vec<u8> {
    let full = value.to_be_bytes();
    let first = full.iter().position(|b| *b != 0).unwrap_or(full.len());
    full[first..].to_vec()
}

/// Signature yang dikembalikan signer eksternal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub r: [u8; 32],
    pub s: [u8; 32],
    pub y_parity: u8,
}

impl Signature {
    /// Parse `{r,s,yParity}` hex dari bridge; `r`/`s` wajib 32 byte, `yParity` 0/1.
    pub fn from_hex_parts(r: &str, s: &str, y_parity: u64) -> Option<Self> {
        let r_bytes = from_hex(r)?;
        let s_bytes = from_hex(s)?;
        if r_bytes.len() != 32 || s_bytes.len() != 32 || y_parity > 1 {
            return None;
        }
        // r/s nol atau >= urutan kurva secp256k1 n tidak valid (fail-closed).
        const SECP256K1_N: &str =
            "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141";
        let n = from_hex(SECP256K1_N)?;
        if r_bytes.iter().all(|b| *b == 0)
            || s_bytes.iter().all(|b| *b == 0)
            || r_bytes.as_slice() >= n.as_slice()
            || s_bytes.as_slice() >= n.as_slice()
        {
            return None;
        }
        let mut r_out = [0u8; 32];
        let mut s_out = [0u8; 32];
        r_out.copy_from_slice(&r_bytes);
        s_out.copy_from_slice(&s_bytes);
        Some(Self {
            r: r_out,
            s: s_out,
            y_parity: y_parity as u8,
        })
    }
}

/// Transaksi EIP-1559 yang belum ditandatangani.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eip1559Tx {
    pub chain_id: u64,
    pub nonce: u128,
    pub max_priority_fee_per_gas: u128,
    pub max_fee_per_gas: u128,
    pub gas_limit: u128,
    /// Alamat 20 byte (tanpa hex).
    pub to: Vec<u8>,
    pub value: u128,
    pub data: Vec<u8>,
}

impl Eip1559Tx {
    fn fields(&self) -> Vec<Rlp> {
        vec![
            Rlp::Bytes(be_bytes(self.chain_id as u128)),
            Rlp::Bytes(be_bytes(self.nonce)),
            Rlp::Bytes(be_bytes(self.max_priority_fee_per_gas)),
            Rlp::Bytes(be_bytes(self.max_fee_per_gas)),
            Rlp::Bytes(be_bytes(self.gas_limit)),
            Rlp::Bytes(self.to.clone()),
            Rlp::Bytes(be_bytes(self.value)),
            Rlp::Bytes(self.data.clone()),
            Rlp::List(Vec::new()),
        ]
    }

    /// `keccak256(0x02 || rlp(fields))` — hash yang harus ditandatangani.
    pub fn signing_hash(&self) -> [u8; 32] {
        let mut payload = vec![0x02u8];
        payload.extend_from_slice(&Rlp::List(self.fields()).encode());
        keccak256(&payload)
    }

    /// Transaction hash untuk transaksi yang sudah ditandatangani.
    pub fn hash_with(&self, sig: &Signature) -> [u8; 32] {
        keccak256(&self.encode_signed(sig))
    }

    /// Raw transaksi siap `eth_sendRawTransaction` (tanpa `0x`).
    pub fn encode_signed(&self, sig: &Signature) -> Vec<u8> {
        let mut fields = self.fields();
        fields.push(Rlp::Bytes(vec![sig.y_parity]));
        fields.push(Rlp::Bytes(sig.r.to_vec()));
        fields.push(Rlp::Bytes(sig.s.to_vec()));
        let mut out = vec![0x02u8];
        out.extend_from_slice(&Rlp::List(fields).encode());
        out
    }

    /// Validasi bentuk sebelum ditandatangani (fail-closed).
    pub fn validate(&self) -> Result<(), TxError> {
        if self.chain_id == 0 {
            return Err(TxError::ZeroChainId);
        }
        if self.nonce > u64::MAX as u128
            || self.max_priority_fee_per_gas > u64::MAX as u128
            || self.max_fee_per_gas > u64::MAX as u128
            || self.gas_limit > u64::MAX as u128
            || self.value > u64::MAX as u128
        {
            return Err(TxError::ScalarOverflow);
        }
        if self.to.len() != 20 {
            return Err(TxError::BadRecipient);
        }
        if self.gas_limit == 0 {
            return Err(TxError::ZeroGas);
        }
        if self.max_fee_per_gas == 0 {
            return Err(TxError::ZeroFee);
        }
        if self.max_priority_fee_per_gas > self.max_fee_per_gas {
            return Err(TxError::PriorityAboveMaxFee);
        }
        if self.data.is_empty() {
            return Err(TxError::EmptyData);
        }
        Ok(())
    }

    /// Biaya maksimum transaksi (gas_limit × max_fee_per_gas), checked.
    pub fn max_cost(&self) -> Option<u128> {
        self.gas_limit.checked_mul(self.max_fee_per_gas)
    }
}

/// Kesalahan bentuk transaksi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxError {
    ZeroChainId,
    ScalarOverflow,
    BadRecipient,
    ZeroGas,
    ZeroFee,
    PriorityAboveMaxFee,
    EmptyData,
}

impl std::fmt::Display for TxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TxError::ZeroChainId => write!(f, "chain id nol"),
            TxError::ScalarOverflow => write!(f, "skalar melebihi u64"),
            TxError::BadRecipient => write!(f, "recipient harus 20 byte"),
            TxError::ZeroGas => write!(f, "gas limit nol"),
            TxError::ZeroFee => write!(f, "max fee per gas nol"),
            TxError::PriorityAboveMaxFee => write!(f, "priority fee melebihi max fee"),
            TxError::EmptyData => write!(f, "data kosong"),
        }
    }
}

impl std::error::Error for TxError {}

/// Calldata = selector (4 byte) + argumen ABI statis.
///
/// Hanya tipe yang dibutuhkan jalur flash-loan: `uint256` dan `address`.
pub enum AbiArg {
    Uint(u128),
    Address(Vec<u8>),
}

pub fn encode_call(selector: [u8; 4], args: &[AbiArg]) -> Result<Vec<u8>, TxError> {
    let mut out = Vec::with_capacity(4 + args.len() * 32);
    out.extend_from_slice(&selector);
    for arg in args {
        match arg {
            AbiArg::Uint(v) => {
                let mut word = [0u8; 32];
                let bytes = be_bytes(*v);
                word[32 - bytes.len()..].copy_from_slice(&bytes);
                out.extend_from_slice(&word);
            }
            AbiArg::Address(a) => {
                if a.len() != 20 {
                    return Err(TxError::BadRecipient);
                }
                let mut word = [0u8; 32];
                word[12..].copy_from_slice(a);
                out.extend_from_slice(&word);
            }
        }
    }
    Ok(out)
}

/// Hex → 4-byte selector.
pub fn parse_selector(text: &str) -> Option<[u8; 4]> {
    let bytes = from_hex(text)?;
    if bytes.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    out.copy_from_slice(&bytes);
    Some(out)
}

/// Hex → alamat 20 byte.
pub fn parse_address(text: &str) -> Option<Vec<u8>> {
    let bytes = from_hex(text)?;
    if bytes.len() != 20 {
        return None;
    }
    Some(bytes)
}

pub fn hex_of(bytes: &[u8]) -> String {
    to_hex(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rlp_encodes_single_byte_and_short_string() {
        assert_eq!(Rlp::Bytes(vec![0x7f]).encode(), vec![0x7f]);
        assert_eq!(Rlp::Bytes(vec![0x80]).encode(), vec![0x81, 0x80]);
        assert_eq!(Rlp::Bytes(b"dog".to_vec()).encode(), b"\x83dog".to_vec());
        assert_eq!(Rlp::List(vec![]).encode(), vec![0xc0]);
    }

    #[test]
    fn rlp_encodes_long_string_header() {
        let encoded = Rlp::Bytes(vec![0u8; 56]).encode();
        assert_eq!(encoded[0], 0xb8);
        assert_eq!(encoded[1], 56);
        assert_eq!(encoded.len(), 58);
    }

    #[test]
    fn big_endian_minimal() {
        assert_eq!(be_bytes(0), Vec::<u8>::new());
        assert_eq!(be_bytes(127), vec![0x7f]);
        assert_eq!(be_bytes(256), vec![0x01, 0x00]);
    }

    fn sample_tx() -> Eip1559Tx {
        Eip1559Tx {
            chain_id: 11155111,
            nonce: 7,
            max_priority_fee_per_gas: 1_000_000_000,
            max_fee_per_gas: 30_000_000_000,
            gas_limit: 250_000,
            to: vec![0x11; 20],
            value: 0,
            data: vec![0xaa, 0xbb, 0xcc, 0xdd],
        }
    }

    #[test]
    fn signing_hash_is_stable_and_domain_separated() {
        let tx = sample_tx();
        let a = hex_of(&tx.signing_hash());
        let b = hex_of(&sample_tx().signing_hash());
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);

        let mut other = sample_tx();
        other.chain_id = 1;
        assert_ne!(a, hex_of(&other.signing_hash()));
    }

    #[test]
    fn signed_encoding_has_type_prefix_and_matches_hash() {
        let tx = sample_tx();
        let sig = Signature {
            r: [0x01; 32],
            s: [0x02; 32],
            y_parity: 1,
        };
        let raw = tx.encode_signed(&sig);
        assert_eq!(raw[0], 0x02);
        assert_eq!(hex_of(&tx.hash_with(&sig)), hex_of(&keccak256(&raw)));
        assert!(raw.len() > tx.signing_hash().len());
    }

    #[test]
    fn validate_rejects_unsafe_shapes() {
        assert_eq!(sample_tx().validate(), Ok(()));

        let mut bad = sample_tx();
        bad.to.truncate(19);
        assert_eq!(bad.validate(), Err(TxError::BadRecipient));

        let mut bad = sample_tx();
        bad.gas_limit = 0;
        assert_eq!(bad.validate(), Err(TxError::ZeroGas));

        let mut bad = sample_tx();
        bad.max_fee_per_gas = 0;
        assert_eq!(bad.validate(), Err(TxError::ZeroFee));

        let mut bad = sample_tx();
        bad.max_priority_fee_per_gas = bad.max_fee_per_gas + 1;
        assert_eq!(bad.validate(), Err(TxError::PriorityAboveMaxFee));

        let mut bad = sample_tx();
        bad.data.clear();
        assert_eq!(bad.validate(), Err(TxError::EmptyData));

        let mut bad = sample_tx();
        bad.chain_id = 0;
        assert_eq!(bad.validate(), Err(TxError::ZeroChainId));

        let mut bad = sample_tx();
        bad.nonce = u64::MAX as u128 + 1;
        assert_eq!(bad.validate(), Err(TxError::ScalarOverflow));
    }

    #[test]
    fn signature_rejects_zero_and_curve_order() {
        let one = format!("0x{}", "11".repeat(32));
        let zero = format!("0x{}", "00".repeat(32));
        let n = "0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141";
        assert!(Signature::from_hex_parts(&one, &one, 0).is_some());
        assert!(Signature::from_hex_parts(&zero, &one, 0).is_none());
        assert!(Signature::from_hex_parts(&one, &zero, 1).is_none());
        assert!(Signature::from_hex_parts(n, &one, 0).is_none());
        assert!(Signature::from_hex_parts(&one, n, 0).is_none());
    }

    #[test]
    fn abi_words_are_left_padded_and_checked() {
        let data = encode_call(
            [0xde, 0xad, 0xbe, 0xef],
            &[AbiArg::Address(vec![0x22; 20]), AbiArg::Uint(0x0102)],
        )
        .expect("valid");
        assert_eq!(data.len(), 4 + 64);
        assert_eq!(&data[4..16], &[0u8; 12]);
        assert_eq!(data[16..36], [0x22u8; 20]);
        assert_eq!(data[4 + 32 + 30], 0x01);
        assert_eq!(data[4 + 32 + 31], 0x02);
        assert_eq!(
            encode_call([0; 4], &[AbiArg::Address(vec![0; 19])]),
            Err(TxError::BadRecipient)
        );
    }

    #[test]
    fn selector_and_address_parse_strictly() {
        assert_eq!(parse_selector("0xdeadbeef"), Some([0xde, 0xad, 0xbe, 0xef]));
        assert_eq!(parse_selector("0xdead"), None);
        assert_eq!(
            parse_address(&format!("0x{}", "11".repeat(20))).map(|a| a.len()),
            Some(20)
        );
        assert_eq!(parse_address("0x11"), None);
    }

    #[test]
    fn signature_parts_are_strict() {
        let r = "11".repeat(32);
        let s = "22".repeat(32);
        assert!(Signature::from_hex_parts(&r, &s, 0).is_some());
        assert!(Signature::from_hex_parts(&r, &s, 2).is_none());
        assert!(Signature::from_hex_parts("11", &s, 0).is_none());
    }

    #[test]
    fn max_cost_is_checked() {
        assert_eq!(
            sample_tx().max_cost(),
            Some(250_000u128 * 30_000_000_000u128)
        );
        let mut tx = sample_tx();
        tx.gas_limit = u128::MAX;
        tx.max_fee_per_gas = 2;
        assert_eq!(tx.max_cost(), None);
    }
}
