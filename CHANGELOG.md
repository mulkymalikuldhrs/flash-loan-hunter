# Changelog — Flash Loan Hunter (artefak repositori)

Format: Keep a Changelog (ringkas). Bahasa Indonesia.

**Ruang lingkup changelog:** file ini HANYA melacak artefak repositori. Kebijakan changelog proyek tetap pada blueprint v0.4 §22 (entri 0.1–0.4) — source of truth tunggal per §12.13. Entri di bawah tidak mengubah kebijakan blueprint dan tidak membuat aturan baru (R8).

## [Unreleased] — 2026-12-13

### Documentation dan tooling

- Rekonsiliasi angka/status: **355 passed / 22 package** (20 crate + 2 apps) sekarang (+36 test lanjutan 2026-12-14: recover missing, drawdown port QNA, config max_drawdown, dry-run default, zero-address intent, reconciliation spec, executor/live hardening, telemetry, preflight-intent parity, ledger hardening, instance lock, discovery arbitrase lintas-venue, consensus ingestion, M-12 exit code, M-10 shutdown control); baseline 270/22 sebelum penambahan test H-01 dan T1.1 journal. Bukan 207/21 atau 232/21. README, CHANGELOG, dan `docs/EVIDENCE.md` diperbarui; master plan dan baseline ditambahkan.
 - Engine agen proposal-only: `crates/ai-advisory/src/agents.rs` (`Proposal`/`ProposalAction`, tanpa sign/submit/execute; fail-closed tanpa `advisory_only`). ai-advisory 24, total 310/22.
 - H-03 executor: `execute_with_ledger` menolak replan/resend bila ledger punya planned/pending/submitted untuk intent sama (`resume_action`); +2 test (live 61, total 311). Broadcaster `IdempotencyGuard` wired di runner via `GuardedBridge` (in-proses); restart ledger.
 - H-02 executor (partial): runner menakhtar no-receipt/pending sampai batas max cost (`conservative_loss_add`, saturating tanpa wrap); `DailyLossBudget` dipasang di runner dengan sidecar `*.loss` untuk persistensi `loss_today` lintas restart + rollover UTC hari; success-but-loss butuh PnL dari reconciliation (receipt revenue) = data-blocker, tidak difake; pre-sign non-NoReceipt tetap open.
- Master plan v1.2: log T0.6 (13 findings/10 must-fix), skop P0-P3 + disposition M, T3.5a/b (P1 paper/fixture vs P2 testnet), R-15..R-19, aturan severity/waiver; sinkron di `docs/plans/FLH-100-MASTER-PLAN.md`.
- Penambahkan `docs/plans/FLH-100-MASTER-PLAN.md`, `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md`, `BASELINE-2026-12-13.md`, `WORK-PLAN.md`, `RELEASE-TEMPLATE.md`, dan `RELEASE-0.1.0.md` (index/historis + catatan rekonsiliasi).
- M-01 bridge: `FLH_SIGNER_CMD` kini mendukung argumen bertanda kutip, termasuk path ber-spasi (`C:\Program Files\nodejs\node.exe`); kutip tidak konsisten ditolak fail-closed. Test memakai temp path ber-spasi; bridge 5/5.
- H-01 executor: kill switch dibaca ulang setiap siklus (`FLH_KILL_SWITCH`); path hilang/tidak terbaca → engaged fail-closed; test dinamik plan→stop saat engage. Executor 38 tests.
- T1.2 minimal: `flh-live::execute_with_ledger` menulis `planned` sebelum sign/send dan `submitted`/`planned_result`/`error` setelahnya; 2 unit test dry-run/submit. Live 40 tests; total 283/0.
- T1.2 wiring: `apps/executor/src/runner.rs` memakai `execute_with_ledger`; `planned`/hasil tidak lagi ditulis dua kali; `rejected` tetap dicatat terpisah. Executor 38 tests; total 283/0.
- T1.2 recovery: `flh-live::reconcile_ledger` klasifikasi completed/pending/rejected/invalid; `runner.rs` membaca ledger tiap siklus dan menolak pending (tanpa blind resend). Live 45 tests; total 288/0.
- T1.2 idempotency: `flh_live::idempotency_key` deterministik (keccak256 dari intent + chain/fields); ledger menulis key; `reconcile_ledger` memakai key bila ada; runner skip completed by key. Live 45 tests; total 288/0.
- T1.2 recovery decision: `recover_ledger` mengembalikan Resume/StopPending/Refuse; invalid ledger refuse exit 2; pending stop tanpa blind resend. Live 45 tests; total 288/0.
- T1.2 crash matrix: `execute_with_ledger` dengan send error/NoReceipt/hash mismatch menghasilkan ledger pending dan tidak completed. Live 48 tests; total 291/0.
- T1.2 duplicate/reorg: ledger duplicate tidak menggandakan state; completed menang atas planned/error; replacement hash tetap pending. Live 50 tests; total 293/0.
- T1.2 resume action: `resume_action` priority invalid > pending > completed > resume; runner memakai keputusan per intent. Live 51 tests; total 294/0.
- T1.2 crash before sign: ledger planned saja → StopPending. Live 52 tests; total 295/0.
- T1.2 ledger write failure: path ledger tidak bisa ditulis → Bridge error sebelum sign/send, tanpa side effect. Live 53 tests; total 296/0.
- T1.2 runner helper: `execute_intent_with_ledger` dipakai loop dan tes; menulis ledger, track loss, dan tetap satu pintu logging. Executor 39 tests; total 297/0.
- T1.2 rejected logging: helper menulis `rejected` sendiri; loop tidak duplikat; ledger_line memakai `kind`/`intent_id`. Executor 40 tests; total 298/0.
- T1.2 run_live bridge loop: fungsi testable + test restart/skip completed dan pending stop; ledger auto-create bila hilang; now test seam. Executor 42 tests; total 300/0.
- T1.2 boundary: invalid ledger → refuse exit 2; kill engaged mid-cycle → stop exit 0 tanpa sign/send. Executor 34 tests; total 296/0.
- M-03: jeda antar-poll receipt ditambahkan (`FLH_RECEIPT_POLL_MS`, default 250ms; test 0ms) pada `execute`/`execute_with_ledger`.
- Status: build/test/clippy/fmt bersih; executor default exit 2; bridge 5/5 (M-01 closed); H-01 closed; H-02..H-06/M-02..M-12 terbuka/sebagian; shipping candidate dan profit-ready **NO-GO**. Tidak ada signing/broadcast/on-chain/audit/profit claim.
- Perubahan kode: bridge arg quoting + executor runtime kill re-read + tests/readme; tidak ada config live/kill/limit/signer/allowlist, key/funds/RPC/testnet/mainnet, atau perubahan risk policy. Repo belum commit/push.

### Fixed

- M-12 first+second pass (executor exit code): `session_exit_code` — 0 bersih, 2 error/fail-closed, 3 ada reject kebijakan; `run_live` menandai `session_rejected` pada `LiveError::Rejected` dan memakai helper di stop kill/expiry/max-cycle; kegagalan `record_loss` kini exit 2 (sebelumnya 0). Second pass: `EXIT_RECONCILE=4` untuk `Recovery::StopPending`, budget persisten terlampaui, dan `check_replacement` mismatch/hilang/tanpa metadata; query nonce gagal tetap 2. +1 unit test dan test reconcile diperpanjang (executor 50, total 354). Verifikasi dinamik: 2 intent `profit_below_minimum` + max cycles 1 → exit 3 + ledger 2 baris `rejected`; ledger pending → exit 4 + tanpa sign/send; paper bersih → exit 0. Residual: graceful shutdown (M-10) belum; H-02/H-04 butuh input/data pemilik. `docs/evidence/CHANGE-RECORD-executor-m12-20261214.md`. [2026-12-14]
- M-10 partial (shutdown control file): `FLH_SHUTDOWN_SWITCH` dibaca ulang tiap siklus;
  `shutdown`/`engaged`/`1`/`true` → stop exit 0; `disengaged`/`continue`/`0`/`false`/`ok`
  → lanjut; hilang/tidak terbaca/tak diketahui → stop exit 4. +1 unit test (executor 51,
  total 355). Dinamik: shutdown → exit 0 sebelum proses; garbage → exit 4; disengaged →
  lanjut 2 kandidat. Catatan: ini kontrol file, BUKAN penanganan sinyal OS
  SIGTERM/SIGINT (masih tertinggal karena zero-dep + `#![forbid(unsafe_code)]`).
  `docs/evidence/CHANGE-RECORD-executor-m10-20261214.md`. [2026-12-14]
- H-04 slice decimals/amount: `parse_intent` dan `decide` menolak asset >30, native 0/>18, dan est >30 (`Invalid*Decimals`); asset 0 dan batas 30/18/30 diterima; +3 test (live 64, total 314). Registry/slippage/ABI tetap open. [opencode 2026-12-14]
- H-04 slice identitas/timing/limit: `parse_intent` menolak id kosong/whitespace dan snapshot > expiry; `decide` menolak id kosong, chain 0, snapshot > expiry/now, gas 0, max fee 0, priority > max fee (`InvalidId/Chain/Timing/Limits`); +3 test (live 67, total 317). Registry/oracle/slippage/multi-route/ABI tetap open. [opencode 2026-12-14]
- H-04 integration/e2e rejection: `execute`/`execute_with_ledger` tests untuk 7 kasus invalid (id, chain 0, timing, limits) membuktikan reject sebelum sign/send dan tanpa ledger `planned`; +2 test (live 69, total 319). Production logic tidak berubah. [opencode 2026-12-14]
- `flh-reconciliation::reconcile`: receipt tanpa delta DAN tanpa fee kini `Err(ReconError::MissingData)` (data hilang ≠ nol), bukan `Ok(net=0)` ambigu; fees-only/single-aset/mixed/reverted/expired/unknown/overflow tidak berubah; +1 test net (test zero-activity diganti, fees-only ditambah). [opencode 2026-12-14]
- `tools/flh-bridge`: `SIGNER_CMD` split whitespace diubah menjadi parser tanda kutip; path ber-spasi dapat dijalankan. `tools/flh-bridge/test/bridge.test.mjs` menambah test path ber-spasi dan fail-closed kutip tidak konsisten. `tools/flh-bridge/README.md` mencantumkan konvensi kutip.
- `apps/executor`: `run_live` membaca ulang `FLH_KILL_SWITCH` setiap siklus; path hilang/tidak terbaca → engaged fail-closed. `runner.rs` menambah 2 unit test; `main.rs` meneruskan path. Verifikasi dinamik: `LIVE PLAN cand-1` lalu stop saat engage (dry-run, tanpa signing/sending). `docs/evidence/CHANGE-RECORD-executor-h01-20261213.md`.
- `crates/live` bridge test portability (Windows): `closed_bridge_is_reported_not_panicked` memakai `true` (tidak ada di Windows → `SpawnFailed`); kini `cmd /C exit 0` di Windows, `true` di non-Windows. Test-only, logika produksi tidak berubah. Full gate ulang: 319/0 dev+release, clippy/fmt bersih, executor exit 2, bridge 5/5. [opencode 2026-12-14]
- Paper first-run fixes (dari run binary dry-run lokal + fake bridge, tanpa network/sign/send): `recover_ledger` kini Resume pada ledger hilang (sebelumnya error → run pertama selalu refused; +1 test); normalizer signer `ensure_expected_signer` menerima expected tanpa `0x` sesuai format simpan config executor (sebelumnya pin dari config selalu “konfigurasi tidak valid”). Hasil paper: `LIVE PLAN paper-cand-1 … (tidak ditandatangani)`, ledger `planned`+`planned_result`, exit 0. Full gate ulang: 320/0 dev+release (live 70), clippy/fmt bersih, executor default exit 2. SIMULATED/PAPER — bukan bukti profit/live. [opencode 2026-12-14]
- Port QNA → FLH (MIT): `crates/risk-policy/src/drawdown.rs` — adaptasi `DrawdownMonitor` dari `C:\qna_main\quant_nanggroe\engine\risk\drawdown.py` (commit sumber `01ef6254`, file bersih di HEAD `322bf4fea`; atribusi di header modul). Diport: peak tracking, current/max drawdown, `bars_since_peak`, equity tak terukur = breach tanpa meracuni peak, snapshot/restore dengan latch rusak permanen. Adaptasi FLH: float/pandas → `Amount`+bps integer (ceil), cap konstitusional 10% QNA tidak dibawa (limit = `max_dd_bps` operator 1..=10000), tanpa sentinel re-baseline, mismatch decimals = invalid; CVaR/risk-of-ruin/recovery-time tidak diport. +7 test (risk-policy 30). Belum di-wire ke `RiskGate` (menunggu keputusan owner atas limit+sumber equity); semantik gate tidak berubah. Full gate: 327/0 dev+release, clippy/fmt bersih. [opencode 2026-12-14]
- Drawdown 10% terpasang sebagai nilai config yang bisa diedit: owner ratifikasi `1000` bps 2026-12-14 (“ya”); `PolicyConfig.max_drawdown_bps` (default `None`), parser executor `policy.max_drawdown_bps` (validasi 1..=10000), preflight wajib set (16 cek), contoh `max_drawdown_bps = 1000` di `config/flh.example.toml`; SPEC-CONTRACT + change note diperbarui. Nilai dihitung terhadap equity aktual masih menunggu sumber equity (H-02) — field ini belum dievaluasi `RiskGate::evaluate`. +1 test config range (executor 41, total 328/0 dev+release, clippy/fmt bersih). [opencode 2026-12-14]
- Swarm audit fixes (4 agen read-only, konsolidasi parent): `FLH_DRY_RUN` tidak diset kini default dry-run=true dan nilai invalid menolak start (sebelumnya unset/invalid = submit — fail-open); `decide` menolak `MissingLimit("max_slippage_bps")` bila None; `parse_intent` menolak receiver/token alamat nol; 2 `expect` produksi di drawdown diganti pola tanpa panic; `#![forbid(unsafe_code)]` di bin executor/scanner; +5 test reconciliation spec (break-even, included loss, multi-entry, decimals/chain mismatch, symbol-differs, fees>i128). Total 335/0 dev+release (live 71, executor 42, reconciliation 14). Dokumen status disinkronkan ke 335 (README/EVIDENCE/MASTER PLAN). Sisa swarm yang belum dikerjakan: host-allowlist bridge + wiring reconciler (butuh keputusan owner H-02/H-04). [opencode 2026-12-14]
- Bridge hardening lanjutan (sisa swarm): URL RPC dengan userinfo selalu ditolak; `FLH_RPC_ALLOWLIST_HOSTS` menegakkan hostname allowlist bila diset; `eth_getBlockByNumber` ditambah ke whitelist read-only agar `nonce_tx` yang sudah terimplementasi berfungsi (sebelumnya dead-path fail-closed); stderr signer di-drain tanpa log + stdout signer dibatasi total 8192; stderr proses bridge di Rust kini `Stdio::null`. Bridge test 8/8 (+3: userinfo, allowlist cocok/tidak, nonce_tx). Nilai host allowlist tetap keputusan owner via env. [opencode 2026-12-14]
- Model proxy ala-OpenCode (`tools/model-proxy`, crate terpisah std-only): daemon loopback dengan auto-detect katalog upstream (probe `/models` + cache 60s), auto-catalog gabungan, round-robin + fallback saat lag/gagal transport (5xx/429/timeout), `/health` + halaman status, auth token opsional via env; skrip Windows startup hidden (`install-startup.ps1`, ONLOGON `-WhatIf` terverifikasi, belum diregistrasi). Smoke lokal: katalog 68 model dari 9Router lokal. Provider `flh-proxy` juga didaftarkan di config DevEco pengguna (di luar repo). Paperclip dihapus total dari mesin ini (uninstall npm + direktori instance) atas instruksi pemilik. Rencana: `docs/plans/MODEL-PROXY-OPENCODE-PLAN.md`. [opencode 2026-12-14]
- OpenCode proxy (`tools/opencode-proxy`, crate terpisah std-only): daemon loopback `127.0.0.1:20130` yang membungkus **OpenCode CLI itu sendiri** — request OpenAI-compatible diterjemahkan ke `opencode run --pure --format json` (dir tmp kosong, tanpa `--auto`), katalog auto dari config OpenCode + cache `models.json` (tanpa memanggil `opencode models` yang teramati hang), fallback round-robin ke model `:free` lain saat gagal/429/timeout. Shortcut Desktop “OpenCode Proxy” menjalankan launcher-nya (auto-build, status katalog gratis ke `OpenCode-Proxy-Status.txt`); provider `opencode-proxy` didaftarkan di DevEco. Smoke nyata: chat via `9router/combo` balas lewat delegasi. [opencode 2026-12-14]
- Finalisasi gap offline terakhir (audit 3 peran): ledger kini state-machine order-sensitive (`planned_result` palsu tidak membersihkan pending, error setelah dry-run kembali pending, submitted setelah dry-run invalid, konflik hash submitted invalid) + TOCTOU rescan setelah append `planned` (duplikat race abort sebelum sign); executor replacement-check benar-benar STOP, kill switch re-read tiap siklus + approval expiry dicek ulang, sidecar loss korup STOP + tulis atomik, env strict, JSON escape, redactor+metrics, exit 2 bila sesi error; `--preflight-intent <path>` parity memakai `decide` yang sama; bridge allowlist host kini wajib. Bridge 9/9. Total 350/0 dev+release (live 79, executor 48). [opencode 2026-12-14]
- Penyelesaian akhir offline: bridge Rust kini reader-thread + timeout per panggilan (`FLH_BRIDGE_TIMEOUT_MS`, default 20000 seperti Node) agar bridge hang tidak menggantung executor; semua output executor memakai `logln!` anti-panic broken-pipe; gate `main` kini pada hasil parse config (bukan hanya presence); toolchain dipin `1.100.1` + image CI `rust:1.100.1-slim` (terverifikasi ada di Docker Hub) dan CI menambah release-test + job bridge `node:20`. Tetap 350/0 dev+release, bridge 9/9; paper 2 kandidat tetap `LIVE PLAN` tanpa sign. Sisa yang belum: wiring journal (keputusan ledger-vs-journal), timeout thread bukan pengganti desain lock multi-proses, nilai live H-02/H-04 (data/keputusan owner). [opencode 2026-12-14]
- Lanjutan: single-instance lock per ledger (`<ledger>.lock`, create_new; instance kedua ditolak exit 2, lock dibersihkan saat drop), `append_ledger` kini fsync, journal mode 0600 di Unix, nama key config tak dikenal tidak lagi di-echo (`<unknown>`). Total 351 (executor 49). [opencode 2026-12-14]
- Multi-RPC + multi-sumber (paper/offline): bridge mendukung `FLH_RPC_URLS` failover berurutan khusus gagal transport (semua URL tetap wajib lolos https/tanpa-userinfo/host-allowlist; error level-RPC tidak di-failover); ingestion menambah `ConsensusFixtureProvider` — snapshot hanya keluar bila semua fixture provider sepakat (block/capture/paused/liquidity), beda pendapat = `SourceDisagreement` fail-closed. Bridge 11/11 (+2), ingestion 8 (+1). Multi-wallet/multi-exchange/multi-API live tetap blocked: signer per wallet, deployment venue terverifikasi, dan allowlist provider adalah keputusan+data pemilik (ADR), bukan kode. [opencode 2026-12-14]
- Ratifikasi lembar keputusan pemilik (chat “setuju”, 2026-12-14): rekomendasi di `docs/plans/OWNER-DECISION-SHEET-2026-12-14.md` disetujui sebagai pendekatan (slippage/freshness paper, allowlist wajib tanpa hostname karangan, pilot venue tunggal terverifikasi, satu signer eksternal pemilik, single-numeraire H-02, merge manual Codeberg bukan force, perbaikan izin GitHub oleh pemilik). Nilai/data konkret per item tetap menunggu pemilik. [opencode 2026-12-14]
- Discovery arbitrase lintas-venue: `RouteSearch::discover` kini juga menghasilkan siklus 2-leg dengan leg balik di venue VerifiedOnchain lain (beli A→B di venue-1, jual B→A di venue-2), id deterministik dengan suffiks venue kedua; same-venue tidak berubah. +1 test fixture (strategy 11, total 352). `est_net_profit` discovery tetap floor 0 — profitabilitas tetap ditentukan simulator+gate dengan quote/fee fixture berlabel, bukan tebakan discovery. [opencode 2026-12-14]
- Finalisasi gap offline (audit 3 peran read-only + perbaikan parent): executor — replacement-check kini benar-benar STOP (sebelumnya hanya mencetak lalu lanjut), kill switch dibaca ulang tiap siklus + approval expiry dicek ulang, sidecar loss korup STOP + tulis atomik tmp/sync/rename + gagal persist STOP, env numerik strict, JSON escape ledger, redactor+metrics ter-wire; config — slippage ≤10000, freshness ≥1, amount digit-only + decimals ≤30, pin signer wajib 40-hex; journal — seq checked + torn-tail dipotong; telemetry — keyword baru (password/mnemonic/credential/x-api-key/token:), allowlist metrik, total saturating, validator CorrelationId; live — chain_id desimal tidak lagi diparse hex, respons bridge wajib id cocok + key result, status receipt strict 0/1, yParity via try_from, tokenizer command sadar-kutip, baca respons terbatas 2MB, validasi signer/hash kanonik, decide menolak alamat nol/pendek + drawdown missing/range + slippage range, polls=0 (non-dry) ditolak sebelum sign, signature/receipt dibatasi bentuk+batas tx, parser intent menolak limit nol + id kontrol, ledger mencatat kedua identifier + submitted_at overflow invalid; tx — chain_id 0 + skalar >u64 ditolak, signature r/s nol/≥n ditolak; reconciliation — chain_ref_eq via PartialEq, id/address kosong MissingData, cabang tak tercapai dibuang; bridge — allowlist host kini WAJIB (kosong = RPC ditolak). CI: tambah release test + job bridge node:20. Docs: runbook pause-kill/restart-recovery/pending-duplicate + security pointer. Sisa: wiring reconciler/registry/route/equity (H-02/H-04) butuh keputusan+data owner. [opencode 2026-12-14]

### Verified

- `cargo build --offline --locked` OK; `cargo test --offline --locked` 283/0 dev dan release; clippy `-D warnings` bersih; `cargo fmt --check` bersih; executor default exit 2; 22 package; bridge 5/5 (M-01 closed); H-01 runtime re-read verified. [Desktop clone, 2026-12-13]

---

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

## [Archive] — publication/evidence before 2026-12-13

Arsip publikasi/evidence; entri terkini ada di `[Unreleased]` atas.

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
