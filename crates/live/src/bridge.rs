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

use std::io::{BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};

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

/// Parse chain id dari respons bridge (hex "0x..", decimal, atau envelope {result}).
fn parse_chain_id(result: &Json) -> Option<u64> {
    if let Some(s) = result.as_str() {
        let t = s.trim();
        if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
            return u64::from_str_radix(hex, 16).ok();
        }
        return t.parse::<u64>().ok();
    }
    if let Some(n) = result.as_u128() {
        return u64::try_from(n).ok();
    }
    result.get("result").and_then(parse_chain_id)
}

/// Semua I/O yang dibutuhkan loop trading. Implementasi uji memakai struct palsu.
pub trait ChainBridge {
    /// Alamat signer (publik, bukan secret).
    fn address(&mut self) -> Result<String, BridgeError>;
    /// Chain ID yang dilaporkan bridge (untuk binding terhadap intent).
    fn chain_id(&mut self) -> Result<u64, BridgeError>;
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
    lines: std::sync::mpsc::Receiver<String>,
    read_timeout: std::time::Duration,
    next_id: u64,
    expected_signer: Option<String>,
}

/// Timeout baca respons per panggilan: env `FLH_BRIDGE_TIMEOUT_MS`
/// (samakan dengan bridge Node), invalid/hilang → 20000ms.
fn bridge_timeout_ms(value: Option<&str>) -> u64 {
    value.and_then(|v| v.parse().ok()).unwrap_or(20_000)
}

fn bridge_read_timeout() -> std::time::Duration {
    let ms = bridge_timeout_ms(std::env::var("FLH_BRIDGE_TIMEOUT_MS").ok().as_deref());
    std::time::Duration::from_millis(ms.max(1))
}

/// Tokenizer command sadar-kutip (konsisten dengan bridge Node): argumen
/// berkutip/spasi tetap satu token; kutip tak tertutup → `None`.
fn split_command(command: &str) -> Option<Vec<String>> {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in command.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started || !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if quoted {
        return None;
    }
    if started || !cur.is_empty() {
        tokens.push(cur);
    }
    Some(tokens)
}

fn is_tx_hash(s: &str) -> bool {
    let hex = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or("");
    hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())
}

impl ProcessBridge {
    /// Jalankan `command` (tokenizer sadar-kutip). Tanpa shell.
    pub fn spawn(command: &str) -> Result<Self, BridgeError> {
        let mut parts = split_command(command).ok_or(BridgeError::SpawnFailed)?;
        if parts.is_empty() {
            return Err(BridgeError::SpawnFailed);
        }
        let program = parts.remove(0);
        let args = parts;
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| BridgeError::SpawnFailed)?;
        let stdin = child.stdin.take().ok_or(BridgeError::SpawnFailed)?;
        let stdout = child.stdout.take().ok_or(BridgeError::SpawnFailed)?;
        // Reader thread: baca baris di thread terpisah agar panggilan bisa
        // timeout (bridge hang tidak menggantung executor selamanya).
        let (tx, rx) = std::sync::mpsc::sync_channel::<String>(16);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut raw: Vec<u8> = Vec::new();
                match std::io::BufRead::read_until(&mut reader, b'\n', &mut raw) {
                    Ok(0) => break,
                    Ok(_) => {
                        if raw.len() > 2_000_000 {
                            break;
                        }
                        match String::from_utf8(raw) {
                            Ok(s) => {
                                if tx.send(s).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            lines: rx,
            read_timeout: bridge_read_timeout(),
            next_id: 1,
            expected_signer: None,
        })
    }

    /// Set alamat signer expected (publik). Bila `Some`, `address()` menolak bila beda.
    pub fn set_expected_signer(&mut self, addr: Option<String>) {
        self.expected_signer = addr;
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

        let response = match self.lines.recv_timeout(self.read_timeout) {
            Ok(line) => line,
            Err(_) => return Err(BridgeError::Closed),
        };
        if response.trim().is_empty() {
            return Err(BridgeError::Closed);
        }
        let parsed = parse(response.trim()).map_err(|_| BridgeError::BadResponse)?;
        if parsed.get("id").and_then(Json::as_u128) != Some(id as u128) {
            return Err(BridgeError::BadResponse);
        }
        if let Some(error) = parsed.get("error") {
            let message = error
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or("unknown");
            return Err(BridgeError::Remote(message.to_string()));
        }
        parsed
            .get("result")
            .cloned()
            .ok_or(BridgeError::BadResponse)
    }
}

impl Drop for ProcessBridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn normalize_address(value: &str) -> Option<String> {
    let t = value.trim();
    // `0x` opsional: config executor menyimpan alamat tanpa `0x` (lihat
    // `normalize_address` di flh-executor), bridge melaporkan dengan `0x`.
    let h = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if h.len() != 40 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(h.to_ascii_lowercase())
}

fn ensure_expected_signer(actual: &str, expected: Option<&str>) -> Result<(), BridgeError> {
    let Some(exp) = expected else {
        return Ok(());
    };
    let exp_n = normalize_address(exp)
        .ok_or_else(|| BridgeError::Remote("signer address konfigurasi tidak valid".to_string()))?;
    let act_n = normalize_address(actual)
        .ok_or_else(|| BridgeError::Remote("signer address tidak valid".to_string()))?;
    if act_n != exp_n {
        return Err(BridgeError::Remote(
            "signer address mismatch (fail-closed)".to_string(),
        ));
    }
    Ok(())
}

impl ChainBridge for ProcessBridge {
    fn address(&mut self) -> Result<String, BridgeError> {
        let result = self.call("address", Json::Object(Default::default()))?;
        let addr = result
            .as_str()
            .map(str::to_string)
            .ok_or(BridgeError::BadResponse)?;
        if normalize_address(&addr).is_none() {
            return Err(BridgeError::BadResponse);
        }
        ensure_expected_signer(&addr, self.expected_signer.as_deref())?;
        Ok(addr)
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
                let y64 = u64::try_from(y).map_err(|_| BridgeError::BadSignature)?;
                Signature::from_hex_parts(r, s, y64).ok_or(BridgeError::BadSignature)
            }
            _ => Err(BridgeError::BadSignature),
        }
    }

    fn send_raw(&mut self, raw_hex: &str) -> Result<String, BridgeError> {
        let result = self.call(
            "send_raw",
            Json::object(vec![("raw", Json::string(raw_hex))]),
        )?;
        let hash = result
            .as_str()
            .map(str::to_string)
            .ok_or(BridgeError::BadResponse)?;
        if !is_tx_hash(&hash) {
            return Err(BridgeError::BadResponse);
        }
        Ok(hash)
    }

    fn chain_id(&mut self) -> Result<u64, BridgeError> {
        let result = self.call("chain_id", Json::Object(Default::default()))?;
        parse_chain_id(&result).ok_or(BridgeError::BadResponse)
    }

    fn nonce_tx(&mut self, nonce: u128) -> Result<Option<String>, BridgeError> {
        let result = self.call(
            "nonce_tx",
            Json::object(vec![("nonce", Json::number(nonce))]),
        )?;
        if matches!(result, Json::Null) {
            return Ok(None);
        }
        let hash = result
            .as_str()
            .map(str::to_string)
            .ok_or(BridgeError::BadResponse)?;
        if !is_tx_hash(&hash) {
            return Err(BridgeError::BadResponse);
        }
        Ok(Some(hash))
    }

    fn receipt(&mut self, tx_hash: &str) -> Result<Option<Receipt>, BridgeError> {
        let result = self.call(
            "receipt",
            Json::object(vec![("hash", Json::string(tx_hash))]),
        )?;
        if matches!(result, Json::Null) {
            return Ok(None);
        }
        let success = match result.get("status").and_then(Json::as_u128) {
            Some(1) => true,
            Some(0) => false,
            _ => return Err(BridgeError::BadResponse),
        };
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
        // `true` tidak ada di Windows; `cmd /C exit 0` efeknya sama: proses keluar seketika.
        let command = if cfg!(windows) {
            "cmd /C exit 0"
        } else {
            "true"
        };
        let mut bridge = ProcessBridge::spawn(command).expect("perintah keluar-seketika tersedia");
        // `true` langsung keluar tanpa membaca stdin: tulis gagal atau EOF.
        let err = bridge.nonce("0xabc").unwrap_err();
        assert!(
            matches!(err, BridgeError::Closed | BridgeError::Remote(_)),
            "unexpected: {err:?}"
        );
    }

    #[test]
    fn parse_chain_id_accepts_hex_and_envelope() {
        let hex = crate::json::parse("\"0x1\"").expect("json");
        assert_eq!(parse_chain_id(&hex), Some(1));
        let hex2 = crate::json::parse("\"0xaa\"").expect("json");
        assert_eq!(parse_chain_id(&hex2), Some(170));
        let env = crate::json::parse(r#"{"result":"0x2"}"#).expect("json");
        assert_eq!(parse_chain_id(&env), Some(2));
        // String desimal tanpa 0x adalah desimal, bukan hex.
        let dec = crate::json::parse("\"11155111\"").expect("json");
        assert_eq!(parse_chain_id(&dec), Some(11_155_111));
        let dec_env = crate::json::parse(r#"{"result":"42"}"#).expect("json");
        assert_eq!(parse_chain_id(&dec_env), Some(42));
    }

    #[test]
    fn split_command_handles_quotes_and_rejects_unterminated() {
        assert_eq!(
            split_command("node bridge.mjs").expect("ok"),
            vec!["node".to_string(), "bridge.mjs".to_string()]
        );
        assert_eq!(
            split_command("\"C:\\Program Files\\node.exe\" bridge.mjs").expect("ok"),
            vec![
                "C:\\Program Files\\node.exe".to_string(),
                "bridge.mjs".to_string()
            ]
        );
        assert!(split_command("\"unterminated").is_none());
        assert_eq!(split_command("").expect("kosong"), Vec::<String>::new());
        assert_eq!(bridge_timeout_ms(None), 20_000);
        assert_eq!(bridge_timeout_ms(Some("250")), 250);
        assert_eq!(bridge_timeout_ms(Some("abc")), 20_000);
        assert!(is_tx_hash(&format!("0x{}", "ab".repeat(32))));
        assert!(!is_tx_hash("0x1234"));
        assert!(!is_tx_hash(&"ab".repeat(32)));
    }
}

#[cfg(test)]
mod signer_pin_tests {
    use super::*;

    #[test]
    fn signer_pin_enforces_expected_address() {
        assert!(ensure_expected_signer("0x1111111111111111111111111111111111111111", None).is_ok());
        assert!(ensure_expected_signer(
            "0x1111111111111111111111111111111111111111",
            Some("0x1111111111111111111111111111111111111111")
        )
        .is_ok());
        let err = ensure_expected_signer(
            "0x1111111111111111111111111111111111111111",
            Some("0x2222222222222222222222222222222222222222"),
        )
        .expect_err("signer beda harus ditolak");
        assert!(matches!(err, BridgeError::Remote(_)), "dapat: {err:?}");
        assert!(
            ensure_expected_signer("0x1111111111111111111111111111111111111111", Some("bad"))
                .is_err()
        );
        // Expected tanpa `0x` (format simpan config executor) harus diterima.
        assert!(ensure_expected_signer(
            "0x1111111111111111111111111111111111111111",
            Some("1111111111111111111111111111111111111111")
        )
        .is_ok());
    }
}
