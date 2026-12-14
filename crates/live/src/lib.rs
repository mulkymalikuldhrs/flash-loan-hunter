//! flh-live — jalur eksekusi live yang tetap fail-closed.
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa...`) §6.3.8, §6.3.9, §8.1,
//! FR-06/07/08/09/13, R1, R9.
//!
//! Pembagian tanggung jawab:
//! - crate ini membentuk dan menandatangani-hash transaksi EIP-1559, menegakkan
//!   gate, dan mencatat hasil;
//! - signer dan RPC hidup di proses terpisah (bridge) dan tidak pernah menjadi
//!   bagian dari workspace ini;
//! - tidak ada key, URL, atau alamat live di crate ini;
//! - tanpa `FLH_EXECUTOR_ENABLE` + config + kill switch, tidak ada yang berjalan.

#![forbid(unsafe_code)]

pub mod bridge;
pub mod guard_bridge;
pub mod intent;
pub mod json;
pub mod keccak;
pub mod ledger;
pub mod live;
pub mod tx;

pub use bridge::{BridgeError, ChainBridge, ProcessBridge, Receipt};
pub use guard_bridge::GuardedBridge;
pub use intent::parse_intent;
pub use json::Json;
pub use ledger::{
    reconcile_ledger, recover_ledger, resume_action, LedgerSummary, Recovery, ResumeAction,
};
pub use live::{
    append_ledger, build_tx, decide, execute, execute_with_ledger, idempotency_key, Intent,
    LiveError, Outcome, Reject,
};
pub use tx::{Eip1559Tx, Signature, TxError};
