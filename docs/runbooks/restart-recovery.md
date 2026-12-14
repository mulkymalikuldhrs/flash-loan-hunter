# Runbook: Restart / Recovery Ledger (paper scope)

Status: perilaku terverifikasi dari kode (`crates/live/src/ledger.rs`,
`apps/executor/src/runner.rs`). Bukan prosedur live.

## Yang terjadi saat executor mulai
1. Ledger dibaca dulu (`recover_ledger`):
   - Resume: tidak ada pending/invalid → loop jalan.
   - StopPending: ada `planned`/`error` tanpa hasil → `LIVE STOP … tanpa blind resend; operator reconcile`, exit 0. **Jangan hapus baris ledger untuk “memaksa” jalan.**
   - Refuse: ada baris invalid → exit 2.
   - File ledger hilang → dianggap ledger kosong baru (Resume).
2. Replacement/reorg check: submit terbaru dalam jendela 120 detik dicek
   ulang ke chain (nonce→hash). Hash beda/hilang/metadata kurang → STOP
   sebelum intent baru diproses.
3. Loss budget harian dipulihkan dari sidecar `<ledger>.loss`
   (harian UTC + limit harus sama; sidecar korup → STOP fail-closed).

## Operator reconcile (pending)
- Tentukan status akhir dari bukti chain (receipt) di luar program.
- Jangan menulis baris `submitted` manual tanpa bukti hash receipt.
- Baris `planned_result` hanya untuk dry-run (tanpa tanda tangan/kirim).

## Verifikasi perilaku
- `cargo test --offline --locked -p flh-live` (uji ledger/recovery di
  `crates/live/src/ledger.rs`) dan `-p flh-executor` (uji sidecar/runner).
