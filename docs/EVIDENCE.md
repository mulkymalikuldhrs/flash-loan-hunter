# FLH — Evidence tunggal (rencana, rilis, kesiapan live)

- **Status:** dokumen bukti konsolidasi; diperbarui 2026-12-14 dengan baseline 270/22, current 355/22 (2 test H-01 + 7 test T1.1 journal + 4 test ledger T1.2 + 1 test idempotency T1.2 + 3 test crash matrix T1.2 + 2 test duplicate/reorg T1.2 + 1 test resume action T1.2 + 1 test crash before sign T1.2 + 1 test ledger write failure T1.2 + 1 test runner helper T1.2 + 1 test rejected logging T1.2 + 2 test run_live bridge T1.2 + 2 test boundary T1.2 + 2 test H-03 executor T1.2 + 1 test guard in-proses T1.2 + 1 test preflight pin T1.2 + 1 test H-02 missing data + 3 test H-04 decimals + 3 test H-04 identity/timing/limits + 2 test H-04 integration rejection + 1 test recover missing ledger + 7 test drawdown port QNA + 1 test config max_drawdown + 1 test dry-run default + 1 test zero-address intent + 5 test reconciliation spec + 5 test executor hardening + 6 test live hardening + 1 test telemetry + 1 test preflight-intent parity + 2 test live ledger hardening + 1 test discovery arbitrase lintas-venue + 1 test M-12 exit code + 1 test M-10 shutdown control), H-01 closed, H-02..H-06/M-01..M-12, master plan, dan penilaian shipping/profit readiness.
**Provenance:** blueprint v0.4 (sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`).
Blue print tetap source of truth tunggal (§12.13); dokumen ini tidak membuat aturan baru dan tidak
mengubah kebijakan risiko. Isi bagian 2–4 dipindahkan **verbatim** dari file asalnya agar tidak ada
informasi yang hilang.

**Peta dokumen setelah konsolidasi:**

| Dokumen | Isi |
|---|---|
| `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md` | Source of truth (verbatim, hash-pinned) |
| `docs/evidence/SPEC-CONTRACT.md` | Kontrak API antar-crate (dirujuk 15 file sumber) |
| `docs/decisions/ADR-001-012-DRAFT-PACK.md` | 12 keputusan terbuka (status proposed) |
| `docs/plans/FLH-100-MASTER-PLAN.md` | Master plan 100% / shipping candidate / profit readiness |
| `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md` | Audit 2026-12-13: H-01..H-06/M-01..M-12, baseline 270/22, drift docs; catatan post-audit M-01/H-01 |
| `docs/evidence/BASELINE-2026-12-13.md` | Baseline reproducible 2026-12-13 (270/22 sebelum 2 test H-01; baseline 311/22) |
| `docs/EVIDENCE.md` | **Dokumen ini** — rencana kerja, rilis 0.1.0, kesiapan live |

---

## 1. Kesiapan live (live readiness)

# Live readiness — apa yang sudah ditegakkan, apa yang belum

**Tanggal:** 2026-11-25 · **Provenance:** blueprint v0.4 (`993903aa…`) §6.4, §7.1, §8, §10, §12.4, FR-07/09/13.
**Status:** gate kesiapan live **terimplementasi dan terverifikasi offline**. Eksekusi live (signing +
broadcast) **TIDAK ada di repo ini** dan tidak boleh diklaim ada (R1, §8.1).

Dokumen ini menggantikan catatan "kill switch runtime belum tersambung" pada `apps/executor/src/main.rs`
versi 0.1.0 dan mengisi dua limit yang sebelumnya dinyatakan "ditegakkan di luar gate".

## 1. Ringkasan status

| Komponen | Status (2026-12-13) | Bukti |
|---|---|---|
| Kill switch runtime (FR-13) | **Runtime re-read (H-01 fixed 2026-12-13)** — `FLH_KILL_SWITCH` dibaca ulang setiap siklus; hilang/tidak terbaca → engaged fail-closed | `runner.rs:reload_kill_switch`, `main.rs` path; 2 unit test; dynamic plan→stop; H-01 closed; M-01 separate |
| Limit kerugian harian (`daily_loss_limit`) | **Partial** — `DailyLossBudget` dipanggil (observe/remaining) + sidecar persistensi `loss_today` lintas restart + rollover UTC hari (+2 test); ledger mencatat `cost_raw`/`success` sebenarnya (`kind=submitted`) + `pnl_unknown:true`; success-but-loss (PnL aset) data-blocker: bridge receipt tidak mengirim `realized_deltas` yang butuh `flh-reconciliation` — tidak difake; pre-sign error non-NoReceipt belum diakunasi | `guard.rs:90-188`, `live.rs` ledger, `runner.rs` H-02; H-02 partial |
| Batas slippage (`max_slippage_bps`) | **Didefinisikan, belum dipanggil di `decide`** — helper ada, tapi live tidak memakainya | `live.rs:131-227`; `guard.rs:193-209`; H-04 |
| Penekan submission duplikat (FR-09) | **Executor menolak replan/resend via `resume_action` (+2 test)**; broadcaster `IdempotencyGuard` wired di runner via `GuardedBridge` (in-proses); restart via ledger `resume_action` | `crates/broadcaster/src/lib.rs:209-254` (tests only) + `crates/live/src/live.rs` guard; H-03 partial; restart replan intent |
| Konfigurasi live bertipe (limit, approval, signer, RPC) | **Tersedia** — parser strict, tanpa echo nilai | `apps/executor/src/config.rs`, 10 unit test |
| Checklist pra-aktivasi (`--preflight`) | **Tersedia** - 16 pemeriksaan, exit 0 hanya bila semua lulus; tapi bisa READY dengan config yang live reject (H-04) | `guard::preflight`, 5 unit test; `:6` 14/14 PASS; live `:6` REJECT |
| Signing transaksi | **Tidak ada** — `NoopSigner` selalu menolak (§8.1) | `crates/signing-interface` |
| Broadcast on-chain | **Tidak ada** — hanya `MockBroadcaster`, tanpa jaringan | `crates/broadcaster` |
| Ingesti RPC live | **Tidak ada** — fixture/replay offline saja (ENV-03) | `crates/ingestion` |
| Adapter protokol pilot | **BLOCKED** — menunggu ADR-002/003 + verifikasi deployment | `docs/decisions/ADR-001-012-DRAFT-PACK.md` |
| Audit/audit pihak ketiga | **Belum ada** | — |

**Status dokumen:** README/CHANGELOG/EVIDENCE lama menyimpan 207/21 dan 232/21; actual 2026-12-14 **355/22** (20 crate + 2 apps); baseline 270/22 sebelum penambahan test H-01/T1.1. H-01 closed; H-02..H-06/M-02..M-12; M-01 closed; shipping candidate dan profit-ready **NO-GO**. Lihat `docs/plans/FLH-100-MASTER-PLAN.md` dan `BASELINE-2026-12-13.md`.

Kesimpulan jujur: repo ini **siap sebagai gate dan rangka kerja**, belum siap sebagai bot trading
live. Jarak yang tersisa bukan kode di repo ini, melainkan keputusan owner + komponen di luar repo
(§4).

## 2. Perubahan yang ditegakkan

### 2.1 Kill switch sebagai kontrol runtime

Sebelumnya `main.rs` menulis `let kill_engaged = false;` dengan catatan bahwa integrator wajib
menyambungkan kontrol kill sebelum aktivasi apa pun. Sekarang:

- Path diambil dari `FLH_KILL_SWITCH`.
- Isi file: baris pertama non-komentar.
  - `disengaged <catatan approver>` → tidak engaged; catatan wajib (FR-10).
  - `engaged [alasan]` → engaged.
  - kosong, tidak dikenal, atau `disengaged` tanpa catatan → **engaged** (fail-closed).
- File hilang/tidak terbaca → engaged.
- Tanpa `FLH_KILL_SWITCH`, executor menolak aktivasi (`kill switch control not configured`),
  walau config dan flag enable ada.

Isi file kontrol tidak pernah dicetak atau disalin ke alasan (R9).

### 2.2 Budget kerugian harian

`DailyLossBudget` mencatat kerugian nyata (termasuk kegagalan yang tetap berbiaya, P-03) dan menolak
begitu akumulasi melewati `daily_loss_limit`. Limit berasal dari konfigurasi operator, bukan dari
kode (§12.4). Rollover per hari UTC; `decimals` limit dan nilai kerugian wajib sama.

### 2.3 Batas slippage

`slippage_bps(expected_out, min_out)` menghitung slippage dari nilai fixed-point `RouteLeg::min_out`
dan `within_slippage` membandingkannya dengan `max_slippage_bps`. Input tidak masuk akal
(`min_out > expected_out`, `expected_out == 0`, `decimals` berbeda) ditolak.

### 2.4 Penekan submission duplikat

`IdempotencyGuard<S: Submission>` membungkus broadcaster dan mengembalikan
`SubError::Duplicate(id_pertama)` untuk payload yang sama. Hash internal FNV-1a 64-bit hanya untuk
penekan duplikat satu proses, bukan pengganti hash kriptografis.

## 3. Cara memakai

```bash
# 1. Tulis konfigurasi operator (nilai contoh BUKAN rekomendasi)
cat > live.conf <<'EOF'
policy.enabled = true
policy.min_net_profit = 1000000:6
policy.max_gas_or_compute = 2000000:6
policy.daily_loss_limit = 100000000:6
policy.max_slippage_bps = 50
policy.max_drawdown_bps = 1000
policy.freshness_limit_ms = 2000
live.approval_id = ADR-XXX
live.approval_expires_ms = 4102444800000
live.signer_endpoint = unix:///run/flh-signer.sock
live.rpc_endpoint_id = allowlist-id
EOF

# 2. Tulis kontrol kill switch
printf 'disengaged <catatan approver>\n' > kill.txt

# 3. Periksa checklist (exit 0 hanya bila 16/16 lulus)
FLH_EXECUTOR_CONFIG=live.conf FLH_EXECUTOR_ENABLE=1 \
FLH_KILL_SWITCH=kill.txt cargo run --offline -p flh-executor -- --preflight

# 4. Gate start (tetap tanpa signing/broadcast)
FLH_EXECUTOR_CONFIG=live.conf FLH_EXECUTOR_ENABLE=1 \
FLH_KILL_SWITCH=kill.txt cargo run --offline -p flh-executor
```

Kode keluar: `0` = gate mengizinkan (tetap tanpa aksi live), `2` = ditolak (fail-closed).

## 4. Yang harus disediakan owner sebelum trading live

Semua item di bawah **tidak** dapat dipenuhi dari dalam repo ini dan tidak diisi oleh agen:

1. **ADR** untuk chain, venue, strategi pilot, angka ambang, dan pemilik risiko (§13).
2. **Signer proses terpisah** yang memegang key; repo ini tidak memuat key dan tidak boleh memuatnya
   (§8.1, R9).
3. **Endpoint RPC allowlist** (ID, bukan URL bebas).
4. **Pendanaan fee** dan batas kerugian yang disetujui.
5. **Adapter pilot terverifikasi** (status `verified-onchain`/`staging-tested`), bukan `Unsupported`.
6. **Audit** dan **canary/approval manusia** sesuai §10.
7. **Kewajiban hukum/pajak** di yurisdiksi operator.
8. **Dependency keputusan** bila ingin signing/broadcast nyata di dalam Rust: saat ini workspace
   zero-dependency (ENV-04) sehingga client EVM/Solana memerlukan ADR dependency + akses crates.io.

Sampai kedelapan item itu ada, pernyataan yang benar adalah: **gate siap, eksekusi live belum ada.**

## 5. Bukti verifikasi (2026-12-13)

| Pemeriksaan | Hasil (2026-12-13) |
|---|---|
|| `cargo test --offline --locked` | **353 passed / 0 failed** dev dan release (22 package; 0 ignored/skipped); baseline 270 sebelum 2 test H-01 + 7 test T1.1 journal + 4 test ledger T1.2 + 1 test idempotency T1.2 + 3 test crash matrix T1.2 + 2 test duplicate/reorg T1.2 + 1 test resume action T1.2 + 1 test crash before sign T1.2 + 1 test ledger write failure T1.2 + 1 test H-02 missing data + 3 test H-04 decimals + 3 test H-04 identity/timing/limits + 2 test H-04 integration rejection + 1 test recover missing ledger + 7 test drawdown port QNA + 1 test config max_drawdown + 1 test dry-run default + 1 test zero-address intent + 5 test reconciliation spec + 5 test executor hardening + 6 test live hardening + 1 test telemetry + 1 test preflight-intent parity + 2 test live ledger hardening + 1 test discovery arbitrase lintas-venue |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | bersih |
| `cargo fmt --all -- --check` | bersih |
| Dependency eksternal | **0** (`Cargo.lock` 22 paket `flh-*`) |
| Default tanpa env | `EXECUTOR REFUSED: disabled-by-default` → exit 2 |
| Config + enable tanpa kontrol kill | `EXECUTOR REFUSED: kill switch control not configured` → exit 2 |
| Kill switch `engaged` | `EXECUTOR REFUSED: kill switch engaged (FR-13)` → exit 2 |
| Kill switch `disengaged` + config lengkap | `EXECUTOR START PERMITTED (readiness gate only)` → exit 0 |
| `--preflight` tanpa env | `NOT READY - 15 pemeriksaan gagal` → exit 2 |
| `--preflight` config `:6` lengkap | `READY` → exit 0, **tetapi** live `:6` REJECT `native_decimals,daily_loss_limit` (H-04) |
| Live dry-run `:18` + fresh intent | `LIVE PLAN ... max_cost=500000000000000 (tidak ditandatangani)` |
| Bridge unit tests | **5 pass / 0 fail** (M-01 closed: `SIGNER_CMD` quoted args, path ber-spasi, fail-closed kutip tidak konsisten) |
| H-01 dynamic | Dinamik dry-run: `LIVE PLAN cand-1` setelah snapshot/budget valid, lalu `FLH_KILL_SWITCH` diubah ke `engaged` saat proses jalan → `LIVE STOP: kill switch engaged (runtime re-read).`; 2 unit test reload; exit 0, tanpa signing/sending. Tidak lagi "tidak merespons engage mid-run" |
| H-02 pre-send error | `see-stderr`, `cost_raw:0`; post-send loss/NoReceipt statis/partial |
| H-03 restart | replan intent sama; dua baris `planned` |
| H-04/H-05/H-06 | Confirmed static/dynamic; H-06 docs drift 207/232/270/22 |

Tidak ada transaksi, key, atau panggilan jaringan yang dijalankan pada verifikasi ini. Baseline detail: `BASELINE-2026-12-13.md`; audit: `FLH-AUDIT-REPORT-2026-12-13.md`; master plan: `docs/plans/FLH-100-MASTER-PLAN.md`.

---

## 2. Work plan (verbatim dari docs/evidence/WORK-PLAN.md)

# FLASH LOAN HUNTER — Work Plan Pelaksanaan Pembangunan

**Status:** Paket perencanaan implementasi. File ini **BUKAN** source of truth dan **tidak mendefinisikan kebijakan baru**.
**Otoritas tunggal:** `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md` (salinan embed verbatim; sumber owner sandbox `upload/`) v0.4 (2026-11-22) — sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`, 971 baris, dibaca penuh tanpa skip.
**Fungsi file ini** (sah per §18.1 — "file implementasi... harus menunjuk versi dokumen ini dan tidak boleh membuat aturan berbeda"): (1) work breakdown ber-trace, (2) model delegasi, (3) jadwal + cron, (4) ledger status task. Semua aturan tetap di blueprint; §12.13 tetap berlaku — jika file ini bertentangan dengan blueprint, **blueprint yang menang**.

---

## 0. Ringkasan eksekutif

Blueprint v0.4 adalah dokumen rancangan (bukan implementasi). Perencanaan ini menerjemahkan §9/§17 (fase I-0..I-6) menjadi **21 task FLH-01..FLH-21** yang dapat didelegasikan ke sub-agen, dengan gerbang pengujian per §10/§19 dan pembatasan mutlak per §7/§8/§12.

- **Yang boleh langsung mulai (tidak blocked):** semua pekerjaan offline — spesifikasi (I-1), skeleton workspace, domain model, registry allowlist, simulator deterministik pada fixture/replay, risk-policy fail-closed, telemetry, schema AI advisory, scanner read-only, dokumentasi, konfigurasi CI. Ini sesuai rekomendasi rilis awal blueprint §14 ("Rust read-only scanner + simulator... tidak ada signing") dan TODO P1 §24 yang tidak berlabel Blocked.
- **Yang BLOCKED menunggu keputusan owner (ADR):** pilihan chain/venue/strategi pilot, sumber dana fee payer, seluruh angka ambang (net profit, slippage, budget gagal, dll.), pemilik risiko/signer, provider RPC/AI, aktifasi adapter (verifikasi deployment), executor, staging berbayar, apa pun live. (§13, §24 P0 Blocked).
- **Status lingkungan terkini:** toolchain Rust (cargo/rustc **1.100.0**) TERSEDIA dan gerbang penuh terealisasi lulus (bukti: ledger §5 + docs/evidence/RELEASE-0.1.0.md). Keberadaan toolchain bersifat per-sesi sandbox — driver mengulang gerbang tiap run; bila absen kembali, status berjalan kembali `UNVERIFIED-NO-TOOLCHAIN` (catat jujur, jangan klaim lulus).

## 1. Pembatasan mutlak pelaksanaan (dirujuk, bukan diubah)

| # | Aturan | Sumber blueprint |
|---|---|---|
| R1 | Tidak ada transaksi live; executor disabled by default; signer terpisah | §12.6, §7.1 L3-L4, §6.4 |
| R2 | AI tidak boleh pegang key, pilih URL bebas, ubah policy, kirim transaksi; L4 DILARANG | §12.7, §7.1 |
| R3 | Fee/premium tidak boleh hard-coded; fail-closed bila tidak diketahui | §12.4 |
| R4 | Adapter nonaktif sampai deployment terverifikasi; status eksplisit `unsupported/documented/verified-onchain/staging-tested/production-approved` | §12.3, §17.1 I-1 |
| R5 | Token nonstandar ditolak default; tidak ada venue otomatis baru | §12.10, §6.3.2 |
| R6 | Tidak ada klaim "tanpa modal/tanpa biaya/bebas risiko"; profit-funded = replenishment saja | §12.5, §4.2, P-12 |
| R7 | Setiap keputusan material → ADR + change record; tidak ada perubahan diam-diam | §12.12, §18.2 |
| R8 | Sumber kebijakan tunggal = blueprint; artefak repo harus menunjuk versinya | §12.13, §18.1 |
| R9 | Tidak ada secret di repo/log/prompt/artefak | §7.2, §17.2, AC-SEC |
| R10 | Semua keputusan gate direkam untuk kandidat diterima MAUPUN ditolak | FR-10 |

## 2. Status lingkungan & blocker

| ID | Blocker | Dampak | Status |
|---|---|---|---|
| ENV-01 | Toolchain Rust absent (cargo/rustc/rustup tidak ditemukan) | `cargo check/test --locked` tidak bisa dijalankan; semua gate build = UNVERIFIED-NO-TOOLCHAIN | **TERSELESAIKAN 2026-11-22**: cargo/rustc **1.100.0** tersedia di `~/.cargo/bin`. Gerbang penuh dijalankan: build OK, 207 tests pass, clippy -D warnings bersih, fmt bersih. **Re-verifikasi 2026-11-22**: toolchain di-reinstall + gerbang diulang dari `cargo clean` — hasil identik (207/0, clippy/fmt bersih, executor exit-2, scanner reject-all). Catatan: keberadaan toolchain bersifat per-sesi sandbox; driver mengulang gerbang tiap run. Pin versi eksak tetap dijadwalkan FLH-V1. |
| ENV-02 | Quota cron free plan tercapai (bukti: job `dhos-eval-15m` gagal "cron_trigger quota exceeded") | Cron FLH dikonsolidasi menjadi 3 job; jadwal per-task dieksekusi berurutan oleh driver sesuai §7 | Mitigasi aktif |
| ENV-04 | crates.io tidak dapat diakses (pola 403/WAF teramati di DhaherOS) | Resolusi dependency eksternal bisa gagal | Mitigasi: workspace **zero external dependency** (std-only) → `cargo test --offline` lulus tanpa jaringan. Dependency eksternal (alloy/solana-sdk) hanya dijadwalkan setelah ENV-04 selesai + ADR terkait. |
| ENV-03 | Tidak ada endpoint RPC/AI approved (belum ada allowlist owner) | Ingestion hanya fixture/replay offline; tidak ada panggilan jaringan | Sesuai aturan — bukan defek |

## 3. Peta fase (§9 / §17.1)

| Fase | Isi | Task | Gerbang maju |
|---|---|---|---|
| I-0 Keputusan produk/risiko | 12 keputusan terbuka §13 → ADR draft → persetujuan owner | FLH-03 | Semua ADR berdampak dana/jaringan/kewenangan = accepted oleh owner sebelum coding executor (§17.1 gate I-0) |
| I-1 Spesifikasi | Tipe domain, satuan/decimals, kontrak data, registry schema, invariant, state machine kandidat, error taxonomy, API antar-engine, matriks acceptance | FLH-04 (lalu FLH-05..06, FLH-10..12) | Requirement ber-ID, owner, kondisi lulus/gagal, bukti (AC-REQ-01) |
| I-2 Prototipe read-only | Ingestion snapshot bertanda block/slot, scanner, simulator penuh, net-profit konservatif, audit trail; TANPA key/submit | FLH-07, FLH-08, FLH-09, FLH-13 | Paper/replay konsisten; rejection reasons reproducible |
| I-3 Adapter pilot | SATU chain, SATU protocol/market, SATU strategi | FLH-18 (bagian pilot) | BLOCKED pada ADR-002/003 + verifikasi deployment |
| I-4 Dual-engine | Port ke engine kedua, bukti terpisah | FLH-15 + FLH-18 lanjutan | Pilot tervalidasi dulu |
| I-5 Staging/shadow | Paper mode, telemetry E2E, tabletop, rollback | FLH-20 + infra | BLOCKED pada pendanaan fee (ADR-004) |
| I-6 Controlled release | Future — audit, canary, approval manusia | (di luar rentang perencanaan ini) | §10 release gates penuh |

## 4. Work breakdown — 21 task

Status awal semua: `PENDING` kecuali dicatat lain. Eksekutor: Integrator = session utama; Implementer/Tester = sub-agen (per §7.4; sub-agen **tidak commit** — Integrator yang commit lokal, tanpa push).

### Gelombang 0 — Tata kelola & fondasi (D0, sesi perencanaan)

| ID | Task | Artefak | Trace blueprint | Gate/bukti |
|---|---|---|---|---|
| FLH-01 | Tata kelola workspace: `AGENTS.md` verbatim dari §7.4 + template ADR + folder docs | AGENTS.md; docs/decisions/, docs/runbooks/, docs/protocol-registry/ | §7.4, §12.1, §18.1 | File ada; tidak ada aturan baru; provenance header |
| FLH-02 | Bootstrap workspace Rust per §6.4: Cargo workspace, 19 crate stub kompilasi + apps/scanner + apps/executor (disabled) + docs/; rust-toolchain pin; .gitignore anti-secret | Cargo.toml, crates/*, apps/* | §6.4, §17.2 | **DONE — terealisasi** (ENV-01 resolved): build/test/clippy/fmt `--locked --offline` lulus, 207 tests / 0 failed (ledger §5, RELEASE-0.1.0.md) |
| FLH-03 | Paket ADR draft ADR-001..012 untuk 12 keputusan terbuka (status `proposed`, rekomendasi [USULAN]) | docs/decisions/ADR-001-012-DRAFT-PACK.md | §13, §12.1, §24 P0 | Owner review & approve/reject tiap ADR |

### Gelombang 1 — Spesifikasi (I-1; D1)

| ID | Task | Artefak | Trace | Gate |
|---|---|---|---|---|
| FLH-04 | Matriks spesifikasi: tipe domain + satuan uang/decimals; kontrak event/data; schema registry (field §18.1 + status enum 5 nilai); state machine kandidat→transaksi; error taxonomy; API antar-engine; invariant §16.2.1-6 → spesifikasi tak ambigu + test oracle; matriks acceptance §19 → test-ID | docs/evidence/SPEC-I1.md | §17.1 I-1, §16.2, §19, AC-REQ-01 | Tiap requirement: ID, pemilik, kondisi lulus/gagal, bukti yang diharapkan |

### Gelombang 2 — Crate inti (I-1 lanjutan; D2-D3)

| ID | Task | Artefak | Trace | Gate |
|---|---|---|---|---|
| FLH-05 | `domain` crate: tipe money/amount decimal eksplisit (no float), chain/cluster, token identity, candidate + provenance (block/slot, sumber, expiry), policy result | crates/domain | §6.4, §17.3 unit | Test decimals/rounding/overflow; gate `cargo test --locked --offline` wajib lulus (ENV-01 resolved; bila toolchain absen lagi → UNVERIFIED-NO-TOOLCHAIN, jangan hitung lulus) |
| FLH-06 | `registry` crate: allowlist ber-provenance (field §18.1), status enum, pemicu re-check; TIDAK ada auto-discovery; store file-backed | crates/registry | §18.1, §6.3.2, §12.3 | Entri tanpa bukti = tidak aktif; test penolakan |
| FLH-10 | `risk-policy` crate: schema policy (angka = fail-closed/disabled sampai ADR-007), formula net-profit §4.1, freshness rejection, kill switch state machine | crates/risk-policy | FR-06/07/13, §4.1, §16.2.3 | Test adversarial: semua input hilang/tidak diketahui → REJECT |
| FLH-11 | `telemetry` crate: correlation ID, daftar metrik §11.1, redaksi log | crates/telemetry | §6.3.11, §11.1, §11.2 | Test: nilai secret tidak pernah muncul di log |
| FLH-12 | `ai-advisory` crate: schema profil provider (field §7.2), SSRF guard (HTTPS-only, allowlist origin, blokir loopback/private/link-local, blokir redirect), filter kelas data; SEMUA profil disabled default; tanpa panggilan jaringan | crates/ai-advisory | FR-11, §7.1, §7.2, AC-AI-01 | Test schema + guard; profil default `can_sign:false`, `can_submit_transactions:false`, `tools_enabled:false` |

### Gelombang 3 — Mesin read-only (I-2; D4-D6)

| ID | Task | Artefak | Trace | Gate |
|---|---|---|---|---|
| FLH-07 | `ingestion` crate: cursor block/slot, checkpoint, freshness, dedup, rekonsiliasi; trait provider + gate allowlist; HANYA backend fixture/replay aktif | crates/ingestion | FR-02, §6.3.1, P-07 | Test offline; tidak ada network di test |
| FLH-09 | `strategy` crate: discovery deterministik pada route yang diizinkan dari registry; kandidat ber-provenance + expiry; tanpa signing/submit | crates/strategy | FR-03, §6.3.3 | Test fixture graph; tidak ada import signing |
| FLH-08 | `simulator` crate: simulasi transaksi PENUH (borrow → legs → repayment → fee/rounding → slippage → gas/compute → kondisi revert); math konservatif §4.1; invariant konservasi §16.2.2-3 | crates/simulator | FR-05, §4.1, §16.2, §17.3 | Property test konservasi; unknown fee → fail |
| FLH-13 | `apps/scanner`: CLI read-only end-to-end (ingestion fixture → strategy → simulator → risk gate) menghasilkan laporan kandidat + alasan audit FR-10 | apps/scanner | §6.4, FR-10 | Satu run fixture menghasilkan report reproducible |

### Gelombang 4 — Scaffolds engine & boundary (D7-D9)

| ID | Task | Artefak | Trace | Gate |
|---|---|---|---|---|
| FLH-14 | `apps/executor` disabled-by-default: menolak jalan tanpa policy config eksplisit + gate; kill switch dicek saat start | apps/executor | §6.4, FR-13, §8.1 | Test: default run = refuse |
| FLH-15 | Scaffolds `evm-engine` + `solana-engine`: trait lifecycle (nonce/gas/chain-ID vs cluster/blockhash/compute/fee-payer), TANPA URL RPC default; trait adapter per FR-04 | crates/evm-engine, crates/solana-engine | §6.2, §6.3, FR-04 | Kompilasi; tidak ada endpoint default |
| FLH-16 | `signing-interface` crate: abstraksi + enforcement point policy (chain, target, selector/instruction, token, jumlah, fee) — TANPA penyimpanan key; pemisahan tipe-level dari plane lain | crates/signing-interface | FR-08, §8.1, §16.2.6 | Test: domain crates tidak bisa mencapai key |
| FLH-17 | `broadcaster` + `reconciliation`: trait submission (public/private per config), idempotency key, ledger biaya, rekonsiliasi PnL dari receipt — mock only | crates/broadcaster, crates/reconciliation | FR-09, FR-10, §6.3.8-9 | Test mock; no-inclusion ≠ realized profit |
| FLH-18 | Adapter crates (desain + test-vector placeholder, TANPA alamat deployment konkret, status `unsupported`): aave (flashLoanSimple vs flashLoan dibedakan), balancer (receiveFlashLoan eksplisit), uniswap-v2 (fee efektif ≠ 0.3%), uniswap-v3 (flash + pembulatan fee), kamino (fee dari reserve aktual), solend **inactive** sampai verifikasi | crates/adapter-* | §5 matriks, FR-04, §12.3 | Catatan desain mengutip aturan §5 per adapter; no network code |

### Gelombang 5 — SDLC, dokumentasi, audit (D10-D11)

| ID | Task | Artefak | Trace | Gate |
|---|---|---|---|---|
| FLH-19 | Konfigurasi SDLC: fmt/clippy/test gates, `--locked`, kebijakan cargo-audit, policy unsafe/FFI, secret scan, template release manifest + change record | .cargo/config.toml, scripts/, docs/evidence/ | §17.2, §18.2, AC-SDLC-01 | Pipeline files + jalankan lokal yang bisa (fmt) |
| FLH-20 | Dokumentasi wajib §18.4(1-9): README dari §20, diagram konteks/trust-boundary, threat model §8, runbook minimum §11.2, kamus metrik, incident playbook, config reference tanpa secret | README.md, docs/* | §18.4, §8, §11 | Checklist §18.4 lengkap |
| FLH-21 | Audit penuh session utama: verifikasi vs R1-R10, §10 gates, §19 ACs (status jujur per AC), jalankan seluruh test yang bisa, laporan | docs/evidence/AUDIT-REPORT.md | §10, §19, §12 | Semua AC direkam HONEST (umumnya NOT MET / UNVERIFIED); gate 99.9% |

| Tambahan | Task | Kondisi |
|---|---|---|
| FLH-V1 | Gelombang re-verifikasi penuh (cargo fmt/check/clippy/test/audit) | HANYA setelah ENV-01 selesai |
| FLH-PILOT | Adapter pilot + verifikasi deployment + integrasi | HANYA setelah ADR-002/003/004 accepted + bukti on-chain |

## 5. Status ledger (diperbarui oleh driver; jangan hapus riwayat)

| TS (WIB) | Task | Status | Bukti |
|---|---|---|---|
| 2026-11-22 | FLH-01 | DONE | AGENTS.md verbatim §7.4 + folder docs dibuat |
| 2026-11-22 | FLH-03 | DONE (draft) | ADR-001-012-DRAFT-PACK.md — menunggu keputusan owner |
| 2026-11-22 | WORK-PLAN | DONE | File ini + 3 cron (driver/audit/progress) |
| 2026-11-22 | FLH-02 | DONE | Workspace §6.4 lengkap: 19 crate + 2 apps + root config (5 sub-agen paralel FLH-02a..02e, kontrak SPEC-CONTRACT). Gerbang integrator: `cargo build --offline` OK · `cargo test --offline` **207 passed / 0 failed** · clippy `-D warnings` bersih (3 fix clone_on_copy) · `cargo fmt --check` bersih · greps kepatuhan R1-R10 bersih · executor exit-2 by default · scanner reject-all fail-closed. Cargo.lock 21 paket, 0 dep eksternal |
| 2026-11-22 | FLH-02e | DONE | README + CHANGELOG + banner.svg/png + flow-diagram.html/png (render chromium, zero overlap) + RELEASE-TEMPLATE |
| 2026-11-22 | RELEASE v0.1.0 | DONE | Tag v0.1.0 + manifest docs/evidence/RELEASE-0.1.0.md (commit, toolchain 1.100.0, bukti gerbang) |
| 2026-11-22 | FLH-02 (re-verify) | DONE | Toolchain 1.100.0 reinstall + gerbang penuh dari `cargo clean`: build OK · test **207/0** · clippy `-D warnings` bersih · fmt bersih · executor exit-2 · scanner reject-all · greps R1-R10 bersih (0 unsafe/0 network/0 secret/0 fee hard-coded). Konsistensi CHANGELOG/README badge diperbaiki; mode file dinormalisasi 644 |
| 2026-11-22 | FLH-AUDIT-RECHECK | DONE | Audit penuh ulang vs blueprint (sha256 diverifikasi identik) oleh sub-agen read-only: **0 KRITIS**, R1–R10 bersih, §6.4/§6.3/§19/§17.1/§21/§22 sesuai. Perbaikan: F-01 manifest §18.2 dilengkapi (commit sha, digest artefak, change record CR-FLH-20261122-01, konfig non-secret, chain target none, approver pending) · F-02 narasi basi WORK-PLAN §0/FLH-02/FLH-05 disinkron · F-03 provenance §18.1 di 21 member Cargo.toml · F-04 marker [52] dikembalikan verbatim · F-05 README nav +§18/§22/§23/§24, L1–L4→L0–L4. F-06 (kill switch runtime) owner-gated; F-07 fixture test OK. Gerbang pasca-fix: build OK · 207/0 · clippy bersih · fmt bersih |
| 2026-11-23 | FLH-PUBLISH | PREPARED — BLOCKED-CREDS | Mandat owner push GitLab+GitHub+Codeberg. Probe platform: GitHub/Codeberg 404, GitLab tidak di daftar akun → repo belum ada. Kredensial sandbox hilang (`credentials/creds.txt` tidak ada; tanpa token, tanpa SSH, tanpa env) → create+push tidak bisa dijalankan. Persiapan 100%: 5 remote bernama `flh-*` (URL bersih, tanpa token) + `scripts/push_flh.sh` (create repo + deskripsi + topics, push main & tag v0.1.0, ls-remote verify, token hanya di memori, tanpa force-push). Regresi mode 68 file (644→755, tanpa perubahan isi) dinormalisasi ulang. Gerbang re-verified 2026-11-23 (toolchain 1.100.0): build OK · test **207/0** (44 suites) · clippy `-D warnings` bersih · fmt bersih · executor exit-2 default-deny · greps bersih (unsafe=0 di kode, network=0, token=0). Eksekusi push = jalankan `bash scripts/push_flh.sh all` setelah kredensial dipulihkan |
| 2026-11-23 | FLH-PUBLISH | DONE (3/5) — GitHub BLOCKED-TOKEN-INVALID | Kredensial dipulihkan owner (upload/creds.txt). Eksekusi: **Codeberg user + org** — create 201 + topics 204 + push main & tag v0.1.0 OK, ls-remote anonim `main c8f60383` + `v0.1.0 6383b261`; **GitLab** — create 201 (id 89334116, visibility public, desc + 10 topics), push main & tag OK (anti-abuse 403, attempt ke-2 sukses), verify: tag v0.1.0→c9b83c61, HEAD main c8f60383, blueprint embed di remote sha256 `993903aa…` MATCH. **GitHub x2 BLOCKED**: 4 token fine-grained `github_pat_` (baris 7/14/20/26) → GET /user **401 Bad credentials** (api.github.com reachable — unauth 200; token invalid/revoked, bukan masalah jaringan) → repo GitHub belum bisa dibuat/dipush; perlu owner meregenerasi token. Token sepanjang run hanya di memori + scrub output; tanpa force-push. push_flh.sh +retry 4x per remote |

## 6. Model delegasi (per §7.4)

- **Integrator** = session utama: memecah task, meninjau diff, menjalankan gerbang, commit lokal. Push ke remote HANYA via scripts/push_flh.sh — diotorisasi owner 2026-11-23 (GitLab + GitHub user/org + Codeberg user/org; token hanya di memori, output sanitized, tanpa force-push). Status eksekusi: lihat ledger FLH-PUBLISH.
- **Implementer** = sub-agen general-purpose: perubahan terkecil yang lengkap, pola repo, tidak memperluas scope tanpa keputusan tercatat.
- **Tester/security reviewer** = sub-agen TERPISAH dari implementer (aturan §7.4): uji invariant + trust boundary; lapor risiko residual.
- **Planner/researcher** = sub-agen Plan: spesifikasi, acceptance criteria — tidak mengubah kode/policy.
- Setiap prompt sub-agen WAJIB membawa: Task ID `FLH-<nn> sub-<gelombang|a..c>`, batasan R1-R10, larangan §7.4 ("Batas yang tidak dapat dikesampingkan"), larangan global (no push/fetch remote, no echo token, no /home/z/blackhornet, no cron baru, no dhaheros writes).
- Anti-tabrakan: lock file `/home/z/my-project/flash-loan-hunter/.run-lock` selama eksekusi driver; run lain skip bila lock ada.

## 7. Jadwal & cron

**Keputusan desain cron (dengan alasan):** kuota cron free plan sudah tercapai (ENV-02 — bukti job `dhos-eval-15m`). Membuat 21 cron per-task akan meledakkan kuota dan membahayakan job DhaherOS yang berjalan. Maka: **jadwal per-task** ditetapkan di §3/§4 (urutan gelombang + hari target) dan **dieksekusi oleh 3 cron konsolidasi**:

| Job | Jadwal | Fungsi |
|---|---|---|
| `flh-driver-6h` | fixed_rate 6 jam | Ambil task PENDING terkecil yang tidak blocked (urutan §4) → delegasi sub-agen → gerbang → ledger + commit lokal |
| `flh-audit-daily` | cron 07:00 WIB harian | Audit kepatuhan vs R1-R10/§12; perbaiki pelanggaran kecil; lapor blocker |
| `flh-progress-daily` | cron 20:45 WIB harian | Digest ke owner: task selesai/hari, next, BLOCKED (ADR + ENV-01), risiko |

Setiap task tetap punya **jadwal terdefinisi** (gelombang + hari target D0..D11 pada §4) dan audit trail per eksekusi di ledger §5 — memenuhi mandat "schedule per task" tanpa melanggar batas kuota. Bila kuota bertambah / owner menyetujui, cron per-task dapat dipecah tanpa mengubah plan.

## 8. Loop audit & gerbang penyelesaian

1. Siklus: build → audit (FLH-AUDIT harian + FLH-21 penuh) → perbaiki → audit ulang.
2. Kriteria selesai per gelombang: semua gate §4 direkam dengan bukti nyata; status `UNVERIFIED-NO-TOOLCHAIN` tidak dihitung lulus.
3. Gerbang akhir (mandat owner): penyelesaian hanya bila keyakinan ≥99.9% — semua AC §19 yang relevan dijalankan/buktikan atau dinyatakan blocked dengan alasan eksplisit; tidak ada klaim tanpa bukti (AC-DOC-01, §7.4 "Bukti").
4. Tidak ada finishing live/produksi: I-6 butuh approval manusia eksplisit (§10, §17.1 I-6) — di luar rentang plan ini.

## 9. Mapping acceptance criteria §19 → task pemilik bukti

| AC | Task | AC | Task |
|---|---|---|---|
| AC-REQ-01 | FLH-04 | AC-TEST-01 | FLH-19 + FLH-02/V1 |
| AC-ECON-01 | FLH-08 + FLH-10 | AC-TEST-02 | FLH-08 + FLH-18 |
| AC-ECON-02 | FLH-08/15/17 | AC-SDLC-01 | FLH-19 |
| AC-ATOM-01 | FLH-18 + FLH-08 (pilot) | AC-OPS-01 | FLH-10 + FLH-14 |
| AC-SEC-01 | FLH-10/16/18 | AC-OPS-02 | FLH-20 |
| AC-SEC-02 | FLH-08/09 | AC-DOC-01 | FLH-01 + FLH-20 |
| AC-DATA-01 | FLH-06/07 | AC-AI-01 | FLH-12 |
| AC-AUD-01 | (audit independen — di luar plan ini, I-6) | | |

## 10. Keputusan yang menunggu OWNER (jangan dikerjakan agen)

Semua item P0 Blocked §24 + 12 keputusan terbuka §13 → lihat `docs/decisions/ADR-001-012-DRAFT-PACK.md`. **Agen tidak boleh mengisi angka ambang, memilih chain/venue, membuat key, mengaktifkan endpoint, atau mendanai apa pun.** Selain itu: ENV-01 (instalasi toolchain Rust) menunggu persetujuan owner.

## 11. Catatan kepatuhan §12.13

Blueprint menetapkan dirinya sebagai satu-satunya sumber rancangan/README/changelog/worklog/TODO. File ini hanya work breakdown + ledger eksekusi yang **menunjuk** blueprint (semua kolom Trace mengacu seksi blueprint) dan tidak membuat kebijakan apa pun — sehingga sah menurut §18.1. Usulan entri worklog/changelog di blueprint (mis. catatan "perencanaan pelaksanaan disiapkan") **ditunda** sampai owner menyetujui ADR pack, agar tidak ada perubahan source of truth tanpa change record (R7).

---

## 3. Release 0.1.0 (verbatim dari docs/evidence/RELEASE-0.1.0.md)

# RELEASE v0.1.0 — Manifest (pola §18.2)

**Tanggal:** 2026-11-22 · **Status: skeleton release — TIDAK untuk operasi live.** Executor disabled by default; scanner policy default reject-all; tidak ada endpoint live; tidak ada key; tidak ada klaim profit/audit/on-chain.

| Field §18.2 | Nilai |
|---|---|
| Tag | `v0.1.0` (annotated) |
| Commit | `c9b83c61e29572e97ac0d6e059e02c87b5bdaa6b` (pinned pada tag; commit setelah tag hanya revisi dokumentasi) |
| Scope | Paket perencanaan (WORK-PLAN, ADR-001..012 draft, SPEC-CONTRACT, AGENTS.md) + workspace skeleton 19 crate + 2 apps + dokumentasi/assets |
| Toolchain | rustc/cargo **1.100.0** (`rust-toolchain.toml` channel=stable — pin versi eksak dijadwalkan FLH-V1) |
| Dependency lock | `Cargo.lock` tersimpan — 21 paket flh-*, **0 dependency eksternal** (offline-buildable, ENV-04) · sha256(Cargo.lock @ tag) = `89e5cc225d7fd882…` |
| Build env | sandbox lokal, `--offline`, edition 2021, `#![forbid(unsafe_code)]` di 21 lib/bin |
| Konfigurasi non-secret | 0 dep eksternal; `.cargo/config.toml` tanpa registry/network override; rustfmt + clippy `-D warnings` di-enforce; `.gitignore` anti-secret; **tidak ada nilai secret dalam konfigurasi** |
| Chain/protocol target | **none** — tidak ada chain, cluster, protocol, market, address, program ID, atau RPC/AI endpoint yang menjadi target release ini |
| Test evidence | `cargo test --offline` = **207 passed / 0 failed** · `cargo clippy --all-targets -- -D warnings` bersih (3 fix clone_on_copy oleh integrator) · `cargo fmt --check` bersih · **re-verifikasi 2026-11-22 dari `cargo clean` hasil identik** (build OK, 207/0, clippy/fmt bersih) |
| Behavioral evidence | `flh-executor` tanpa env → `EXECUTOR REFUSED: disabled-by-default` exit 2 (§6.4, FR-13) · `flh-scanner` default → reject-all fail-closed dengan alasan audit FR-10 |
| Compliance greps | 0 unsafe (hanya `forbid`), 0 network code, 0 secret, 0 live URL runtime, 0 fee hard-coded runtime, adapter semua `Unsupported` |
| Security findings/waivers | Tidak ada. Temuan lintas-agen transien (compile error saat penulisan paralel) sudah tervalidasi hilang oleh gerbang penuh |
| Change record | `CR-FLH-20261122-01`: inisialisasi repositori skeleton v0.1.0 · alasan: bootstrap per §6.4/§17.2 · dampak: lokal-saja, tidak ada efek jaringan/dana · owner: owner (akuisisi/resi belum diminta) · reviewer: integrator session · approval: **release lokal planning saja — approval apa pun di luar skeleton tetap owner-gated §10/§17.1** · rollback: `git revert`/checkout commit sebelumnya (tidak ada state eksternal) |
| Approver manusia | **Pending owner** untuk langkah apa pun setelah skeleton (pilot, live, push remote). Skeleton release ini = artefak planning lokal, diterbitkan di bawah mandat pengembangan berkelanjutan tanpa push |
| Artifact digest (sha256 @ commit tag, 16-hex) | Cargo.lock `89e5cc225d7fd882` · Cargo.toml `f0d22ad42198f64d` · AGENTS.md `2b9e518a1bda225b` · README.md `e1ce94ebcd2de81b` · CHANGELOG.md `bc71360255f8bd31` · RELEASE-TEMPLATE `f29ab1f6771bb87d` · WORK-PLAN `24ff9f3f52c89fee` · ADR-001-012 `ac3634166b29e92c` · SPEC-CONTRACT `8e7492bd3b572964` · banner.svg `dd72d5deed6b6ba6` · banner.png `7cba207e43cda424` · flow-diagram.png `03e3c9a5faeb4ba4` · flow-diagram.html `23117e22a99b8089` · (manifest ini sendiri tidak dapat mendigest dirinya; identitas = commit hash) |
| Provenance | FLASH-LOAN-HUNTER-BLUEPRINT.md **v0.4** (2026-11-22), sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3` — source of truth tunggal §12.13 |
| Non-goals | Verifikasi on-chain, adapter pilot, live ingestion, signing, staging — semua BLOCKED pada ADR (WORK-PLAN §10) |

---

## 4. Release template §18.2 (verbatim dari docs/evidence/RELEASE-TEMPLATE.md)

# RELEASE MANIFEST — Template (seed FLH-19)

**Status:** TEMPLATE — semua nilai **TBD** sampai ada rilis nyata yang disetujui owner. Template ini menunjuk blueprint v0.4 §18.2 dan §10; ia **tidak membuat kebijakan baru** (§12.13, R8) dan bukan bukti rilis apa pun.

**Sumber:** blueprint v0.4 §18.2 ("Release manifest menghubungkan commit/tag, dependency lock, toolchain, build environment, konfigurasi non-secret, chain/protocol target, test evidence, security findings/waivers, artifact digest, dan provenance bila tersedia.") + §10 (release gates) + §18.2 (change record).

> Larangan: dokumen ini **tidak boleh** berisi private key, API key, seed phrase, credential, data personal yang tidak diperlukan, atau payload sensitif (§18.2, R9). Release dengan bidang yang masih TBD **TIDAK SAH** dianggap rilis.

---

## 0. Identitas rilis

| Field | Nilai |
|---|---|
| Nama/tag rilis | TBD |
| Commit (full sha) | TBD |
| Tag + annotasi | TBD |
| Tanggal rilis (UTC / WIB) | TBD |
| Change record ID terkait (§18.2) | TBD |
| Approver manusia (owner; §10 — tanpa approval tidak ada rilis) | TBD |

## 1. Source & dependency

| Field | Nilai |
|---|---|
| Repository / commit yang di-build | TBD |
| Dependency lock (Cargo.lock) — digest sha256 | TBD |
| Perubahan dependency vs rilis sebelumnya | TBD |
| Advisory scan (cargo-audit) — versi & tanggal | TBD |

## 2. Toolchain & build environment

| Field | Nilai |
|---|---|
| rustc / cargo versi (persis, channel) | TBD |
| rust-toolchain pin | TBD |
| OS / CI runner / image digest | TBD |
| Flag build (profile, features, `--locked`) | TBD |
| Build environment separation (dev/staging/prod) | TBD |

## 3. Target & konfigurasi non-secret

| Field | Nilai |
|---|---|
| Chain/protocol target (chain-id / cluster) | TBD |
| Versi kontrak registry / deployment terverifikasi | TBD |
| Konfigurasi non-secret (path/digest/versi; tanpa nilai secret) | TBD |
| Feature flag / adapter aktif + status verifikasi | TBD |

## 4. Bukti pengujian

| Field | Nilai |
|---|---|
| Test yang dijalankan (unit/property/fuzz/replay/fork) + versi | TBD |
| Hasil + timestamp + lokasi evidence mentah | TBD |
| Gate §10 / AC §19 yang lulus (dengan bukti) | TBD |
| Gate yang TIDAK lulus / dikecualikan + alasan | TBD |

## 5. Keamanan

| Field | Nilai |
|---|---|
| Security findings + status (open/fixed/waived) | TBD |
| Waiver + approver + tanggal kadaluarsa | TBD |
| Audit scope / reviewer independen | TBD |
| Threat model yang direferensikan | TBD |

## 6. Artefak & provenance

| Field | Nilai |
|---|---|
| Artifact digest (sha256, per artefak) | TBD |
| Provenance / attestation (mis. SLSA) bila tersedia | TBD |
| Signer identitas attestation (bukan key!) | TBD |

## 7. Rollback & efektivitas

| Field | Nilai |
|---|---|
| Rencana rollback/disable (langkah eksplisit) | TBD |
| Owner rollback | TBD |
| Waktu efektif rilis | TBD |
| Kondisi yang memicu rollback otomatis/kill switch | TBD |

---

## Checklist sebelum manifest dianggap lengkap

- [ ] Semua bidang di atas terisi (bukan TBD) dan memiliki bukti yang dapat diverifikasi.
- [ ] Change record §18.2 terisi: ID/tanggal, alasan, diff, dampak ekonomi-keamanan-operasi, owner, reviewer, data/sumber, tes, approval, release target, rollback, waktu efektif.
- [ ] Release gates §10 terpenuhi dan terekam; tidak ada klaim tanpa bukti.
- [ ] Scan secret: tidak ada secret di manifest, log, atau artefak (R9).
- [ ] Persetujuan rilis oleh owner terekam (§10; tanpa persetujuan manusia tidak ada merge/deploy/live promotion).

---

## 12. Master plan 100% / shipping candidate / profit readiness (2026-12-13)

**Master plan:** `docs/plans/FLH-100-MASTER-PLAN.md` (492 lines, 67,747 B, v1.2 core + v1.3 delta; T0.6 review log; synced with workspace copy `FLH-MASTER-PLAN-2026-12-13.md`).
**Audit:** `FLH-AUDIT-REPORT-2026-12-13.md`; **baseline:** `BASELINE-2026-12-13.md`; **M-01 fix:** `CHANGE-RECORD-bridge-m01-20261213.md`; **H-01 fix:** `CHANGE-RECORD-executor-h01-20261213.md`.
**Status:** prototype gated / 355/22 (baseline 270/22 sebelum 2 test H-01 + 7 test T1.1 journal + 4 test ledger T1.2 + 1 test idempotency T1.2 + 3 test crash matrix T1.2 + 2 test duplicate/reorg T1.2 + 1 test resume action T1.2 + 1 test crash before sign T1.2 + 1 test ledger write failure T1.2 + 1 test recover missing ledger + 7 test drawdown port QNA + 1 test config max_drawdown + 1 test dry-run default + 1 test zero-address intent + 5 test reconciliation spec + 5 test executor hardening + 6 test live hardening + 1 test telemetry + 1 test preflight-intent parity + 2 test live ledger hardening + 1 test discovery arbitrase lintas-venue); H-01 closed; H-02..H-06/M-02..M-12 terbuka/sebagian; M-01 closed; **shipping candidate NO-GO**; **profit-ready NO-GO**.

### 12.1 Peta tahap dan task

| Fase | Tujuan | Task utama | Status |
|---|---|---|---|
| 0 | Governance/riset/verifikasi/dokumentasi | T0.1-T0.7 | T0.2-T0.5 COMPLETE; T0.1 PROPOSED; T0.6 COMPLETE (13 findings/10 must-fix; master §12.1); T0.7 docs pass |
| 1 | Fondasi state/ledger/kill/config/types | T1.1-T1.5 | Belum |
| 2 | Intent/state-before-send/idempotency/reconciliation/bridge/e2e | T2.1-T2.5 | Belum |
| 3 | Adapter/receiver/simulator/testnet | T3.1-T3.5 | Belum |
| 4 | Security/docs/re-audit | T4.1-T4.3 | Belum |
| 5 | Shipping candidate/artifacts/manifest/review | T5.1-T5.4 | Belum (NO-GO) |
| 6 | Mainnet/expansion/AI (separate) | T6.1-T6.3 | Tidak dieksekusi |

**Gate maju:** Fase 0 dokumen → Fase 1 state/kill/ledger/config → Fase 2 H-01..H-05 retest + e2e/CI → Fase 3 pilot scope/receiver/simulator/adapter/testnet/drills → Fase 4 security/docs/re-audit → T5 shipping candidate. Jangan set `FLH_DRY_RUN=0` sebelum Fase 2/3 gates dan owner approval. Mainnet/G8 terpisah.

### 12.2 Shipping candidate (local; bukan publish/deploy/mainnet)

Gagasan: build release, full tests/e2e, H-01..H-06 retest, security/docs/re-audit, release manifest tanpa TBD, rollback/incident, owner approval. **Status: NO-GO.** Build/test bersih tidak cukup; H-01..H-06, e2e, security review, docs consistency, manifest, dan owner approval belum lengkap. Release dengan bidang TBD = bukan rilis.

### 12.3 Profit readiness (“ready to make profit” — bukan jaminan)

Definisi: bisa mengukur edge net positif setelah semua biaya dan kegagalan, dengan loss/kontrol yang terukur dan operasional siap. **Status: NO-GO** — belum ada ukuran edge net/gas-kompetisi, state/reconciliation/loss budget, testnet actual, security/audit, ops, legal/capital. Build/test green tidak memadai. Ukuran berikutnya: P1 read-only/fixture → T1/T2 → testnet faucet/approved small funds dengan biaya nyata; lalu skor/criteria. Profit tetap tidak dijamin.

### 12.4 Temuan H/M yang terkait

- H-01 start-only kill → T1.3; **FIXED 2026-12-13** (`CR-FLH-20261213-03`): runtime re-read + fail-closed reload + 2 unit test + dynamic plan→stop. H-02 loss/reconciliation → T1.1/T1.2/T2.2/T2.3; H-03 dedup in-proses wired via GuardedBridge; restart/replan via ledger → T1.2/T2.2; H-04 intent/preflight mismatch → T1.5/T2.1; H-05 bridge allowlist/chain/signer → T2.4; H-06 docs drift → T0.7/T4.2.
- M-01 quoting path → T2.4; **FIXED 2026-12-13** via quoted-arg parser + path-with-space test (`CR-FLH-20261213-02`); M-12 exit code reject/error → T2.3/T1.4.
- M-02..M-07 coverage (e2e, delay, replay, JSON/Keccak/EIP-1559) → T1.2/T2.2/T2.5/T3.3/T4.1.
- M-08..M-12 toolchain/CI/ledger/shutdown/exit → T1.4/T2.3/T4.2.

**Owner decisions:** chain/venue/strategy (two-engine vs one-chain override); fee payer/funding/faucet vs real; signer/KMS; receiver/program; simulation/data/state/kill latency/M-scope; audit scope/budget/timeline; limits; review/legal; confirm “shipping” = local candidate. **Next:** owner approval, T1-T4; no live/keys/funds without explicit authorization.
