//! Guard idempotency lintas jalur submission (FR-09) di jalur live.
//!
//! `GuardedBridge` memakai `flh_broadcaster::IdempotencyGuard` untuk menolak payload
//! identik yang dikirim ulang dalam satu proses (mis. retry/loop), sebelum
//! `send_raw` menyentuh RPC. Restart tetap aman lewat ledger (`resume_action`), bukan
//! guard in-memory ini.
//!
//! Catatan: hash guard adalah FNV-1a 64-bit (std-only, deterministik) — memadai untuk
//! penekan duplikat in-proses, bukan pengganti hash kriptografis produksi.

use std::sync::{Arc, Mutex, MutexGuard};

use flh_broadcaster::{CorrelationId, IdempotencyGuard, SignedTx, SubError, Submission};

use crate::bridge::{BridgeError, ChainBridge, Receipt};
use crate::keccak::{from_hex, to_hex};
use crate::tx::Signature;

/// Submission adapter yang menginjeksi `ChainBridge` ke guard broadcaster.
struct BridgeSubmission<C: ChainBridge> {
    inner: Arc<Mutex<C>>,
}

impl<C: ChainBridge> BridgeSubmission<C> {
    fn new(inner: Arc<Mutex<C>>) -> Self {
        Self { inner }
    }

    fn lock(&self) -> Result<MutexGuard<'_, C>, SubError> {
        self.inner
            .lock()
            .map_err(|_| SubError::Rejected("chain lock poison (fail-closed)".to_string()))
    }
}

impl<C: ChainBridge> Submission for BridgeSubmission<C> {
    fn submit(&self, tx: &SignedTx) -> Result<String, SubError> {
        let mut guard = self.lock()?;
        let raw = format!("0x{}", to_hex(&tx.payload));
        C::send_raw(&mut guard, &raw).map_err(|e| SubError::Rejected(e.to_string()))
    }
}

/// Chain bridge dengan penekan duplikat in-proses di jalur `send_raw`.
pub struct GuardedBridge<C: ChainBridge> {
    inner: Arc<Mutex<C>>,
    guard: IdempotencyGuard<BridgeSubmission<C>>,
}

impl<C: ChainBridge> GuardedBridge<C> {
    pub fn new(inner: C) -> Self {
        let inner = Arc::new(Mutex::new(inner));
        let submission = BridgeSubmission::new(inner.clone());
        let guard = IdempotencyGuard::new(submission);
        Self { inner, guard }
    }

    fn lock(&self) -> Result<MutexGuard<'_, C>, BridgeError> {
        self.inner
            .lock()
            .map_err(|_| BridgeError::Remote("chain lock poison (fail-closed)".to_string()))
    }
}

impl<C: ChainBridge> ChainBridge for GuardedBridge<C> {
    fn address(&mut self) -> Result<String, BridgeError> {
        self.lock()?.address()
    }

    fn nonce(&mut self, address: &str) -> Result<u128, BridgeError> {
        self.lock()?.nonce(address)
    }

    fn sign_hash(&mut self, hash: &[u8], chain_id: u64) -> Result<Signature, BridgeError> {
        self.lock()?.sign_hash(hash, chain_id)
    }

    fn send_raw(&mut self, raw_hex: &str) -> Result<String, BridgeError> {
        let bytes = from_hex(raw_hex).ok_or(BridgeError::BadResponse)?;
        let tx = SignedTx {
            payload: bytes,
            correlation_id: CorrelationId("live".to_string()),
        };
        match self.guard.submit(&tx) {
            Ok(id) => Ok(id),
            Err(SubError::Duplicate(id)) => Err(BridgeError::Remote(format!(
                "duplicate submission (fail-closed): {id}"
            ))),
            Err(SubError::Disabled) => Err(BridgeError::Remote(
                "submission disabled (fail-closed)".to_string(),
            )),
            Err(SubError::Timeout) => Err(BridgeError::Remote(
                "submission timeout (inclusion belum pasti)".to_string(),
            )),
            Err(SubError::NotFinal(reason)) => {
                Err(BridgeError::Remote(format!("status belum final: {reason}")))
            }
            Err(SubError::Rejected(reason)) => Err(BridgeError::Remote(reason)),
        }
    }

    fn chain_id(&mut self) -> Result<u64, BridgeError> {
        self.lock()?.chain_id()
    }

    fn nonce_tx(&mut self, nonce: u128) -> Result<Option<String>, BridgeError> {
        self.lock()?.nonce_tx(nonce)
    }

    fn receipt(&mut self, tx_hash: &str) -> Result<Option<Receipt>, BridgeError> {
        self.lock()?.receipt(tx_hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockChain {
        sends: std::cell::RefCell<Vec<String>>,
        address: String,
    }

    impl MockChain {
        fn new() -> Self {
            Self {
                sends: std::cell::RefCell::new(Vec::new()),
                address: "0x1111111111111111111111111111111111111111".to_string(),
            }
        }
    }

    impl ChainBridge for MockChain {
        fn address(&mut self) -> Result<String, BridgeError> {
            Ok(self.address.clone())
        }

        fn nonce(&mut self, _address: &str) -> Result<u128, BridgeError> {
            Ok(0)
        }

        fn sign_hash(&mut self, _hash: &[u8], _chain_id: u64) -> Result<Signature, BridgeError> {
            Err(BridgeError::BadSignature)
        }

        fn send_raw(&mut self, raw: &str) -> Result<String, BridgeError> {
            let n = self.sends.borrow().len() + 1;
            self.sends.borrow_mut().push(raw.to_string());
            Ok(format!("0x{n:x}"))
        }

        fn chain_id(&mut self) -> Result<u64, BridgeError> {
            Ok(1)
        }

        fn nonce_tx(&mut self, _nonce: u128) -> Result<Option<String>, BridgeError> {
            Ok(None)
        }

        fn receipt(&mut self, _tx_hash: &str) -> Result<Option<Receipt>, BridgeError> {
            Ok(None)
        }
    }

    #[test]
    fn guarded_bridge_dedups_identical_payload_before_send() {
        let mut guarded = GuardedBridge::new(MockChain::new());
        let first = guarded
            .send_raw("0xdead")
            .expect("kirim pertama harus sukses");
        assert_eq!(first, "0x1");
        let err = guarded
            .send_raw("0xdead")
            .expect_err("payload identik kedua kali harus ditolak");
        assert!(matches!(err, BridgeError::Remote(_)), "dapat: {err:?}");
        let different = guarded
            .send_raw("0xbeef")
            .expect("payload beda boleh dikirim");
        assert_eq!(different, "0x2", "duplicate tidak boleh menambah send");
    }
}
