# CHANGE RECORD — FLH executor M-10 shutdown control file (partial) (2026-12-14)

**ID:** CR-FLH-20261214-05
**Status:** IMPLEMENTED local (partial); uncommitted; not pushed. No live/deploy/mainnet/testnet/RPC/key/funds.
**Tanggal:** 2026-12-14.
**Sumber/otoritas:** master plan T1.4 (`runner.rs` signal/exit); audit M-10 (no graceful shutdown).

## 1. Masalah

T1.4 mensyaratkan berhenti halaman saat SIGTERM/SIGINT: tulis pending, hentikan loop,
dan exit code yang benar. Runner hanya punya kill switch file, batas siklus, dan
expired approval — tidak ada penanganan sinyal. Rust stable tidak punya API signal
aman tanpa dependensi/unsafe, sedangkan repo dikunci zero-dependency eksternal dan
`#![forbid(unsafe_code)]`.

## 2. Perubahan (partial — kontrol file, BUKAN sinyal OS)

`apps/executor/src/runner.rs`
- Menambah `FLH_SHUTDOWN_SWITCH` (opsional): path file kontrol dibaca ulang tiap siklus.
- `shutdown_control` memakai token pertama file (case-insensitive):
  - `shutdown`/`engaged`/`1`/`true` → `Stop`: log, cetak metrics, exit **0**.
  - `disengaged`/`continue`/`0`/`false`/`ok` → `Continue`: lanjut.
  - file hilang/tidak terbaca/tak diketahui → `Reconcile`: log, exit **4**
    (butuh reconcile/operator), tanpa sign/send.
- Env `FLH_SHUTDOWN_SWITCH` tidak diset → tidak ada kontrol shutdown (perilaku lama).
- Menambah unit test `shutdown_control_parsing_and_fail_closed`.

Tidak ada perubahan config, limit, allowlist, signer, jalur submit, atau policy.

## 3. Bukti verifikasi

- `cargo test -p flh-executor` → 51 passed / 0 failed (termasuk shutdown control).
- `cargo test --offline --locked` → 355 passed / 0 failed (46 result lines; 22 package).
- `./flh.sh gate` → exit 0 (dev+release, clippy `-D warnings`, fmt, bridge 11/11).
- Dinamik `FLH_SHUTDOWN_SWITCH=shutdown` + max cycles 5 → exit **0**, stop sebelum
  memproses intent (`LIVE STOP: shutdown requested`), tanpa sign/send.
- Dinamik kontrol `garbage` → exit **4**, log "tidak diketahui/tidak terbaca".
- Dinamik kontrol `disengaged owner note` → lanjut dan memproses 2 kandidat paper
  (`LIVE PLAN` ×2), exit **0**.

## 4. Risiko/dampak

- **Bukan setara SIGTERM/SIGINT.** Ini mekanisme kontrol file operasional; sinyal OS
  (termasuk console event Windows) masih tidak ditangani. Proses yang di-`kill` tetap
  bisa terputus tanpa graceful stop.
- File kontrol baru jadi bagian operasional: operator harus membuat/menghapusnya; file
  persisten bisa memicu stop saat restart kalau tidak disiapkan ulang.
- Fail-closed pada file rusak/hilang menghasilkan exit 4, bukan 0 — disengaja.
- Risiko rendah terhadap jalur submit: tidak ada side effect baru, hanya cek file tiap siklus.

## 5. Approval/rollback

- Approval: belum approval live; perubahan lokal, belum commit/push.
- Rollback: revert `runner.rs` (+ test); hapus pembacaan env/control file; tidak ada state eksternal.

## 6. Next

- Keputusan owner: menerima kontrol file sebagai mekanisme graceful-stop operasional,
  atau mengizinkan dependensi signal/unsafe (melanggar kontrak zero-dep/forbid unsafe
  saat ini) untuk sinyal penuh. Setelah itu H-02/H-04 dengan input pemilik.
- Live/mainnet tetap terpisah: butuh gate + approval eksplisit.