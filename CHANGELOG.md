# Changelog — Flash Loan Hunter (artefak repositori)

Format: Keep a Changelog (ringkas). Bahasa Indonesia.

**Ruang lingkup changelog:** file ini HANYA melacak artefak repositori. Kebijakan changelog proyek tetap pada blueprint v0.4 §22 (entri 0.1–0.4) — source of truth tunggal per §12.13. Entri di bawah tidak mengubah kebijakan blueprint dan tidak membuat aturan baru (R8).

## [0.2.0] - 2026-11-25

### Added

- Gate kesiapan live di `flh-executor`: parser konfigurasi operator (`--preflight`, 14 pemeriksaan) + `FLH_KILL_SWITCH` sebagai sumber kontrol kill switch runtime (FR-13) yang sebelumnya belum tersambung.
- `DailyLossBudget` menegakkan `daily_loss_limit` (rollover harian UTC) dan `slippage_bps`/`within_slippage` menegakkan `max_slippage_bps` — dua limit yang pada 0.1.0 dinyatakan "ditegakkan di luar gate".
- `IdempotencyGuard` di `flh-broadcaster`: payload identik yang dikirim ulang → `SubError::Duplicate(id pertama)` (FR-09).
- `docs/EVIDENCE.md`: konsolidasi rencana kerja, rilis 0.1.0, template release §18.2, dan kesiapan live menjadi satu dokumen.

### Changed

- `docs/evidence/WORK-PLAN.md`, `RELEASE-0.1.0.md`, dan `RELEASE-TEMPLATE.md` dilebur **verbatim** ke `docs/EVIDENCE.md` (isi tidak hilang); `docs/evidence/SPEC-CONTRACT.md` tetap di tempatnya karena dirujuk 15 file sumber.
- `apps/executor` menambah path-dependency workspace `flh-domain` + `flh-risk-policy`; `Cargo.lock` diperbarui dan tetap **0 dependency eksternal**.

### Verified

- `cargo test --offline` = **232 passed / 0 failed** (207 baseline + 25 baru); clippy `-D warnings` bersih; `cargo fmt --check` bersih.
- Perilaku executor terverifikasi 6 kasus: default exit 2, enable tanpa kontrol kill exit 2, kill engaged exit 2, kill disengaged exit 0, preflight NOT READY exit 2, preflight READY exit 0.

### Not changed

- Tidak ada signing, broadcast, key, endpoint jaringan, atau perubahan angka ambang/kebijakan risiko. R1 dan R9 tetap berlaku.

## [Unreleased]

### Evidence (tanpa perubahan kode)

- Eksekusi publikasi (mandat owner 2026-11-23, kredensial dipulihkan): **Codeberg user/org + GitLab DONE** — repo dibuat public dengan deskripsi + 10 topics, `main` (c8f60383) + tag `v0.1.0` dipush, terverifikasi (GitLab id 89334116: tag→c9b83c61, blueprint embed sha256 MATCH; Codeberg: ls-remote anonim `main c8f60383` + `v0.1.0 6383b261`). **GitHub (user mulkymalikuldhaher + org dhaher-labs) BLOCKED**: 4 token fine-grained yang diberikan ditolak API (401 Bad credentials; api.github.com reachable unauth 200) → perlu token baru dari owner. Tanpa perubahan kode; token hanya di memori; tanpa force-push.
- Kelengkapan publikasi (mandat owner 2026-11-23): README +bagian "Ekosistem Dhaher Labs" (kuta-ecosystem, DhaherOS, Flash Loan Hunter; referensi lanskap [500 AI Agent Projects](https://github.com/ashishpatel26/500-AI-Agents-Projects), bukan afiliasi); blueprint v0.4 ditanam verbatim di `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md` (sha256 `993903aa…` terverifikasi identik) sehingga navigasi source-of-truth valid di remote — referensi `../upload/` di README/AGENTS/WORK-PLAN diperbaiki; `scripts/push_flh.sh` direkonstruksi (create repo + deskripsi + topics + push main & tag + ls-remote verify, 5 remote; token dibaca dari file creds runtime ke memori saja, output scrubbed, tanpa force-push). Tanpa perubahan kode.
- Audit recheck penuh vs blueprint (sha256 terverifikasi identik): 0 temuan KRITIS. Perbaikan conformance: manifest release dilengkapi field §18.2 (commit sha, digest artefak, change record, konfigurasi non-secret, target chain "none", approver), narasi status WORK-PLAN disinkronkan, provenance §18.1 di 21 manifest member, marker [52] verbatim di AGENTS.md, navigasi README +§18/§22/§23/§24 dan koreksi L0–L4. Kill switch runtime (FR-13) tetap owner-gated.
- Re-verifikasi gerbang penuh dari kondisi bersih (`cargo clean` → build/test/clippy/fmt `--offline`, toolchain 1.100.0 di-reinstall): hasil **identik** — 207 passed / 0 failed, clippy `-D warnings` bersih, fmt bersih, executor exit-2 by default, scanner reject-all fail-closed, greps kepatuhan R1–R10 bersih.
- Persiapan publikasi mirror 5 remote per mandat pemilik 2026-11-23 (GitLab + GitHub user/org + Codeberg user/org): 5 remote bernama ditambah ke repo lokal (URL bersih, tanpa token) + scripts/push_flh.sh (create repo platform + deskripsi + topics, push main & tag v0.1.0, ls-remote verify; token hanya di memori, tanpa force-push). JUJUR: eksekusi push BELUM terjadi pada saat entri ini — kredensial platform (credentials/creds.txt) hilang dari sandbox dan repo platform belum ada (probe publik 404); push dijalankan begitu kredensial dipulihkan. Tanpa perubahan kode.

### Planned — BLOCKED menunggu keputusan owner (ADR)

- Adapter pilot (satu chain, satu protocol/market, satu strategi) — **BLOCKED** menunggu ADR-002/003 (+ verifikasi deployment on-chain).
- Live ingestion — **BLOCKED** menunggu ADR-008 (allowlist provider RPC/AI oleh owner). Sampai itu: ingestion hanya fixture/replay offline.

## [0.1.0] - 2026-11-22

### Added

- Paket perencanaan: work breakdown 21 task + ledger (kini `docs/EVIDENCE.md` §2), `docs/decisions/ADR-001-012-DRAFT-PACK.md` (12 keputusan terbuka, status proposed), `docs/evidence/SPEC-CONTRACT.md` (kontrak API antar-crate), `AGENTS.md` (verbatim §7.4).
- Workspace skeleton 19 crate + 2 apps (FLH-02) per struktur §6.4 — status build: **terverifikasi** (gerbang penuh `--offline` lulus; bukti: [docs/EVIDENCE.md](docs/EVIDENCE.md) §3).
- Dokumentasi & aset: `README.md`, `docs/assets/banner.svg` + `docs/assets/banner.png` (banner animasi SMIL + fallback statis), `docs/diagrams/flow-diagram.html` + `docs/assets/flow-diagram.png` (diagram alur §6.1/§6.3), template release manifest §18.2 (kini `docs/EVIDENCE.md` §4).
- Cron konsolidasi (ENV-02, kuota cron terbatas): `flh-driver-6h` (driver task), `flh-audit-daily` (audit kepatuhan R1–R10), `flh-progress-daily` (digest progres).

### Catatan kejujuran

- Build/test/clippy/fmt skeleton **terverifikasi** pada level skeleton (207 tests, 0 dep eksternal, `--offline`). Ini BUKAN verifikasi protokol/on-chain, BUKAN audit, dan BUKAN klaim profit.
- Verifikasi bersifat sandbox-lokal (ENV-01 bergantung keberadaan toolchain di lingkungan kerja; pin versi eksak dijadwalkan FLH-V1). Setiap run driver mengulang gerbang agar klaim tetap dapat direproduksi.
- Keputusan angka ambang, chain/venue/strategi, provider, signer, dan pendanaan tetap menunggu owner (WORK-PLAN §10; ADR pack) — agen tidak mengisinya.
