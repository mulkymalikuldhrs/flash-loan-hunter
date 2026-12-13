# CHANGE RECORD — FLH executor H-01 runtime kill switch (2026-12-13)

**ID:** CR-FLH-20261213-03
**Status:** IMPLEMENTED local; uncommitted; not pushed. No live/deploy/mainnet/testnet/RPC/key/funds.
**Tanggal:** 2026-12-13.
**Sumber/otoritas:** blueprint v0.4; master plan `docs/plans/FLH-100-MASTER-PLAN.md`; audit 2026-12-13 (H-01); baseline 2026-12-13.

## 1. Masalah

H-01: `FLH_KILL_SWITCH` dibaca saat start (`main::load_kill_switch`), dan `runner::run_live`
memeriksa `kill.engaged` dari struktur memori. Menukar isi file kill saat proses jalan
tidak menghentikan signing/submission; operator harus kill proses. Ini melanggar FR-13
(operator dapat menghentikan pembuatan/signing/submission dengan satu kontrol).

## 2. Perubahan

- `apps/executor/src/runner.rs`
  - `run_live` menerima `kill_path: Option<&OsStr>`.
  - Setiap siklus memanggil `reload_kill_switch(path)`: baca ulang file, parse
    `guard::kill_switch_from_control`. Path hilang/tidak terbaca/None → engaged
    (fail-closed). Tidak ada fallback ke disengaged.
  - Loop memeriksa state baru setiap siklus; bila engaged, keluar 0 dengan pesan
    `LIVE STOP: kill switch engaged (runtime re-read).`.
  - Tambahkan pengulangan re-read kill switch di awal setiap iterasi intent (dialam
    loop `for line in text.lines()`): bila kill switch engaged sejak last siklus,
    stop sebelum memproses intent baru dan catat `LIVE STOP: kill switch engaged
    (pre-intent re-read).`.
  - Menambah unit test: baca ulang file berubah disengaged → engaged; path hilang/None → engaged.
  - Menambah unit test: penggantian file (atomic replace + removal) adalah fail-closed.
  - Menambah unit test: all kill switch verb states engaged/disengaged/unknown → engaged (fail-closed).
- `apps/executor/src/main.rs`
  - Membaca `FLH_KILL_SWITCH` ke `kill_path` dan meneruskannya ke `run_live`.
  - Preflight/start tetap memakai state awal; runtime memakai state terbaru.
- Tidak ada perubahan config, limit, allowlist, signer, atau jalur live/submit.

## 3. Bukti verifikasi

- `cargo test -p flh-executor --offline --locked` → 29 passed / 0 failed (termasuk 2 test reload).
- `cargo test --offline --locked` → 274 passed / 0 failed (46 test result lines; 270 baseline + 4 baru). Catatan 2026-12-13: setelah catatan ini, 7 test T1.1 journal ditambahkan; current 281/22 (lihat CHANGELOG/BASELINE).
- `cargo fmt --all -- --check` → bersih.
- `node --test tools/flh-bridge/test/bridge.test.mjs` → 5/5 (M-01 closed).
- Dinamik dry-run: config fixture native-18, intent `cand-1`, kill file awal `disengaged owner checked...`; executor menghasilkan `LIVE PLAN cand-1`, lalu file diubah menjadi `engaged operator test`; proses berhenti dengan
  `LIVE STOP: kill switch engaged (runtime re-read).` dan exit 0. Tanpa signing/sending.
  Skrip verifikasi: `h01_dynamic_test.py` (scratch, bukan artefak repo).

## 4. Risiko/dampak

- Risiko rendah: hanya baca ulang file kontrol lokal; tidak menambah shell, key, RPC, atau perubahan policy.
- Residual: kill switch masih file-based; bila file dihapus/diubah jadi tidak dikenal → engaged (fail-closed). Ketersediaan file jadi titik kegagalan; operasional butuh monitoring/backup kontrol. Tidak ada garanti latensi nol; ada interval poll (`FLH_POLL_MS`, default 1000 ms, minimum 100 ms).
- H-01 ditutup untuk runtime re-read; H-02..H-06 tetap terbuka. Shipping/profit masih NO-GO.

## 5. Approval/rollback

- Approval: belum approval live; perubahan lokal, belum commit/push.
- Rollback: revert `runner.rs`/`main.rs`; tes reload hilang; tidak ada state eksternal.

## 6. Next

- Owner review lokal; pertahankan H-02..H-06/M-02..M-12 terbuka/sebagian.
- Live/mainnet tetap terpisah, butuh gate + approval eksplisit.