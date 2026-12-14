# Runbook: Pending / Duplicate / NoReceipt (paper scope)

## Gejala dan arti
- `LIVE PENDING … no-receipt`: transaksi mungkin sudah masuk tapi receipt
  belum muncul dalam batas polling. Loss dicatat konservatif sebesar
  maks biaya transaksi (`gas_limit × max_fee_per_gas`) — jangan anggap gratis.
- `LIVE STOP: ledger pending …`: intent dengan idempotency key yang sama
  sudah punya `planned`/`error` tanpa hasil. Kirim ulang diblokir
  (anti blind-resend, H-03).
- Intent sama dengan field berubah menghasilkan idempotency key baru,
  tetapi `intent_id` lama yang sudah submitted/pending tetap menahan
  resend (kedua identifier dicatat di ledger).

## Langkah operator
1. Jangan jalankan instance kedua dengan ledger/intent yang sama.
2. Cek status receipt di chain untuk hash terkait sebelum tindakan apa pun.
3. Bila receipt sukses tapi PnL aset tidak diketahui, catat sebagai
   `pnl_unknown` — jangan mengarang angka profit (blocker data H-02).
4. Bila receipt tidak kunjung muncul, biarkan status pending; loss
   konservatif tetap tercatat di budget harian.

## Verifikasi perilaku
- `cargo test --offline --locked -p flh-live` (uji crash matrix,
  duplicate/reorg, no-receipt di `crates/live/src/live.rs` dan ledger).
