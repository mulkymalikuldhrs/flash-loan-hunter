//! flh-broadcaster — batas submission (FR-09) + ledger biaya append-only (FR-10, P-03).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`)
//! — §6.3.8 (Broadcaster: mencatat biaya, status, expiry, inclusion, error), §6.3.9,
//! FR-09 (submission/recovery: simpan signature/hash + idempotency key; tangani timeout,
//! duplicate, status belum final), FR-10 (audit log), P-03 (kegagalan tidak selalu gratis —
//! revert EVM tetap gas, transaksi Solana gagal tetap fee), §12.4.
//!
//! Desain fail-closed:
//! - Satu-satunya impl [`Submission`] adalah [`MockBroadcaster`] — TANPA jaringan, TANPA
//!   pengiriman nyata. Tidak ada endpoint, tidak ada alamat live di crate ini (§7.4, ENV-03).
//! - Broadcaster tidak pernah menandatangani (§8.1: signing hanya lewat komponen signing terpisah).
//! - [`CostLedger`] append-only: tidak ada API hapus/ubah; biaya Failure TETAP tercatat (P-03).

#![forbid(unsafe_code)]

use flh_domain::Amount;
use std::fmt;

/// Meniru `flh_telemetry::CorrelationId` (kontrak SPEC-CONTRACT: `struct CorrelationId(pub String)`).
/// Didefinisikan lokal karena dependency crate ini dibatasi pada `flh-domain` saja;
/// integrator dapat menyatukan tipe (re-export) tanpa perubahan perilaku.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrelationId(pub String);

/// Transaksi yang sudah ditandatangani oleh komponen signing terpisah (§8.1).
/// Broadcaster hanya meneruskan; tidak pernah menandatangani atau mengubah payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedTx {
    pub payload: Vec<u8>,
    pub correlation_id: CorrelationId,
}

/// Kegagalan submission (FR-09). Tidak ada variant "sukses tanpa id" — id wajib untuk rekonsiliasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubError {
    /// Submission dimatikan kebijakan/kill switch (fail-closed).
    Disabled,
    /// Timeout inclusion (P-02) — status belum pasti.
    Timeout,
    /// Status belum final (reorg, blockhash kedaluwarsa) — jangan dihitung profit (AC-ECON-02).
    NotFinal(String),
    /// Duplicate submission (FR-09) — jangan kirim ulang tanpa cek status.
    Duplicate(String),
    /// Ditolak oleh broadcaster/relay; alasan disanitasi oleh pemanggil bila berisi rahasia.
    Rejected(String),
}

impl fmt::Display for SubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubError::Disabled => write!(f, "submission disabled (fail-closed)"),
            SubError::Timeout => write!(f, "submission timeout (inclusion belum pasti)"),
            SubError::NotFinal(s) => write!(f, "status belum final: {s}"),
            SubError::Duplicate(s) => write!(f, "duplicate submission: {s}"),
            SubError::Rejected(s) => write!(f, "submission ditolak: {s}"),
        }
    }
}

impl std::error::Error for SubError {}

/// Batas submission (FR-09). Kontrak SPEC-CONTRACT: `fn submit(&self, tx: &SignedTx) -> Result<String, SubError>`.
pub trait Submission {
    /// Kirim transaksi yang sudah ditandatangani; kembalikan id/signature untuk rekonsiliasi.
    fn submit(&self, tx: &SignedTx) -> Result<String, SubError>;
}

/// FNV-1a 64-bit — hash deterministik std-only untuk idempotency key mock (FR-09).
/// HANYA untuk fixture/mock; bukan pengganti hash kriptografi pada produksi.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Satu-satunya impl [`Submission`] (kontrak): merekam transaksi, mengembalikan id
/// deterministik `mock-<seq>-<fnv1a(payload)>`, TANPA jaringan.
pub struct MockBroadcaster {
    recorded: std::cell::RefCell<Vec<SignedTx>>,
    counter: std::cell::Cell<u64>,
}

impl MockBroadcaster {
    pub fn new() -> Self {
        Self {
            recorded: std::cell::RefCell::new(Vec::new()),
            counter: std::cell::Cell::new(0),
        }
    }

    /// Salinan rekaman (append-only log in-memory). Tidak pernah mengosongkan rekaman.
    pub fn recorded(&self) -> Vec<SignedTx> {
        match self.recorded.try_borrow() {
            Ok(guard) => guard.clone(),
            Err(_) => Vec::new(),
        }
    }

    pub fn recorded_len(&self) -> usize {
        match self.recorded.try_borrow() {
            Ok(guard) => guard.len(),
            Err(_) => 0,
        }
    }
}

impl Default for MockBroadcaster {
    fn default() -> Self {
        Self::new()
    }
}

impl Submission for MockBroadcaster {
    fn submit(&self, tx: &SignedTx) -> Result<String, SubError> {
        let seq = self.counter.get();
        self.counter.set(seq.wrapping_add(1));
        let id = format!(
            "mock-{:04}-{:016x}",
            seq.wrapping_add(1),
            fnv1a64(&tx.payload)
        );
        // try_borrow_mut: tidak pernah panic (kebijakan §17.2 — no panic di library).
        match self.recorded.try_borrow_mut() {
            Ok(mut guard) => {
                guard.push(tx.clone());
                Ok(id)
            }
            Err(_) => Err(SubError::Rejected(
                "mock broadcaster sedang dipinjam; coba ulang (fail-closed, tanpa panic)"
                    .to_string(),
            )),
        }
    }
}

/// Jenis biaya yang dicatat ledger (P-03: biaya gagal adalah biaya nyata).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostKind {
    /// Gas EVM / compute + priority fee Solana.
    GasOrCompute,
    /// Biaya inclusion (tip/private routing, P-02).
    Inclusion,
    /// Biaya percobaan gagal (revert EVM tetap gas; Solana gagal tetap fee) — P-03.
    Failure,
    /// Flash-loan premium (Aave/Balancer/Kamino — nilai aktual, bukan asumsi; §12.4).
    Premium,
}

/// Satu entri biaya bertanda waktu (FR-10/P-03).
#[derive(Debug, Clone)]
pub struct CostEntry {
    pub ts_ms: u64,
    pub kind: CostKind,
    pub amount: Amount,
}

/// Ledger biaya append-only. Invariant: satu-satunya mutasi adalah [`CostLedger::append`];
/// tidak ada API hapus/timpa — entri lama tidak pernah berubah (FR-10).
#[derive(Debug, Default)]
pub struct CostLedger {
    entries: Vec<CostEntry>,
}

impl CostLedger {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Append murni: menambah entri, tidak menyentuh entri lain.
    pub fn append(&mut self, ts_ms: u64, kind: CostKind, amount: Amount) {
        self.entries.push(CostEntry {
            ts_ms,
            kind,
            amount,
        });
    }

    /// Akses baca-saja ke seluruh entri (urutan append dipertahankan).
    pub fn entries(&self) -> &[CostEntry] {
        &self.entries
    }

    /// Total biaya per jenis. `None` bila TIDAK ada entri ATAU desimal campur/overflow —
    /// fail-closed (§12.4: tidak ada default optimistis; penelepon menafsirkan None = unknown).
    pub fn total_for(&self, kind: CostKind) -> Option<Amount> {
        let mut matched = self.entries.iter().filter(|e| e.kind == kind);
        let first = matched.next()?;
        let mut raw = first.amount.raw();
        let decimals = first.amount.decimals();
        for e in matched {
            if e.amount.decimals() != decimals {
                return None;
            }
            raw = raw.checked_add(e.amount.raw())?;
        }
        Some(Amount::new(raw, decimals))
    }
}

/// Pembungkus submission dengan penekan duplikat (FR-09).
///
/// Aturan FR-09: transaksi yang sudah pernah dikirim tidak boleh dikirim ulang tanpa
/// mengecek statusnya. `IdempotencyGuard` menolak payload identik kedua kali dengan
/// [`SubError::Duplicate`] yang membawa id submission pertama.
///
/// Catatan: hash internal adalah FNV-1a 64-bit (std-only, deterministik) — memadai untuk
/// penekan duplikat dalam satu proses, **bukan** pengganti hash kriptografis produksi.
pub struct IdempotencyGuard<S: Submission> {
    inner: S,
    seen: std::cell::RefCell<Vec<(u64, String)>>,
}

impl<S: Submission> IdempotencyGuard<S> {
    /// Bungkus broadcaster dengan penekan duplikat.
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            seen: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// Id submission pertama untuk payload ini, bila pernah dikirim.
    pub fn recorded_id(&self, payload: &[u8]) -> Option<String> {
        let hash = fnv1a64(payload);
        match self.seen.try_borrow() {
            Ok(guard) => guard
                .iter()
                .find(|(h, _)| *h == hash)
                .map(|(_, id)| id.clone()),
            Err(_) => None,
        }
    }

    /// Jumlah payload unik yang sudah dikirim.
    pub fn len(&self) -> usize {
        match self.seen.try_borrow() {
            Ok(guard) => guard.len(),
            Err(_) => 0,
        }
    }

    /// `true` bila belum ada payload yang dikirim.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<S: Submission> Submission for IdempotencyGuard<S> {
    /// Kirim sekali; payload identik yang dikirim ulang → [`SubError::Duplicate`].
    fn submit(&self, tx: &SignedTx) -> Result<String, SubError> {
        let hash = fnv1a64(&tx.payload);
        match self.seen.try_borrow() {
            Ok(guard) => {
                if let Some((_, id)) = guard.iter().find(|(h, _)| *h == hash) {
                    return Err(SubError::Duplicate(id.clone()));
                }
            }
            Err(_) => {
                return Err(SubError::Rejected(
                    "idempotency guard busy (fail-closed)".to_string(),
                ))
            }
        }

        let id = self.inner.submit(tx)?;
        match self.seen.try_borrow_mut() {
            Ok(mut guard) => guard.push((hash, id.clone())),
            Err(_) => {
                return Err(SubError::Rejected(
                    "idempotency guard busy after submit (fail-closed)".to_string(),
                ))
            }
        }
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_submit_returns_id_and_records_tx() {
        let b = MockBroadcaster::new();
        let tx = SignedTx {
            payload: vec![0xde, 0xad, 0xbe, 0xef],
            correlation_id: CorrelationId("corr-1".to_string()),
        };
        let id = b.submit(&tx).expect("mock submit harus sukses");
        assert!(
            id.starts_with("mock-"),
            "id mock harus berprefiks mock-, dapat: {id}"
        );
        assert_eq!(b.recorded_len(), 1);
        let recorded = b.recorded();
        assert_eq!(recorded[0].payload, vec![0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(
            recorded[0].correlation_id,
            CorrelationId("corr-1".to_string())
        );
    }

    #[test]
    fn mock_ids_are_distinct_and_deterministic() {
        let b = MockBroadcaster::new();
        let tx = SignedTx {
            payload: vec![1, 2, 3],
            correlation_id: CorrelationId("c".to_string()),
        };
        let id1 = b.submit(&tx).expect("submit 1");
        let id2 = b.submit(&tx).expect("submit 2");
        assert_ne!(
            id1, id2,
            "dua submission mock wajib id berbeda (counter seq)"
        );
        // Deterministik: broadcaster baru + payload sama → hash sama.
        let b2 = MockBroadcaster::new();
        let id3 = b2.submit(&tx).expect("submit 3");
        assert_eq!(
            id1, id3,
            "payload sama + seq sama → idempotency key sama (FR-09)"
        );
    }

    #[test]
    fn ledger_append_is_pure_no_mutation_of_existing_entries() {
        let mut ledger = CostLedger::new();
        ledger.append(1_000, CostKind::GasOrCompute, Amount::new(500, 6));
        assert_eq!(ledger.entries().len(), 1);
        let first_raw = ledger.entries()[0].amount.raw();
        let first_ts = ledger.entries()[0].ts_ms;
        // Append kedua tidak boleh mengubah entri pertama.
        ledger.append(2_000, CostKind::Premium, Amount::new(70, 6));
        assert_eq!(ledger.entries().len(), 2);
        assert_eq!(ledger.entries()[0].amount.raw(), first_raw);
        assert_eq!(ledger.entries()[0].ts_ms, first_ts);
        assert_eq!(ledger.entries()[0].kind, CostKind::GasOrCompute);
        assert_eq!(ledger.entries()[1].kind, CostKind::Premium);
    }

    #[test]
    fn failure_cost_is_recorded_p03() {
        let mut ledger = CostLedger::new();
        // P-03: percobaan gagal tetap membayar — biaya Failure wajib masuk ledger.
        ledger.append(1_000, CostKind::Failure, Amount::new(21_000, 18));
        ledger.append(2_000, CostKind::Failure, Amount::new(21_000, 18));
        ledger.append(3_000, CostKind::GasOrCompute, Amount::new(1, 18));
        let failure_total = ledger
            .total_for(CostKind::Failure)
            .expect("total failure ada");
        assert_eq!(failure_total.raw(), 42_000);
        assert_eq!(failure_total.decimals(), 18);
        assert_eq!(
            ledger.total_for(CostKind::Inclusion),
            None,
            "tidak ada entri Inclusion → None (fail-closed, bukan nol optimistis)"
        );
    }

    #[test]
    fn ledger_total_fails_closed_on_mixed_decimals_or_empty() {
        let mut ledger = CostLedger::new();
        assert_eq!(
            ledger.total_for(CostKind::Premium),
            None,
            "ledger kosong → None"
        );
        ledger.append(1, CostKind::Premium, Amount::new(10, 6));
        ledger.append(2, CostKind::Premium, Amount::new(10, 18));
        assert_eq!(
            ledger.total_for(CostKind::Premium),
            None,
            "desimal campur → None (fail-closed)"
        );
    }
}

#[cfg(test)]
mod idempotency_tests {
    use super::*;

    fn tx(payload: &[u8]) -> SignedTx {
        SignedTx {
            payload: payload.to_vec(),
            correlation_id: CorrelationId("corr-idem".to_string()),
        }
    }

    #[test]
    fn duplicate_payload_is_rejected_with_first_id() {
        let guard = IdempotencyGuard::new(MockBroadcaster::new());
        let first = guard.submit(&tx(&[1, 2, 3])).expect("submission pertama");
        match guard.submit(&tx(&[1, 2, 3])) {
            Err(SubError::Duplicate(id)) => assert_eq!(id, first),
            other => panic!("harus Duplicate(id pertama), dapat {other:?}"),
        }
        assert_eq!(
            guard.len(),
            1,
            "payload duplikat tidak boleh tercatat dua kali"
        );
    }

    #[test]
    fn distinct_payloads_pass_and_are_all_recorded() {
        let guard = IdempotencyGuard::new(MockBroadcaster::new());
        let a = guard.submit(&tx(&[1])).expect("payload a");
        let b = guard.submit(&tx(&[2])).expect("payload b");
        assert_ne!(a, b);
        assert_eq!(guard.len(), 2);
        assert!(guard.recorded_id(&[1]).is_some());
        assert!(guard.recorded_id(&[9]).is_none());
    }

    #[test]
    fn empty_guard_reports_empty() {
        let guard = IdempotencyGuard::new(MockBroadcaster::new());
        assert!(guard.is_empty());
        assert_eq!(guard.len(), 0);
    }
}
