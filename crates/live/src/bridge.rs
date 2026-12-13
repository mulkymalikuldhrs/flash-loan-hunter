//! Bridge proses terpisah: RPC + signer di luar repo.
//!
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8, §8.1 (signer terpisah,
//! key tidak pernah di crate ini), FR-08, R9.
//!
//! Crate ini **tidak** membuka socket, tidak memegang key, dan tidak tahu URL
//! RPC. Ia menulis satu baris JSON ke stdin proses bridge dan membaca satu
//! baris JSON dari stdout-nya. Bridge (Node) yang memegang allowlist endpoint
//! dan memanggil signer eksternal.

#![forbid(unsafe_code)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::json::{parse, Json};
use crate::keccak::to_hex;
use crate::tx::Signature;

/// Kesalahan bridge/signer. Pesan tidak pernah memuat URL atau isi key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeError {
    /// Proses bridge tidak bisa dijalankan.
    SpawnFailed,
    /// Pipe tertutup / proses mati.
    Closed,
    /// Baris balasan bukan JSON yang sah.
    BadResponse,
    /// Bridge melaporkan error (`error.message`).
    Remote(String),
    /// Signature tidak lengkap/format salah.
    BadSignature,
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BridgeError::SpawnFailed => write!(f, "bridge tidak bisa dijalankan"),
            BridgeError::Closed => write!(f, "bridge menutup pipe"),
            BridgeError::BadResponse => write!(f, "balasan bridge bukan JSON"),
            BridgeError::Remote(m) => write!(f, "bridge error: {m}"),
            BridgeError::BadSignature => write!(f, "signature dari signer tidak valid"),
        }
    }
}

impl std::error::Error for BridgeError {}

/// Bukti inklusi satu transaksi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub success: bool,
    pub gas_used: u128,
    pub effective_gas_price: u128,
}

/// Semua I/O yang dibutuhkan loop trading. Implementasi uji memakai struct palsu.
pub trait ChainBridge {
    /// Alamat signer (publik, bukan secret).
    fn address(&mut self) -> Result<String, BridgeError>;
    /// Nonce berikutnya untuk alamat tersebut (`pending`).
    fn nonce(&mut self, address: &str) -> Result<u128, BridgeError>;
    /// Minta signer eksternal menandatangani hash.
    fn sign_hash(&mut self, hash: &[u8], chain_id: u64) -> Result<Signature, BridgeError>;
    /// Kirim raw transaksi; kembalikan hash transaksi.
    fn send_raw(&mut self, raw_hex: &str) -> Result<String, BridgeError>;
    /// `None` = belum ada receipt.
    fn receipt(&mut self, tx_hash: &str) -> Result<Option<Receipt>, BridgeError>;
    /// Transaksi dengan nonce tersebut di blok pending/latest, atau `None`.
    /// Dipakai deteksi reorg/replacement: hash lama vs hash nonce baru.
    fn nonce_tx(&mut self, nonce: u128) -> Result<Option<String>, BridgeError>;
}

/// Klien JSON-lines ke proses bridge.
pub struct ProcessBridge {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl ProcessBridge {
    /// Jalankan `command` (dipisah spasi). Tanpa shell.
    pub fn spawn(command: &str) -> Result<Self, BridgeError> {
        let mut parts = command.split_whitespace();
        let program = parts.next().ok_or(BridgeError::SpawnFailed)?;
        let args: Vec<&str> = parts.collect();
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|_| BridgeError::SpawnFailed)?;
        let stdin = child.stdin.take().ok_or(BridgeError::SpawnFailed)?;
        let stdout = child.stdout.take().ok_or(BridgeError::SpawnFailed)?;
        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
        })
    }

    fn call(&mut self, method: &str, params: Json) -> Result<Json, BridgeError> {
        let id = self.next_id;
        self.next_id += 1;
        let request = Json::object(vec![
            ("id", Json::number(id)),
            ("method", Json::string(method)),
            ("params", params),
        ]);
        let line = request.to_string();
        self.stdin
            .write_all(line.as_bytes())
            .and_then(|_| self.stdin.write_all(b"\n"))
            .and_then(|_| self.stdin.flush())
            .map_err(|_| BridgeError::Closed)?;

        let mut response = String::new();
        let read = self
            .stdout
            .read_line(&mut response)
            .map_err(|_| BridgeError::Closed)?;
        if read == 0 {
            return Err(BridgeError::Closed);
        }
        let parsed = parse(response.trim()).map_err(|_| BridgeError::BadResponse)?;
        if let Some(error) = parsed.get("error") {
            let message = error
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or("unknown");
            return Err(BridgeError::Remote(message.to_string()));
        }
        Ok(parsed.get("result").cloned().unwrap_or(Json::Null))
    }
}

impl Drop for ProcessBridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl ChainBridge for ProcessBridge {
    fn address(&mut self) -> Result<String, BridgeError> {
        let result = self.call("address", Json::Object(Default::default()))?;
        result
            .as_str()
            .map(str::to_string)
            .ok_or(BridgeError::BadResponse)
    }

    fn nonce(&mut self, address: &str) -> Result<u128, BridgeError> {
        let result = self.call(
            "nonce",
            Json::object(vec![("address", Json::string(address))]),
        )?;
        result.as_u128().ok_or(BridgeError::BadResponse)
    }

    fn sign_hash(&mut self, hash: &[u8], chain_id: u64) -> Result<Signature, BridgeError> {
        let result = self.call(
            "sign_hash",
            Json::object(vec![
                ("hash", Json::string(format!("0x{}", to_hex(hash)))),
                ("chainId", Json::number(chain_id)),
            ]),
        )?;
        let r = result.get("r").and_then(Json::as_str);
        let s = result.get("s").and_then(Json::as_str);
        let y = result.get("yParity").and_then(Json::as_u128);
        match (r, s, y) {
            (Some(r), Some(s), Some(y)) => {
                Signature::from_hex_parts(r, s, y as u64).ok_or(BridgeError::BadSignature)
            }
            _ => Err(BridgeError::BadSignature),
        }
    }

    fn send_raw(&mut self, raw_hex: &str) -> Result<String, BridgeError> {
        let result = self.call(
            "send_raw",
            Json::object(vec![("raw", Json::string(raw_hex))]),
        )?;
        result
            .as_str()
            .map(str::to_string)
            .ok_or(BridgeError::BadResponse)
    }

    fn nonce_tx(&mut self, nonce: u128) -> Result<Option<String>, BridgeError> {
        let result = self.call(
            "nonce_tx",
            Json::object(vec![("nonce", Json::number(nonce))]),
        )?;
        if matches!(result, Json::Null) {
            return Ok(None);
        }
        result
            .as_str()
            .map(str::to_string)
            .map(Some)
            .ok_or(BridgeError::BadResponse)
    }

    fn receipt(&mut self, tx_hash: &str) -> Result<Option<Receipt>, BridgeError> {
        let result = self.call(
            "receipt",
            Json::object(vec![("hash", Json::string(tx_hash))]),
        )?;
        if matches!(result, Json::Null) {
            return Ok(None);
        }
        let success = result
            .get("status")
            .and_then(Json::as_u128)
            .map(|v| v == 1)
            .ok_or(BridgeError::BadResponse)?;
        let gas_used = result
            .get("gasUsed")
            .and_then(Json::as_u128)
            .ok_or(BridgeError::BadResponse)?;
        let effective_gas_price = result
            .get("effectiveGasPrice")
            .and_then(Json::as_u128)
            .ok_or(BridgeError::BadResponse)?;
        Ok(Some(Receipt {
            success,
            gas_used,
            effective_gas_price,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_rejects_empty_command() {
        assert_eq!(
            ProcessBridge::spawn("").err(),
            Some(BridgeError::SpawnFailed)
        );
    }

    #[test]
    fn spawn_failure_is_not_panic() {
        assert_eq!(
            ProcessBridge::spawn("/nonexistent/flh-bridge-xyz").err(),
            Some(BridgeError::SpawnFailed)
        );
    }

    #[test]
    fn closed_bridge_is_reported_not_panicked() {
        let mut bridge = ProcessBridge::spawn("true").expect("true tersedia");
        // `true` langsung keluar tanpa membaca stdin: tulis gagal atau EOF.
        let err = bridge.nonce("0xabc").unwrap_err();
        assert!(
            matches!(err, BridgeError::Closed | BridgeError::Remote(_)),
            "unexpected: {err:?}"
        );
    }
}
