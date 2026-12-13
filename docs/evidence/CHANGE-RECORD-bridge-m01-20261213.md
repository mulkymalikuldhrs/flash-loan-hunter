# CHANGE RECORD — FLH bridge M-01 quoting fix (2026-12-13)

**ID:** CR-FLH-20261213-02
**Status:** IMPLEMENTED local; uncommitted; not pushed. No live/deploy/mainnet/testnet/RPC/key change.
**Tanggal:** 2026-12-13.
**Sumber/otoritas:** blueprint v0.4; master plan `docs/plans/FLH-100-MASTER-PLAN.md`; audit 2026-12-13 (M-01); baseline 2026-12-13.

## 1. Masalah

M-01: `FLH_SIGNER_CMD` dibaca dengan `split(/\s+/)`. Jika path signer/node berisi spasi
(umum: `C:\Program Files\nodejs\node.exe`), argumen terpecah dan bridge gagal
memanggil signer. Bridge test 3/4; test signer gagal di
`tools/flh-bridge/test/bridge.test.mjs:114` dengan `undefined.r`.

Ini bug portability/arg quoting, bukan kegagalan kriptografi atau signer.

## 2. Perubahan

- `tools/flh-bridge/bridge.mjs`
  - Menambahkan parser `splitCommand` yang menangani tanda kutip ganda
    (`"`), tanpa shell/invasi.
  - `signWithExternal` memakai parser ini; command kosong atau kutip tidak
    konsisten ditolak fail-closed (`FLH_SIGNER_CMD tidak valid`).
  - Logika signer, whitelist RPC, timeout, dan output tetap tidak berubah.
- `tools/flh-bridge/test/bridge.test.mjs`
  - Test signer memakai temp directory ber-spasi dan mem-quote `process.execPath`
    serta path signer; test ini reproduksi bug lintas platform.
  - Test baru: kutip tidak konsisten ditolak.
- `tools/flh-bridge/README.md`
  - Dokumentasikan bahwa argumen `FLH_SIGNER_CMD` dengan spasi harus diapit
    tanda kutip dan bridge mem-parse tanpa shell.

## 3. Bukti verifikasi

- `node --test tools/flh-bridge/test/bridge.test.mjs`
  - 5 pass / 0 fail.
  - Termasuk path ber-spasi dan kutip tidak konsisten ditolak.
- `cargo test --offline --locked`
  - 270 passed / 0 failed; perubahan Node tidak mengubah Rust tests.
- `git diff --check` bersih (setelah edit; jalankan ulang sebelum commit/push).

## 4. Risiko/dampak

- Risiko rendah: hanya pemecahan argumen proses lokal; tidak menambah shell,
  URL, key, allowance, atau perubahan RPC/signer.
- Residual: parser tidak mendukung escape/glob di dalam argumen; jika signer
  butuh sintaks shell, jangan set `FLH_SIGNER_CMD` sebagai shell command —
  gunakan argumen eksplisit yang dapat di-parse. Test kutip tidak konsisten
  menjaga fail-closed.

## 5. Approval/rollback

- Approval: belum ada approval live; perubahan ini lokal dan tidak commit/push.
- Rollback: revert file `bridge.mjs`, test, dan README; tidak ada state eksternal.

## 6. Next

- Tutup M-01 di status dokumen terkini; pertahankan H-01..H-06 dan M-02..M-12
  terbuka/sebagian.
- Owner review lokal sebelum commit/push; live tetap terpisah dan butuh gate
  + approval eksplisit.