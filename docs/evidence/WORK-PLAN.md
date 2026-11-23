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
