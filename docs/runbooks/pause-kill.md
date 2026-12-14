# Runbook: Pause / Kill Switch (paper scope)

Status: runbook operator untuk jalur paper/dry-run dan gate executor yang
terverifikasi di repo. Aktivasi live/mainnet tetap NO-GO sampai gate
blueprint + keputusan owner terpenuhi (lihat `docs/EVIDENCE.md`).

## Kapan dipakai
- Dugaan anomali data/biaya, insiden provider, atau sekadar menghentikan loop.

## Langkah
1. Tulis file kontrol kill switch (path di env `FLH_KILL_SWITCH`) berisi:
   `engaged <alasan singkat>` — loop membaca ulang file ini **setiap siklus**;
   file hilang/tidak terbaca juga dianggap engaged (fail-closed). Log:
   `LIVE STOP: kill switch engaged (runtime re-read).`
2. Untuk menjalankan lagi, tulis `disengaged <catatan approver>`
   (catatan wajib; `disengaged` tanpa catatan dianggap engaged).
3. Jangan pernah menonaktifkan kill switch untuk “memaksa” kandidat lolos;
   gate lain (limit, freshness, expiry) tetap menolak secara independen.

## Verifikasi perilaku
- `cargo test --offline --locked -p flh-executor` (uji kontrol di
  `apps/executor/src/guard.rs` dan re-read loop di `runner.rs`).
