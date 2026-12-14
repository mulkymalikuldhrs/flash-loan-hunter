# CHANGE RECORD — FLH executor M-12 exit code (first + second pass) (2026-12-14)

**ID:** CR-FLH-20261214-04
**Status:** IMPLEMENTED local (second pass); uncommitted; not pushed. No live/deploy/mainnet/testnet/RPC/key/funds.
**Tanggal:** 2026-12-14.
**Sumber/otoritas:** master plan `docs/plans/FLH-100-MASTER-PLAN.md` (M-12, T1.4/T2.3); audit 2026-12-13 (M-12).

## 1. Masalah

M-12: exit code tidak mencerminkan reject/error. `runner::run_live` bisa menyelesaikan
siklus dengan satu atau beberapa `LiveError::Rejected` lalu return 0; kegagalan
accounting loss juga return 0. Karena itu CI/operator tidak dapat membedakan
"bersih", "ada reject kebijakan", dan "error/fail-closed" hanya dari exit code.

## 2. Perubahan

`apps/executor/src/runner.rs`
- Menambah helper `session_exit_code(error, rejected) -> i32`:
  0 = bersih, 2 = error/fail-closed, 3 = ada reject kebijakan (error menang).
- Menambah flag `session_rejected`; di-set di cabang `Err(LiveError::Rejected(_))`.
- Stop pakai helper: kill switch runtime, approval expiry, dan batas `FLH_MAX_CYCLES`.
- Kegagalan `record_loss` (failed submit dan no-receipt) kini return 2, bukan 0.
- Menambah unit test `session_exit_code_reflects_reject_and_error`.
- Menambah `const EXIT_RECONCILE = 4` untuk stop butuh reconcile.
- `Recovery::StopPending` dan budget loss persisten terlampaui → exit 4 (bukan 0).
- `check_replacement`: mismatch/hash hilang/tanpa metadata → `Err(4)`; query nonce
  gagal tetap `Err(2)`.
- Memperluas unit test: tiga kasus reconcile → 4, query error → 2.

Tidak ada perubahan config, limit, allowlist, signer, jalur submit, atau policy.

## 3. Bukti verifikasi

- `cargo test --offline --locked -p flh-executor` → 50 passed / 0 failed (termasuk test baru).
- `cargo test --offline --locked` → 354 passed / 0 failed (46 result lines; 22 package).
- `cargo fmt --all -- --check` → bersih; `cargo clippy --all-targets -- -D warnings` → bersih (via `./flh.sh gate`, exit 0).
- Dinamik reject: config fixture dengan `min_net_profit` dinaikkan, 2 intent paper,
  `FLH_MAX_CYCLES=1` → exit **3**, log `LIVE REJECT ... profit_below_minimum` (2 baris),
  ledger 2 baris `"outcome":"rejected"`.
- Dinamik bersih: paper normal (`FLH_MAX_CYCLES=1`) → exit **0**, ledger 4 baris
  `planned`/`planned_result`, tanpa sign/send.
- Dinamik pending: ledger berisi `planned` tanpa result → exit **4**, log
  `LIVE STOP: ledger pending ...; operator reconcile`, tanpa sign/send.
- `./flh.sh gate` → exit 0 (build/test dev+release, clippy, fmt, bridge 11/11, executor exit 2 default).

## 4. Risiko/dampak

- Risiko rendah: hanya pemetaan exit code dan satu flag sesi; tidak ada side effect baru.
- M-12 sudah memetakan in-loop dan stop awal (0/2/3/4). Residual: graceful
  shutdown SIGTERM/SIGINT (M-10) belum dan membatasi dependensi eksternal/unsafe
  (`#![forbid(unsafe_code)]`, zero-dep). H-02 (PnL/suber data) dan H-04
  (registry/oracle/ABI/slippage) tetap blocker owner/data.

## 5. Approval/rollback

- Approval: belum approval live; perubahan lokal, belum commit/push.
- Rollback: revert `runner.rs` (+ test); hilang helper/flag; tidak ada state eksternal.

## 6. Next

- Rencana graceful shutdown SIGTERM/SIGINT (M-10) — perlu keputusan dependensi/unsafe
  karena zero-dep + `#![forbid(unsafe_code)]`.
- Lalu H-02/H-04 setelah input pemilik (source PnL, registry/venue/ABI).
- Live/mainnet tetap terpisah: butuh gate + approval eksplisit.