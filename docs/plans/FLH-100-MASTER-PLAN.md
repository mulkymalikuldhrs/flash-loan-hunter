# Flash Loan Hunter — Master Plan 100% / Shipping Candidate (2026-12-13)

> Status: v1.2 core + v1.3 delta (2026-12-13). T0.6 independent plan critique (`deleg_fe803743`) selesai: 13 findings dan 10 must-fix diterapkan/tercatat sebagai review log di §12.1. Replan v1.3 ditambahkan sebagai §0; riwayat v1.2 dipertahankan.

**Status:** Dokumen induk terpadu. Plan, peta komponen/tugas, dokumentasi ulang, shipping candidate, dan profit-readiness.
**Tanggal:** 2026-12-13.
**Repo:** `flash-loan-hunter` (clone dari GitLab; HEAD `1cf825a4b5193842a2e2d48768a07331e42ee750`, branch `main`, working tree clean sebelum perubahan dokumen).
**Batas:** Ini plan/bukti, bukan eksekusi live. Tidak ada mainnet/live trading, unaudited production, jaminan profit, kredensial, atau transaksi. Shipping di sini = **release candidate pilot**, bukan promosi mainnet/production.
**Label:** `VERIFIED` = dijalankan/dibuktikan; `HISTORICAL` = data lama; `INFERENCE` = inferensi; `PROPOSED` = usulan; `UNKNOWN` = belum terverifikasi. Klaim protokol/on-chain wajib dibaca ulang; dokumentasi vendor ≠ audit/on-chain.

---

## 0. Replan v1.3 delta (2026-12-13)

- P0.2 remote sync dipromotkan ke gate; README canonical (relative links, gated prototype, 319/22); branch policy `feat/live-trading`.
- P0.1 decisions blocking sebelum code; P0.3 docs canonicalization; P0.4 T0.7/CI assertion.
- P1.2 menggabung `T1.2`+`T2.2`; `T2.3`→P1.9; `T2.4`→P1.7; `T2.5`→P1.8; `T4.1` dipecah minimal (P2.7) vs full (P3.1).
- P1 sebelum P2; P2.5 paper/fixture, P2.6 testnet; P3 shipping candidate; P4 mainnet/expansion.
- Tidak ada scope baru; “100%” tetap G0-G7 scoped pilot, bukan profit/mainnet guarantee.
- Replan status: planning/owner approval pending; no code/live/funding/commit/push. Source: replan v1.3 `2026-12-13_045000-flh-replan-v1-3.md` (owner planning dir; bukan artefak repo).

---

## 1. Ringkasan eksekutif

FLH adalah prototype Rust/Node untuk menemukan, mensimulasikan, dan (kepada) mengeksekusi operasi atomik flash-loan/arbitrage/liquidasi pada EVM dan Solana. Saat ini:

- Build/test bersih: `cargo build --offline --locked` OK; `cargo test --offline --locked` **355 pass / 0 failed** dev dan release; clippy `-D warnings` bersih; `cargo fmt --check` bersih; executor default exit 2 (disabled-by-default). 22 package (20 crate + 2 apps). [VERIFIED di clone Desktop]
- Jalur live/PLAN ada di `crates/live` + `tools/flh-bridge`, tetapi **belum ada signing/broadcast on-chain** dan belum ready untuk live. Default tetap fail-closed. [VERIFIED kode/test]
- Audit menemukan H-01..H-06 dan M-01..M-12. H-01 kill switch start-only — **FIXED 2026-12-13** (`CR-FLH-20261213-03`): runtime re-read, fail-closed reload, 2 unit test, dynamic plan→stop; H-02 loss/reconciliation inkomplet (runner no-receipt konservatif +1 test; success-but-loss butuh PnL reconciliation; persistensi `loss_today` open); H-03 dedup in-proses terhubung (runner `GuardedBridge` + `IdempotencyGuard`, +1 test); executor `execute_with_ledger` menolak replan/resend via `resume_action`; restart lewat ledger; H-04 intent tidak divalidasi ulang/slippage/ABI; H-05 chain ID binding + empty-signer fail-closed + signer di planned sudah; allowlist endpoint belum; pinning signer address wajib di preflight (`live.signer_address`) + bridge enforce, butuh owner mengisi alamat publik; H-06 docs/claim drift. M-01 quoting path ber-spasi — **closed 2026-12-13** (`CR-FLH-20261213-02`, bridge 5/5); M-12 first+second pass 2026-12-14: exit 3 untuk reject in-loop, 2 untuk error/fail-closed, 4 untuk stop butuh reconcile (pending/replacement/budget), 0 bersih; M-10 partial 2026-12-14: kontrol file `FLH_SHUTDOWN_SWITCH` (stop exit 0, kontrol rusak exit 4); sinyal OS SIGTERM/SIGINT masih tidak ditangani. [VERIFIED static + sebagian dynamic]
- Riset protocol/economics dan security/threat model selesai. Mekanisme flash loan umumnya atomic borrow→operate→repay/revert; principal bisa nol, tetapi gas/fee/infra/key/MEV tidak nol. EOA bisa memulai, tetapi logika callback biasanya butuh receiver contract/program. Profit 2026 di blue-chip dua-pool sangat kompetitif; builder/validator sering mengambil sebagian besar profit kasar. [SECONDARY/INFERENCE]
- Dokumen lama 207/21 dan 232/21 hanya historis/skeleton; active docs sekarang **355/22**. Historical release tetap memakai angkanya dengan catatan rekonsiliasi; bukan bukti kemajuan live.

**Kesimpulan:** FLH layak dilanjutkan ke foundation/safety dan pilot read-only/simulasi, tetapi **belum shipping candidate** dan **belum profit-ready**. “Siap mencari profit” bukan “jaminan profit”; yang harus dibangun adalah pengukuran edge bersih, akuntansi/loss yang benar, state/idempotency/reconciliation, kill switch, verification, e2e, review, dan pilot testnet terkontrol.

---

## 2. Definisi 100%, skop, non-goals

**“100%”** = complete delivery terhadap skop eksplisit berikut, bukan 100% profit/mainnet/production:

1. H-01..H-06 ditutup dengan test gagal dulu lalu lulus; M-01/M-12 ditutup atau diterima dengan catatan.
2. State machine + persistence crash-safe; kill switch reaktif; state-before-send/idempotency; reconciliation/PnL/loss budget; verifikasi ulang intent; bridge hardening.
3. E2E matrix lengkap (success/revert/timeout/hash mismatch/NoReceipt/restart pending/duplicate/kill while running/signer-chain mismatch/malformed/RPC outage/reorg/replacement) dan CI clean dari checkout bersih.
4. Pilot per jaringan: minimal read-only scanner + simulator; lalu satu adapter/strategi di testnet dengan dana yang jelas (faucet/testnet tokens atau dana kecil yang disetujui) dan fee payer/sponsor yang disetujui.
5. Threat model, adversarial test, security/supply-chain review, dokumentasi/runbook, re-audit independen.
6. Dokumentasi/evidence konsisten dengan CI/commit; tidak ada klaim tanpa bukti.

**Skop 100%, gate, dan disposition M:**

| Peringkat | Isi | Gate | Status |
|---|---|---|---|
| P0 | H-01..H-06; M-01..M-04; M-08..M-12 first pass (toolchain pin, CI count/e2e, ledger fsync, shutdown, exit code); state/persistence/kill/ledger/config/types | P0 gate: H-01..H-05 closed, e2e, state/recovery/idempotency, security minimal, owner approval | Belum |
| P1 | Read-only/fixture pilot: scanner/simulator, zero-dep/paper mode, no funding/no signing/no submit | P1 exit: fixture/paper evidence, reproducible, no live | Belum |
| P2 | Testnet execution: satu engine/venue/strategi, fee payer/funding/limits, minimal satu success + failure drill, reconciliation, go/no-go | P2 gate: P0 + e2e + security minimal (threat model + subset adversarial) + owner approval; H-06 docs drift closed/updated; full security/re-audit tidak wajib | Belum |
| P3 | Production/mainnet: full adversarial, independent audit/re-audit, docs/runbooks, mainnet readiness, capital/risk/legal/ops, explicit approval | P3 gate: P0/P2 + full security/re-audit + audit/mainnet readiness + owner/risk approval; mainnet/execution only | Belum |

**Disposition M:** M-01/M-12 blocking atau accepted; M-02/M-03/M-04 dan M-08..M-12 first pass; M-05..M-07 tracked kecuali terbukti exploitable (coverage/statis, bukan bukti bug bebas). Setiap M-ID harus punya task/test/evidence atau residu tertulis. Tabel ini menggantikan definisi H-only di muka.

**Catatan skop/dana:**
- Blueprint v0.4/security memo menyebut pilot EVM + Solana. Pilihan: (a) dua engine dengan bukti terpisah per engine, atau (b) satu chain/venue dengan scope override terdokumentasi + approver. Ini **PROPOSED/OWNER DECISION**, bukan fakta; ADR-014/R-07/T5.1 harus menyatakan mana yang menyetui pengecualian.
- **Dana kecil** = faucet/testnet tokens, bukan aset nyata. Dana nyata/aset nyata (termasuk testnet) butuh ADR-014 + owner/risk approval + fee payer/downside budget. Jika tidak ada, faucet-only/paper mode adalah P1, bukan P2.
- Metode simulasi (runtime EVM/Solana vs model/accounting paper) dan sumber data (allowlisted RPC vs fixture/replay) keputusan owner; mark UNKNOWN/PROPOSED sampai dipilih. Zero-dep build bukan supply-chain/audit.

**Non-goals / batas tegas:**
- Mainnet, live trading, dana nyata, otonomi penuh tanpa approval owner dan gate terpisah.
- Jaminan profit/ROI; “tanpa biaya/tanpa modal sama sekali/bebas risiko”.
- Multi-chain/multi-protocol/multi-strategi sekaligus dalam satu fase.
- Menggantikan protokol/auditor pihak ketiga yang sudah di-audit; pilot memakai protokol resmi/terdokumentasi, dengan catatan dokumentasi bukan audit independen.
- AI memegang key, memilih endpoint bebas, mengubah limit/policy, atau mengirim transaksi (L4 dilarang).
- Menambah dependency eksternal tanpa keputusan tertulis; target zero-dependency Rust dan minimal dependency Node yang ada.
- Commit/push/deploy/publish/pesan eksternal tanpa authorization eksplisit.

**Arsitektur:** pertahankan workspace Rust + Node bridge. Tambahkan state/persistence dan reconciliation eksplisit; jangan tambah database/baru tanpa alasan. Dua engine independen (EVM/Solana) dengan control plane bersama; tidak ada atomicity lintas-chain. AI plane read-only, tanpa jalur key/signer/submit. Executor disabled-by-default, dry-run default, fail-closed.

**Tech stack:** Rust saat ini `channel = "stable"` dengan rustc/cargo 1.100.1; exact toolchain/target pin dan CI assertion adalah **PROPOSED/M-08**, belum dipasang (lihat M-08). Workspace zero-dependency idealnya, Node 20+ untuk bridge, JSONL + snapshot atomik, fake RPC/signer dan fork/local validator untuk e2e/CI. Testnet hanya pada fixture/kerangka yang eksplisit diotorisasi.

---

## 3. Peta komponen (semua 22 package + pendukung)

| Komponen | Tanggung jawab | Status sekarang | Fase/task | Catatan/risiko |
|---|---|---|---|---|
| `crates/domain` | tipe uang/chain/token/candidate/policy result | skeleton verified 22 tests | T1.5 | Decimal/amount type; jangan campur native/asset |
| `crates/registry` | allowlist deployment/token/venue + versioning | skeleton verified 9 | T3.1 | Wajib provenance/status; unknown reject |
| `crates/ingestion` | event/polling/checkpoint/freshness; fixture/replay offline | skeleton verified 7 | T1.5/T3.3 | No live RPC; fail-closed |
| `crates/evm-engine` | EVM client/nonce/gas/tx lifecycle | skeleton verified 3 | T2.5/T3.3 | Dependency/ADR bila client nyata |
| `crates/solana-engine` | Solana client/account/instruction/blockhash | skeleton verified 3 | T2.5/T3.3 | Rent/fee payer/compute/commitment |
| `crates/adapter-aave` | Aave encoding/callback/repayment | skeleton verified 10; status Unsupported | T3.4 | Fee/decimals/allowance; no hard-code |
| `crates/adapter-balancer` | Balancer V2/V3 | 9; Unsupported | T3.4 | V2 vs V3 beda; jangan salin callback |
| `crates/adapter-uniswap-v2` | V2 flash swap | 9; Unsupported | T3.4 | Effective fee 30.09 bps; invariant |
| `crates/adapter-uniswap-v3` | V3 flash | 9; Unsupported | T3.4 | Fee tier/pool; oracle |
| `crates/adapter-kamino` | Kamino Solana | 9; Unsupported | T3.4 | Fee token/program/market |
| `crates/adapter-solend` | Solend legacy | 9; inactive | T3.4/tidak dipakai | Dokumen usang/deprecated; fresh audit |
| `crates/simulator` | simulasi/accounting + fixture | skeleton verified 15 | T1.5/T3.3 | Bukan runtime EVM/Solana; label model |
| `crates/strategy` | discovery/route deterministik | skeleton verified 10 | T3.1/T3.4 | Satu strategi; registry |
| `crates/risk-policy` | allowlist/limits/net-profit/kill state | skeleton verified 30; drawdown port QNA, `policy.max_drawdown_bps` editable (contoh 1000) | T1.3/T1.5/T2.3 | Fail-closed; wiring loss budget |
| `crates/signing-interface` | abstraksi signing; no key | skeleton verified 11 | T1.4/T2.4 | Signer terpisah/policy-limited |
| `crates/broadcaster` | RPC/relay adapter + IdempotencyGuard | skeleton verified 8; guard wired di runner via GuardedBridge (in-proses); restart ledger | T2.2/T2.4 | H-03; allowlist/chain/signer |
| `crates/reconciliation` | receipt/final status/PnL | skeleton verified 14; belum dihubungkan | T2.3 | H-02; unknown/reorg |
| `crates/ai-advisory` | AI read-only/profile/SSRF | skeleton verified 24 | T5.2 | No key/shell/submit; policy automatic dilarang |
| `crates/telemetry` | metrics/traces/redacted logs | skeleton verified 8 | T1.4 | Alert/exit code/redaction |
| `crates/live` | live PLAN/bridge/JSONL/RLP/Keccak | skeleton verified 79 | T1.1-T2.5 | H-01..H-05; dry-run/PLAN |
| `apps/scanner` | read-only scanner; default reject-all | skeleton verified 4 | T3.1/T3.3 | No live send |
| `apps/executor` | skeleton verified 51; disabled default | T1.1-T2.5 | H-01 closed; H-02..H-04; default exit 2 |
| `tools/flh-bridge` | RPC/signer bridge; JSON-lines; whitelist/https | 5/5 test (M-01 closed) | T2.4/T2.5 | Allowlist/chain/signer binding; quoting |
| state/persistence (baru) | state machine/JSONL/snapshot/recovery | belum ada | T1.1/T1.2 | Pending sebelum side effect; no blind resend |
| ledger/monitoring (existing/ baru) | JSONL/fsync/escaping/exit/alert | sebagian | T1.4/T2.3/T4.2 | fsync/escaping/permission/retensi |
| signer (eksternal) | key-holding/policy-limited | belum ada/owner-gated | T0.3/T2.4 | KMS/HSM/remote; no key in repo |
| docs/plans/evidence/runbooks | plan/ADR/change/runbook/release/baseline | ada/partial | T0.7/T4.2/T4.3 | Dokumentasi ulang; no stale 207/232/21 |

Catatan: 20 crate + 2 apps = 22 package. Test counts per package saat ini: domain 22, registry 9, ingestion 8, evm 3, solana 3, adapter-aave 10, balancer 9, uniswap-v2 9, uniswap-v3 9, kamino 9, solend 9, simulator 15, strategy 11, risk-policy 30, signing-interface 11, broadcaster 8, reconciliation 14, ai-advisory 24, telemetry 8, live 79, scanner 4, executor 51 = 355.

---

## 4. Rencana tahap per tahap

Urutan wajib: Fase 0 → 1 → 2 → 3 → 4 → shipping candidate. Mainnet terpisah dan tidak dieksekusi. Jangan lanjut ke testnet live bila safety/e2e belum lulus. Gate bertingkat: P2/testnet butuh H-01..H-05 + e2e + security minimal (threat model + subset adversarial) + owner approval; H-06/docs full + full security/re-audit hanya untuk P3/production/mainnet. Jangan set `FLH_DRY_RUN=0` sebelum gate bertingkat yang bersangkutan lulus dan owner approve.

### Fase 0 — Governance, riset, verifikasi, dokumentasi ulang (no code)

**Tujuan:** kunci skop/ADR/change record, verifikasi baseline, selesaikan riset, re-document, dan siapkan peta tugas.

- **T0.1 Freeze 100% scope, ADR-013, change record.** Output: `docs/decisions/ADR-013-live-execution.md`, `docs/evidence/CHANGE-RECORD-live-pilot.md`, indeks `docs/EVIDENCE.md`. Acceptance: ADR/change record ada, koheren blueprint v0.4; owner approval eksplisit; no mainnet/profit claim; open decisions tertulis. Status: PROPOSED — belum ada owner approval/ADR.
- **T0.2 Riset protocol/economics.** Output `protocol-economics.md` (489 lines; 34 sumber; G0-G5; 10 open questions). Status: COMPLETE.
- **T0.3 Riset security/threat model.** Output `security-threat-model.md` (1032 lines; S1-S33; adversarial matrix; G0-G8). Status: COMPLETE.
- **T0.4 Verifikasi repo/WBS.** Output `repo-workbreakdown.md` (748 lines; baseline 270/22; H-01..H-06/M-01..M-12; gap-to-WP; WBS 2-10 menit; docs drift). Status: COMPLETE.
- **T0.5 Synthesis + source register + feasibility.** Output `research-synthesis.md`, `source-register.md` (R01-R65 + I01-I06), `feasibility.md`. Status: COMPLETE.
- **T0.6 Independent plan critique.** Adversarial review of scope/assumptions/acceptance/gates; output findings and revisions. Status: **COMPLETE** — review `deleg_fe803743` selesai (13 findings, 10 must-fix); revisi diterapkan/tercatat di §12.1 review log; plan v1.2.
- **T0.7 Baseline + docs drift.** Baseline VERIFIED (270/22, clippy/fmt clean, exit 2, bridge 5/5 (M-01 closed); scratch `BASELINE-2026-12-13.md`). Docs drift fix/README replacement/CI assertion: PERFORMED in this document's documentation pass (see §7), but no commit/push; repo docs are changed in Desktop clone, not pushed.

**Acceptance Fase 0:** skop/ADR/change record (setelah owner approval), baseline reproducible, riset terlabel, dokumentasi konsisten, peta tugas lengkap, no secret. **Exit:** owner bisa membaca satu dokumen ini dan memutuskan next gate.

### Fase 1 — Fondasi: state/ledger/config/observability

- **T1.1 State schema/versioning/migration.** Files: `crates/state/src/lib.rs` (baru) atau `apps/executor/src/state.rs`; test `apps/executor/tests/state.rs`. States: NEW→VALIDATED→PENDING_SIGN→SIGNED→PENDING_SUBMIT→SUBMITTED→RECONCILING→FINALIZED/FAILED/REJECTED. Fields: intent_id, chain_id, receiver/selector/token, amount/decimals, nonce, signing_hash, raw_tx, tx_hash, state, timestamps, attempt, last_error, bridge_request_id. Tests: round-trip, unknown version, truncation, duplicate lines, atomic write/rename, crash between transitions. Acceptance: deterministic load/recover; corruption/unknown rejected; pending tidak hilang. Effort M.
- **T1.2 State-before-send + recovery/startup reconciliation.** Files: state, `runner.rs`, `main.rs`, tests. Tulis pending sebelum side effect; recovery start merekonsiliasi; policy unknown = pending/alert, no blind resend; idempotency key; jangan anggap “not found” = belum terkirim. Tests: crash after sign before send, after send before response, after send before ledger, restart, duplicate line, timeout, hash mismatch, NoReceipt, reorg/replacement. Acceptance: no duplicate without evidence; pending closed or pending with alert; exit/metrics benar. Effort L.
- **T1.3 Kill switch reaktif.** Files: `guard.rs`, `runner.rs`, tests. Re-read/parse each cycle (250-500 ms), detect replace/rename, use `kill_switch_from_control`; engage → stop next cycle; disengage with note → continue; missing/unknown → engaged; no submit after engage. Acceptance: engage-while-running test passes; kill latency p95 ≤500 ms/max 1 s (measured with injected engage, documented); fail-closed. Effort M.
- **T1.4 Ledger/events/metrics/exit codes/shutdown.** Files: `live.rs` ledger/fsync/escaping, `runner.rs` signal/exit, telemetry/docs, `.gitignore`. Append-only JSONL + fsync, proper JSON escaping, redaction, permissions/umask, rotation/retention; SIGTERM/SIGINT writes pending and stops; exit codes/metrics for reject/error/NoReceipt. Acceptance: tests pass; no sensitive logs; pending preserved; exit code correct. Effort M.
- **T1.5 Config strict + preflight + amount types.** Files: `config.rs`, `guard.rs`, `live.rs` types, tests. `NativeAmount`/`AssetAmount`; decimals/registry/chain/allowlist/limits; reject native/asset mismatch; preflight intent-aware; never READY if live rejects; tests path/permissions/empty/missing/unknown key/no secret echo. Acceptance: tampered config rejected; preflight consistent; decimal/overflow/empty cases pass. Effort M.

**Acceptance Fase 1:** state/persistence/crash/restart/duplicate tests pass; kill switch reactive; ledger/exit/metrics correct; no secret; preflight fail-closed. **Exit:** T1.1-T1.5 green; independent review.

### Fase 2 — Safety execution: intent/bridge/reconciliation/e2e

- **T2.1 Intent re-verification.** Files: `live.rs`, `guard.rs`, `config.rs`, maybe new verifier crate, tests. Verify registry/chain/token/decimals/selector/recipient/slippage/expiry/fee/unknown version; reject tampered/unknown/stale/expired/slippage>max/native-asset mismatch; update preflight. Acceptance: tampered intent rejected; live6 still REJECT with reason; preflight rejects bad config; no implicit default. Effort L.
- **T2.2 State-before-send + idempotency/duplicate.** Files: `live.rs`, `runner.rs`, `broadcaster/src/lib.rs`, tests. Persist raw/tx hash before send; remote hash after send; no blind resend; wire IdempotencyGuard/reconciliation; tests crash-after-send/restart/timeout/hash mismatch. Acceptance: no duplicate without evidence; no false success; pending reconciled/alert. Effort L.
- **T2.3 Reconciliation/PnL/loss budget/exit code.** Files: `runner.rs`, `reconciliation/src/lib.rs`, `guard.rs`, tests. Loss includes gas/unknown/successful-but-loss/revert/NoReceipt; wire DailyLossBudget; rollover; conservative accounting; exit/metrics/alert. Tests success-but-loss, revert, timeout, restart, rollover, overflow/decimals. Acceptance: loss/PnL tests pass; pending closed or pending with alert; exit code reflects; no fake profit. Effort L.
- **T2.4 Bridge hardening: allowlist, chain, signer binding, quoting.** Files: `bridge.mjs`, `bridge.test.mjs`, executor runner/config, tests/e2e. Endpoint allowlist/ID (not free URL); `eth_chainId` match; signer address binding (recover pubkey or signer returns address); method whitelist; quoting for paths with spaces; no secret in logs. Acceptance: bridge 5/5 including spaced-path case in CI; e2e mismatch rejects; no arbitrary URL. Effort M.
- **T2.5 E2E harness matrix + CI.** Files: fake RPC/e2e, executor tests, `.gitlab-ci.yml`. Matrix: success/revert/timeout/hash mismatch/NoReceipt/restart pending/duplicate/kill while running/signer-chain mismatch/malformed/RPC outage/reorg/replacement. Assertions state/ledger/exit/metrics; CI jobs unit/clippy/fmt/release/bridge/e2e/artifact/secret/dependency; clean checkout; current 353/22 (baseline 270/22; H-01 + T1.1 journal) and new tests pass. Acceptance: matrix passes; CI clean; e2e 3 clean consecutive runs with no misleading retries; flake budget documented; count increases with new tests. Effort L.

**Acceptance Fase 2:** H-01..H-05 retest green; e2e 100%; state/ledger reconciliation no unexplained duplicate/loss; exit/metrics correct; CI clean. **Exit:** Fase 3 may start; no `FLH_DRY_RUN=0`/live sign/submit yet.

### Fase 3 — Adapter/simulator/testnet pilot

- **T3.1 Pilot scope + deployment/registry verification.** Files: `docs/protocol-registry/*`, `crates/registry/*`, `docs/decisions/ADR-014-pilot-scope.md`, config. One chain/cluster, one protocol/market, one token/asset, one strategy; verify address/program/code hash/fee/pause/liquidity from source/deployment; status `documented` vs `verified-onchain`; no hard-coded fee. Acceptance: registry entry complete with URL/date/hash; explicit status; fail-closed fallback. Effort M.
- **T3.2 Receiver contract/program (minimal, verified).** Files: `onchain/` or `contracts/` (new), tests/fixtures, deployment record, docs. Implement minimal callback auth, token/amount/fee checks, repayment/allowance, no unnecessary admin/upgrade; language/runtime per chain; unit/fork/validator tests; independent review per risk; deploy testnet; record address/bytecode hash/verification. Acceptance: callback auth/false/return/allowance/fee-on-transfer/rebasing default unsupported/reentrancy/order tests; deployment hash matched; success/fail paths; no secrets. Effort L.
- **T3.3 Simulator integration + test vectors.** Files: `simulator/*`, adapters, fixtures, fuzz. Full-tx simulation (borrow/custom logic/repayment/fee/rounding/gas/compute/min output/revert), fork/local validator, negative tests, snapshot chain/slot/config. Acceptance: vectors pass; fork/local validator; no live; counterexample replayable; clarify simulation ≠ inclusion/profit. Effort L.
- **T3.4 Adapter implementation + tests.** Files: pilot adapter, simulator, registry, tests. Encoding/callback/repayment/fee/rounding/order/error mapping; no hiding differences; registry status; no auto venue; nonstandard tokens default unsupported; fee state/pause. Acceptance: adapter tests/fuzz/integration pass; negative/fuzz; registry verified/document; review approved; no live. Effort L.
- **T3.5a Paper/fixture pilot (P1).** Files: fixtures, scanner/simulator reports, runbooks. No funding/no testnet tx/no signing/submit. Measure reproducible candidates, costs/failure model, evidence. Acceptance: fixture/paper reproducible; P1 exit evidence; no live/profit claim. Effort M.
- **T3.5b Testnet execution (P2).** Files: runbooks, drill scripts, `docs/evidence/TESTNET-PILOT-*.md`, non-secret config. Fee payer/funding/limits explicit (faucet or approved small funds; real funds require ADR-014 + owner/risk approval). Measure actual cost/latency/failure; drills pause/kill/restart/duplicate/rollback; monitoring/alert; re-audit subset; go/no-go with evidence. Acceptance: minimal satu success + failure drill; ledger/state/exit correct; High/Critical closed or written waiver with compensating controls; no live/mainnet; no secret. Effort L.

**Acceptance Fase 3:** P1 exit for T3.5a (fixture/paper reproducible, no funding/no tx); P2 go/no-go for T3.5b (minimal success + failure drill, ledger/state/exit, no live/mainnet); receiver/program hash verified; e2e/drill; go/no-go documented. **Exit:** Fase 4 hardening/docs/re-audit; shipping candidate review.

### Fase 4 — Hardening/documentation/re-audit

- **T4.1 Security review + adversarial tests + supply chain.** Files: `docs/security/threat-model.md`, audit scope, adversarial tests, dependency/CI. Implement T0.3 threat model; EVM/Solana adversarial; invariants/fuzz/formal; secret/dependency/CI/SSRF/AI egress; fix High/Critical; retest; residual risk. Acceptance: review/adversarial matrix/security scans; severity matrix + audit tier/scope/provider; independent review for deployed/real funds/P3; every High/Critical accepted needs written waiver + compensating controls + owner/risk owner + expiry, else NO-GO; no secrets/live. Effort L.
- **T4.2 Documentation/evidence/runbooks/ADRs.** Files: README/CHANGELOG/EVIDENCE, runbooks, ADRs, change record, baseline/testnet/re-audit, protocol registry. Generate counts/status from CI; accurate exists/does-not-exist; fix 207/232/270/22; runbooks start/stop/pause/kill/restart/recovery/incident/secret rotation/rollback; evidence register; link checker; operator dry run; version/date. Acceptance: docs dry-run passes; claims traceable; no stale count; secrets absent; independent docs review. Effort M.
- **T4.3 Re-audit/independent review + go/no-go.** Files: re-audit, findings, go/no-go. Compare acceptance/AC, evidence/commit/test, findings, gaps, residual risk, owner decision; mainnet readiness checklist (no execution). Acceptance: re-audit report; residuals with owner/mitigation/expiry; written go/no-go; no live/funding; mainnet not run. Effort M.

**Acceptance Fase 4:** no Critical/High unresolved (or accepted waiver), docs consistent, re-audit clean on H-01..H-06/M-01/M-12, shipping candidate checklist complete. **Exit:** shipping candidate review/owner decision.

### Fase 5 — Shipping candidate (local release candidate; no publish/deploy/mainnet)

- **T5.1 Build release candidate + artifacts.** `cargo build --release --offline --locked`; run full tests/clippy/fmt; create `dist/` with binaries/artifacts and SHA256 manifest; record commit/toolchain/lock hash; no secrets. Acceptance: release build passes; artifacts reproducible; checksums match; no live/deploy/publish.
- **T5.2 Shipping checklist + release manifest.** Fill release manifest fields (commit/tag, dependency lock digest, toolchain, build env, non-secret config, chain/protocol target, test evidence, security findings/waivers, artifact digest, provenance, rollback). All fields TBD = not a release. Acceptance: no TBD in shipped fields; evidence attached; change record/approver.
- **T5.3 Shipping review + rollback/incident readiness.** Independent review of candidate; runbooks; rollback/disable; monitoring/on-call; kill/incident drill; owner/risk sign-off. Acceptance: review passes; rollback tested/documented; no unexplained residual; owner approval; no mainnet/live.
- **T5.4 Mainnet readiness assessment (separate, no execution).** Capital/risk owner, audit scope, KMS/HSM, fee payer/downside, legal/tax/insurance, monitoring/on-call, canary/limits, explicit approval. Acceptance: checklist complete or NO-GO; no execution.

**Shipping definition:** a local, documented release candidate for the scoped pilot, with clean gates/artifacts/rollback. It is **not** publication, deployment, mainnet, or unaudited production. “Ready to make profit” means the candidate can be tested/measured with controlled risk; it does not mean guaranteed profit.

### Fase 6 — Post-ship / mainnet gate (separate, no execution by default)

- **T6.1 Mainnet go/no-go:** independent audit/review, load/failure, key/HSM/ops, legal/compliance, insurance/limits, on-chain monitoring, incident response, canary/limits, explicit owner approval. NO-GO if any critical item missing.
- **T6.2 Expansion:** additional engine/venue/strategy only after pilot proof and separate review; no cross-engine atomicity/assumptions; separate tests/registry/rollback.
- **T6.3 AI/self-learning:** read-only AI plane, allowlist/HTTPS/SSRF/data classification/secret refs, offline eval/lineage/versioning, no online policy/signing/submit, canary/rollback.

---

## 5. Peta tugas lengkap (parent tasks)

| ID | Fase | Output | File utama | Test/acceptance | Dependensi | Effort |
|---|---|---|---|---|---|---|
| T0.1 | 0 | ADR-013 + change record + scope | `docs/decisions/ADR-013-*`, `docs/evidence/CHANGE-RECORD-*` | Owner approval; coherent; no mainnet/profit claim | none | S |
| T0.2 | 0 | Protocol/economics memo | `flh-research/protocol-economics.md` | 34 sources; G0-G5; 10 questions; no profit claim | T0.1 | M |
| T0.3 | 0 | Security/threat model | `flh-research/security-threat-model.md` | EVM/Solana; adversarial matrix; G0-G8; no secrets | T0.1 | M |
| T0.4 | 0 | Repo/WBS/baseline findings | `flh-research/repo-workbreakdown.md` | 270/22; H-01..H-06/M-01..M-12; WBS; drift | none | M |
| T0.5 | 0 | Synthesis/source register/feasibility | `research-synthesis.md`, `source-register.md`, `feasibility.md` | Labels/sources; pilot boundaries; no profit promise | T0.2-T0.4 | M |
| T0.6 | 0 | Independent critique/revisions | plan/master revisions | Specific findings; fixes or documented residuals | T0.5 | S |
| T0.7 | 0 | Baseline + docs drift | `BASELINE-2026-12-13.md`; README/CHANGELOG/EVIDENCE | 270/22; clippy/fmt; exit 2; bridge 5/5 (M-01 closed); docs consistent | T0.1 | S-M |
| T1.1 | 1 | State schema/persistence | `crates/state/src/lib.rs` or executor state; tests | Crash/restart/duplicate/truncation; pending preserved | T0.1 | M |
| T1.2 | 1 | State-before-send/recovery | state/runner/main; tests | Crash after sign/send/ledger; restart; no blind resend | T1.1 | L |
| T1.3 | 1 | Reactive kill switch | guard/runner; tests | Engage-while-running; missing/unknown → engaged | T0.1/T1.1 | M |
| T1.4 | 1 | Ledger/metrics/exit/shutdown | live/runner/telemetry/.gitignore | fsync/escaping/permission/retention; SIGTERM; exit codes | T1.1 | M |
| T1.5 | 1 | Config strict/preflight/amount types | config/guard/live; tests | Tampered config; decimals/native-asset; no secret echo | T1.1 | M |
| T2.1 | 2 | Intent re-verification | live/guard/config/verifier; tests | Tampered/unknown/stale/slippage/decimals; preflight consistent | T1.5 | L |
| T2.2 | 2 | State-before-send/idempotency | live/runner/broadcaster; tests | Crash-after-send/restart/timeout/hash mismatch; no duplicate | T1.2 | L |
| T2.3 | 2 | Reconciliation/PnL/loss/exit | runner/reconciliation/guard; tests | Success-but-loss/revert/timeout/rollover/overflow; exit/metrics | T1.2/T1.4 | L |
| T2.4 | 2 | Bridge hardening | bridge/test; runner/config; e2e | Allowlist/chain/signer binding/quoting; ≥4/4; mismatch rejects | T1.4 | M |
| T2.5 | 2 | E2E matrix + CI | fake RPC/e2e; CI | Full matrix; clean CI; count increases; no flaky | T1.2-T2.4 | L |
| T3.1 | 3 | Pilot scope/registry verification | protocol-registry/registry/ADR-014 | Satu engine/venue/strategy; dua engine hanya jika bukti terpisah + ADR; provenance/status; no hard-coded fee | T0.1 | M |
| T3.2 | 3 | Receiver contract/program | onchain/contracts; tests/deployment | Callback auth/token/allowance/reentrancy; hash matched | T3.1 | L |
| T3.3 | 3 | Simulator integration/vectors | simulator/adapters/fixtures | Full-tx/fork/local; negative; replayable; no live claim | T3.1/T1.5 | L |
| T3.4 | 3 | Adapter implementation/tests | pilot adapter/simulator/registry | Tests/fuzz/integration; nonstandard unsupported; review | T3.2/T3.3 | L |
| T3.5a | 3a | Paper/fixture pilot (P1) | fixtures/reports/runbooks | Reproducible; P1 exit; no funding/no tx/no claim | T3.1-T3.3 | M |
| T3.5b | 3b | Testnet execution (P2) | runbooks/drill/TESTNET-PILOT | Minimal success + failure drill; ledger/exit; go/no-go | T3.1-T3.4 + P0/e2e/security minimal/owner | L |
| T4.1 | 4 | Security review/adversarial/supply chain | docs/security/tests/CI | Matrix; scans; High/Critical closed/waiver; no secrets | T2.5/T3.5b | L |
| T4.2 | 4 | Documentation/evidence/runbooks/ADRs | README/CHANGELOG/EVIDENCE/runbooks | Docs dry-run; traceable; no stale count; no secrets | T4.1 | M |
| T4.3 | 4 | Re-audit/independent review/go-no-go | re-audit/findings/go-no-go | Re-audit H-01..H-06/M-01/M-12; residuals/approval | T4.1/T4.2 | M |
| T5.1 | 5 | Release candidate/artifacts | dist/ + checksums | Release build; tests; artifacts/reproducible; no secrets | T4.3 | M |
| T5.2 | 5 | Shipping checklist/release manifest | release manifest/checklist | No TBD in shipped fields; evidence/approver/change record | T5.1 | S |
| T5.3 | 5 | Shipping review/rollback/incident | review/runbooks/rollback | Review/rollback/incident drill; owner sign-off | T5.2 | M |
| T5.4 | 5/6 | Mainnet readiness assessment | checklist only | Complete or NO-GO; no execution | T5.3 | S |
| T6.1-T6.3 | 6 | Expansion/mainnet/AI (separate) | respective | Separate proof/review; no cross-engine assumptions | T5.4 | varies |

**Detailed WBS (2-10 minute tasks):** use `repo-workbreakdown.md` §7 for the full 2-10 minute list. WBS integration: adopt WP0-WP-N as the executable baseline; map every T to WP IDs; merge T1.2 (state/recovery) and T2.2 (wire idempotency after T1.2); mark T0.2-T0.5 DONE/integrated (not re-runnable tasks); T0.6 review log complete; T0.7 docs pass complete in working tree (uncommitted); add dependency/critical path/parallel tracks. Summary of work packages:
- WP0 decisions/governance: 10 tasks (freeze scope, fee payer, signer, receiver, limits, exit criteria, ADR/change, simulation method, data source, open decisions).
- WP-D state/crash-safe: 6 tasks.
- WP-E reactive kill: 4.
- WP-F state-before-send/idempotency: 5.
- WP-G reconciliation/PnL/loss/exit: 5.
- WP-C intent re-verification/native-asset/preflight: 6.
- WP-H bridge allowlist/chain/signer/quoting: 5.
- WP-I e2e/CI: 4.
- WP-J test hardening/KAT/tx/JSON/toolchain/count: 5.
- WP-K ledger durability/shutdown/monitoring/secrets: 4.
- WP-L docs/runbook/re-audit: 4.
- WP-M on-chain receiver/protocol: 3.
- WP-N testnet drills/go-no-go: 4.
Sequencing: WP0 before code; WP-A (read-only/fixture) parallel with WP-D.. after WP0; P1 exit requires WP-A; P2/testnet requires P0 + e2e + security minimal + owner, not full security/re-audit; WP-M before testnet deployment if new contract; WP-N after P2 exit; WP-P3 separate. T3.5a (P1 paper/fixture) exits before T3.5b (P2 testnet); H-06/docs full/full security/re-audit are P3/production gates. If paper/replay-only, label explicitly and prohibit live/profit claims.

**Remediation Task 1-12 mapping:** Task 1 → T0.1/T0.7; Task 2 → T1.1/T1.2; Task 3 → T1.3; Task 4 → T1.2/T2.2; Task 5 → T2.3; Task 6 → T2.1; Task 7 → T2.4; Task 8 → T2.5; Task 9 → T1.5/T4.2 (test hardening/docs); Task 10 → T4.2; Task 11 → T1.4/T4.2; Task 12 → T4.3/T3.5b. The remediation plan remains the task-level execution handoff; this master plan is the consolidated map.

---

## 6. Audit findings, risks, dan acceptance

**H-01 (HIGH):** kill switch read once in `main`; `runner` checks in-memory `KillSwitch`; mid-run engage does not stop. **FIXED 2026-12-13** (`CR-FLH-20261213-03`): runtime re-read + fail-closed reload + 2 unit test + dynamic plan→stop. Residual: poll latency and file-based control. Fix WP-E/T1.3; test engage-while-running; missing/unknown → engaged; latency documented; process-kill fallback.
**H-02 (HIGH):** loss/PnL memory-only; only `!success` adds cost; generic error `see-stderr/0`; `DailyLossBudget`/reconciliation unused; successful-but-loss not counted; restart resets; `NoReceipt` hash lost. Static/partial dynamic. Fix WP-D/F/G/T1.1/T1.2/T2.2/T2.3; pending before side effect; remote hash after send; reconcile by hash/nonce; loss includes gas/unknown/successful-but-negative; exit/metrics.
**H-03 (HIGH, partial):** `IdempotencyGuard` wired di runner via `GuardedBridge` (dedup in-proses); restart/replan dicek ledger `resume_action` (two `planned` lines dicek). Fix WP-D/F/T1.2/T2.2; journal pending; key hash+intent; no blind resend; crash matrix.
**H-04 (HIGH):** `decide` numeric-only; no registry/chain/receiver/selector/token/route/decimals/slippage; hardcoded 2-arg ABI; preflight 14/14 `:6` while live rejects; `:18` plans. Fix WP-C/T1.5/T2.1; typed amounts; per-venue encoding; intent-aware preflight; tamper/decimals/slippage tests.
**H-05 (HIGH):** bridge no allowlist/signer binding/chain ID; `SIGNER_ADDRESS` only returned; preflight booleans. Fix WP-H/T2.4; allowlist/ID; `eth_chainId`; signer address binding; quoting; mismatch tests.
**H-06 (HIGH for credibility):** README/CHANGELOG/EVIDENCE/CI drift; missing links; `main.rs` says live outside repo. Fix WP-J/L/T0.7/T4.2; CI manifest; generate docs; remove 207/232/21; links/ADR/re-audit.
**M-01:** `SIGNER_CMD` split whitespace; spaced Node path fails 3/4. **FIXED 2026-12-13** via quoted-arg parser, quoted temp-path test, and malformed-quote fail-closed test (`CR-FLH-20261213-02`); bridge 5/5.
**M-02..M-07:** no e2e Rust↔bridge↔RPC; polling without delay; no chain-ID/replay; JSON/Keccak/EIP-1559 evidence limited. M-05..M-07 coverage, not confirmed exploits. Fix WP-I/J; vectors/limits/fuzz; no fuzzing/pentest/on-chain audit claimed.
**M-08..M-12:** toolchain not pinned; CI stale/no count/e2e; ledger no fsync/escaping/permission; no graceful shutdown; exit 0 on reject. Fix WP-J/K/L/T1.4/T2.3/T4.2.
**P-01..P-07 (positive):** fail-closed default; build/lock zero dep; key/URL separation; strict config; conservative gate cases; bridge whitelist/https/timeout; basic KAT/encode.

**Risk register (ringkas):**
- R-01 zero-capital/strictly-free assumption → fee payer/sponsor/min working balance/testnet faucet/replenishment; stop if no funding/downside budget.
- R-02 MEV/competition/inclusion → conservative net profit, min output, slippage/fee caps, private relay optional, monitoring, no blind retry; pause on expectation/budget.
- R-03 protocol/contract/program risk → registry/verification, receiver auth, invariants/fuzz/adversarial, audit/review, pause adapter.
- R-04 key/signer/RPC/relay compromise → secret manager/KMS/HSM, least privilege, policy-limited signer, allowlist, rotation/revoke, monitoring; pause/rotate/revoke on suspicion.
- R-05 state corruption/reorg/replacement/timeout/duplicate → journal/snapshot atomic, recovery/reconciliation, no blind resend, idempotent key, metrics/alert; halt/reconcile on pending/unknown.
- R-06 testnet success ≠ mainnet → explicit scope, separate mainnet gate, capital/risk/audit/on-call, canary/limit; owner approval required.
- R-07 scope creep → phase gates, one pilot path, registry/status, change control; escalate.
- R-08 dependency/toolchain/CI/supply chain → lock/pin, audit, least privilege, no secrets in CI, provenance/digest; block on unapproved exception.
- R-09 AI/SSRF/prompt injection/excessive agency → read-only AI, allowlist/HTTPS, no shell/signing/submit, data classification, egress; disable on out-of-allowlist.
- R-10 docs/claims/evidence inaccurate → generate from CI, source register, truth labels, re-audit/docs review; downgrade unsupported claims.
- R-11 regulation/tax/operations → professional review, owner/risk approval, no live without consent; escalate uncertainty.
- R-12 delegation/shared state/agent failure → worktree/ownership, max 8, reviews, verify artifacts, no commit/push; re-scope/re-baseline on collision/timeout.
- R-13 shipping candidate mistaken for live/production → explicit labels, release manifest non-goals, no deploy/publish, owner approval; stop if shipped without gates.
- R-14 profit expectation/unrealistic → profit readiness scorecard, no guarantee, stress tests, small funds, stop conditions; pause on negative net/expectation.
- R-15 simulation model/zero-dep mismatch → declare runtime vs paper/accounting; dependency/security ADR if real runtime; no profit claim from fixture; fixture counterexamples replayable.
- R-16 audit availability/cost/scope → early quote/scope, provider/tier, buffer/contingency, fallback; no mainnet if unavailable/under-scoped; document acceptance.
- R-17 flaky e2e/CI → deterministic fake, 3 clean runs/repetition budget, retry policy no masking, flake budget, CI gate on flake/count; re-run/incident.
- R-18 crypto KAT/coverage gaps → KAT/vectors/fuzz/negative for JSON/Keccak/EIP-1559/encoding; state coverage limits; no “bug-free” claim; external review if needed.
- R-19 faucet/provider/state store/kill latency/receiver upgrade/keys → named provider/faucet/funding, state store decision, kill latency target (p95 ≤500 ms/max 1 s), receiver upgrade/keys policy, testnet provider failure; fallback/pause/incident.

**Severity/waiver rule:** Internal/threat-model review is sufficient for fixture/P1; independent review is required for deployed receiver/program, real funds, P2 testnet execution with value, and P3/mainnet. Every High/Critical accepted needs a written waiver: severity, scope/provider, compensating controls, owner/risk owner, expiry, residual risk; otherwise NO-GO. Apply consistently in T3.2/T3.5b/T4.1/DoD. No “sesuai risiko” without matrix/evidence.

**Residual risk:** always exists; document owner/mitigation/expiry; never claim “fully safe”. Mainnet risk is much higher; separate gate.

**Definition of Done (pilot):**
1. P0: H-01..H-06 closed with failing-then-passing tests; M-01 closed; M-12 accepted/pending; M-02..M-04/M-08..M-12 first pass with task/test/evidence; M-05..M-07 tracked unless exploitable; no new warnings; 353 current (270 baseline; H-01 + T1.1 journal) pass.
2. P1: T3.5a paper/fixture reproducible; no funding/no tx/no signing/submit; P1 exit evidence; no live/profit claim.
3. P2: T3.5b testnet execution only with P0 + e2e + security minimal + owner approval; minimal one success + failure drill; state/recovery/idempotency/reconciliation/loss verified; no duplicate/false success; kill fail-closed; exit/metrics correct.
4. P2 go/no-go documented; no live/mainnet. P3 production/mainnet only with full adversarial/independent audit/re-audit/docs/mainnet readiness and owner/risk approval.
5. Security/adversarial/supply-chain review; no Critical/High unresolved without written waiver + compensating controls + owner/risk owner + expiry; secret scan clean.
6. Docs/evidence/runbooks/ADR/change record consistent; no secrets; docs dry-run; no stale counts.
7. Independent re-audit; residual risk/owner/expiry; mainnet readiness separate.
8. No claim of profit/production-ready/audited without evidence; “100%” only against P0-P3 defined scope.

---

## 7. Dokumentasi ulang (what changes and why)

**Source of truth:** blueprint v0.4 for design/policy; this master plan for work/phases/gates; code/tests/CI for facts. Do not let docs compete; each references version/commit. Provenance note: `993903aa…` is the **Git blob sha256 (LF)** for `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md`; the worktree hash is `965276b2…` because CRLF/`core.autocrlf` changes bytes. Use `git show HEAD:<path> | sha256sum` or normalize CRLF; do not compare raw worktree hash to the Git blob without noting EOL.

**Files to update in repo (documentation only; no commit/push):**

**Catatan:** daftar ini mencatat doc pass 2026-12-13; status sekarang 353/22 (live 79) setelah H-04. Angka 311/61 pada daftar doc pass itu adalah kondisi saat itu.
1. `README.md`: status → gated prototype, not live/production; 311/22; add `crates/live`; update package table (executor 40, broadcaster 8, live 61, adapter-aave 10); structure tree 20 crate + 2 apps; replace missing `WORK-PLAN.md`/`RELEASE-TEMPLATE.md`/`RELEASE-0.1.0.md` links with actual docs or pointers; add links to audit report and master plan; keep remediation/research internal note; remove “skeleton/not live” overclaim where a gated path exists, but keep “not production/live/no audit”.
2. `CHANGELOG.md`: add `Unreleased — 2026-12-13` documentation reconciliation (311/22; baseline 270/22; H-01 closed; master plan; code changes T1.2 ledger/reconcile/idempotency/recovery decision/duplicate-reorg/resume action). Keep historical 0.1.0/0.2.0 entries; do not rewrite history.
3. `docs/EVIDENCE.md`: update §1 table: kill switch “runtime re-read (H-01 fixed)”, DailyLossBudget “defined/unwired”, slippage “defined/not called in decide”, IdempotencyGuard “wired in runner via GuardedBridge (in-proses); restart ledger”; update §5 evidence to 311/22 and add 2026-12-13 baseline/bridge/H findings; append §12 “Master plan / shipping readiness / profit readiness” linking this document. Keep historical release 0.1.0/Work Plan verbatim sections but label them historical.
4. `docs/plans/FLH-100-MASTER-PLAN.md`: copy of this master plan (single source for the working copy).
5. `docs/evidence/WORK-PLAN.md`: index/consolidated work plan; link master plan §5 and EVIDENCE §2 for legacy 21-task history; include current T0-T6 map and WP summary.
6. `docs/evidence/RELEASE-TEMPLATE.md`: standalone release manifest template (same fields as EVIDENCE §4; all TBD; no secrets; incomplete = not a release).
7. `docs/evidence/RELEASE-0.1.0.md`: historical v0.1.0 manifest (207/21, skeleton, no live) plus a “post-tag documentation reconciliation 2026-12-13” note (311/22 current; 270/22 baseline; no code changes).
8. `docs/evidence/BASELINE-2026-12-13.md`: baseline report (commands/exit/counts/toolchain/bridge 5/5 current / 3/4 pre-fix, H findings/limitations; M-01 fix in change record).
9. `docs/runbooks/`: pause/kill, restart/recovery, duplicate/timeout/NoReceipt, rollback, incident, secret rotation, monitoring; operator dry run.
10. `docs/decisions/ADR-013-live-execution.md` and `ADR-014-pilot-scope.md` (after owner approval): scope, signer, fee payer, receiver, limits, exit criteria, mainnet exclusion.
11. `docs/evidence/CHANGE-RECORD-live-pilot.md`: purpose, files, risks, tests, approval, rollback.
12. `docs/evidence/GO-NO-GO-*`, `RE-AUDIT-*`, `TESTNET-PILOT-*`, `FINDINGS-*`: created as evidence is produced; not placeholders for claims.

**Rules:** no secrets/private keys/API keys/seed/personal data; placeholders only; `.gitignore` operator files; secret scan; docs dry-run; link checker; no stale counts; no “audited/production/live” claim without evidence; no commit/push without authorization. Re-audit docs vs code/CI; record version/date/commit.

**Immediate doc pass (this turn):** update README/CHANGELOG/EVIDENCE in Desktop clone, copy master plan into `docs/plans/`, create index/pointer docs and baseline, run link/count checks. This is documentation only; repo remains uncommitted and unpushed.

---

## 8. Shipping candidate (local; no publish/deploy/mainnet)

**Definition:** a local release candidate for the scoped pilot with clean build/tests/CI, documentation, rollback, and a filled release manifest. It is not publication, deployment, mainnet, or unaudited production.

**Shipping checklist:**
- [ ] `cargo build --release --offline --locked` passes; clean checkout build/test/clippy/fmt pass.
- [ ] Full unit/integration/e2e matrix passes; 353/22 current (270/22 baseline) plus new tests; no warnings/failures/flaky.
- [ ] H-01..H-06 retested green (or accepted waiver with owner/compensating controls); M-01 closed; M-12 accepted/pending.
- [ ] State/recovery/idempotency/reconciliation/loss verified; no unexplained duplicate/loss; kill fail-closed; exit/metrics correct.
- [ ] Intent re-verification/bridge allowlist/chain/signer binding/quoting verified; e2e negative tests pass.
- [ ] Security review/adversarial/supply chain; no Critical/High unresolved without written waiver; secret scan clean.
- [ ] Docs/evidence/runbooks/ADRs/change record consistent with CI/commit; no stale active 207/232/21 (historical release may retain them with reconciliation note); links resolve; docs dry-run.
- [ ] Release manifest fields complete (no TBD in shipped fields); artifact digests/checksums; provenance if available; rollback/incident ready.
- [ ] Owner/risk approval recorded; scope/non-goals/mainnet exclusion explicit.
- [ ] No publish/deploy/mainnet/live action in this phase.

**Release manifest fields:** tag/commit; dependency lock digest; toolchain/build env; non-secret config; chain/protocol target; test evidence; security findings/waivers; artifact digest; provenance/attestation; rollback; approver; effective time; change record. If any shipped field is TBD, it is not a release.

**Rollback:** stop creation/signing/submission; preserve pending/ledger; reconcile; verify balances/positions; revoke unnecessary approvals; rotate keys if compromise; post-incident review. Test rollback/disable before shipping candidate; no live traffic.

**Current status:** NO-GO for shipping. Build/tests pass, but H-02..H-06/M-02..M-12, e2e, security review, docs consistency, release manifest, and owner approval are not complete; H-01 closed; M-01 closed. The repository is a gated prototype, not a shipping product.

---

## 9. Profit-readiness scorecard (“ready to make profit” — not a guarantee)

**Definition:** “ready to make profit” means the system can measure a positive net edge after all costs under stated stress, with controlled failure/loss and operational readiness. It does **not** mean guaranteed profit, positive ROI, or mainnet readiness.

| Dimension | What must be true | Current status | How to measure/next |
|---|---|---|---|
| Gross edge | Positive expected edge per route/size after best-case fees/price impact | Unknown/not proven | Simulator/fork/model; multiple sizes/routes; stress |
| Net after costs | Gas/tip/protocol/swap/LP/price impact/failed-tx/infra/competition all subtracted; net > 0 in stress | NO-GO (not measured) | Economic model + actual testnet/fork costs; break-even |
| Failure rate/cost | Failure rate and failed-tx cost within budget; retries not amplify loss | NO-GO (not measured) | Testnet/fork failure injection; cost per failed tx |
| Liquidity/impact | Size fits liquidity/price impact; no stale/partial assumptions | NO-GO (not proven) | Fork/testnet depth/route checks; size limits |
| State/reconciliation | Pending before side effect; no duplicate/loss; unknown reconciled; restart safe | NO-GO (H-02/H-03) | Crash/restart/timeout/NoReceipt tests; ledger audit |
| Kill/risk | Reactive kill; loss budget including gas/unknown; limits/slippage/gas; no bypass | NO-GO (H-01/H-04) | Engage-while-running; loss tests; negative tests |
| Policy/intent/bridge | Registry/chain/token/decimals/slippage/recipient/selector; allowlist/chain/signer binding; quoting | NO-GO (H-04/H-05) | Tamper/negative tests; e2e; bridge 5/5 |
| Security/audit | Adversarial/invariant/fuzz; independent review; no Critical/High unresolved; secrets clean | NO-GO (not done) | Security review; supply-chain/secret scan; re-audit |
| Ops/runbooks | Monitoring/alert/exit codes/runbooks/rollback/incident/on-call | NO-GO (not done) | Drills; operator dry run; incident test |
| Testnet actuals | Small-fund run with actual costs/results; drills; residual risk accepted | NO-GO (not done) | Testnet pilot; reconcile actuals; go/no-go |
| Legal/capital/insurance | Permitted jurisdiction/accounting/terms; risk owner/approval; limits/insurance if applicable | NO-GO (not done) | Owner/legal/risk review; explicit approval |
| Mainnet | Independent audit/KMS/HSM/canary/limits/approval | NO-GO (separate) | Mainnet readiness checklist; explicit approval |

**Current verdict:** NOT profit-ready. Build/test green is necessary but not sufficient. The next measurable step is P1 read-only/fixture + T1/T2 safety, then a scoped testnet small-fund run with actual economics; only then can “profit-seeking readiness” be assessed. Profit remains uncertain and market-dependent; no guarantee.

---

## 10. Testnet/mainnet gates and pilot default

**Gates:** G0 scope/ADR/change record; G1 core safety; G2 state/idempotency/reconciliation; G3 policy/bridge/signer/e2e; G4 hardening/docs; G5 adversarial; G6 testnet drills; G7 scoped pilot go/no-go; G8 mainnet/production separate. “100%” = delivery of G0-G7 scoped pilot, not G8/mainnet/profit guarantee.

**Default pilot:** one engine/venue/strategy (e.g., EVM Aave V3 `flashLoanSimple` on Base Sepolia/Sepolia with a minimal receiver) or one Solana Kamino/localnet path, read-only first, then testnet. Two-engine pilot only with per-engine evidence and ADR-014; otherwise a one-chain override must be documented and approved. One strategy (simple arbitrage/liquidation), not memecoin/fee-on-transfer/rebasing. Fee payer/sponsor/funding/downside budget/signer/receiver/limits/success metric/risk owner/legal/rollback explicit; faucet-only vs real funds must be decided (real funds require ADR-014 + owner/risk approval). Simulation method/runtime vs paper/accounting and data source/allowlisted RPC vs fixture/replay are owner decisions; paper mode is P1, not P2.

**Testnet drills:** pause/kill, restart mid-submit, duplicate/reconcile, timeout/NoReceipt, hash mismatch, rollback, fee/loss accounting, monitoring/alert, incident. All pass; observations/residual risk documented; no unexplained duplicate/loss.

**Mainnet:** separate G8; independent audit/review, KMS/HSM, capital/risk/insurance/legal, monitoring/on-call, canary/limits, explicit approval. Not in this plan; no action.

**Stop conditions:** unexplained duplicate/loss; signer/RPC/chain/signer mismatch; kill-switch failure; state corruption/unknown; parameter/upgrade change; oracle anomaly; loss threshold; scope creep; claim without evidence; owner/risk approval absent. Pause/reconcile/investigate; do not increase autonomy/funds.

---

## 11. Execution sequence, orchestration, and handoff

1. Owner approves this master plan/scope (or changes it). No code/live/funding before.
2. T0.1-T0.7: governance/research/baseline/docs re-document. T0.2-T0.5 complete/integrated; T0.6 critique/revisions; T0.7 baseline/docs pass in this turn (uncommitted).
3. T1.1-T1.5: state/persistence/kill/ledger/config/types; tests; security review.
4. T2.1-T2.5: intent verification/state-before-send/idempotency/reconciliation/bridge/e2e/CI; H-01..H-05 retest.
5. T3.1-T3.5: pilot scope/receiver/simulator/adapter/testnet/drills/go-no-go.
6. T4.1-T4.3: security/docs/re-audit/go-no-go.
7. T5.1-T5.4: release candidate/artifacts/manifest/review/rollback/mainnet readiness assessment (no execution).
8. T6: expansion/mainnet/AI only with separate approval/gates.

**Orchestration:** Hermes orchestrator; owner holds final decisions. Max 8 concurrent children, depth 1, child timeout 600 s; fresh subagent per task, spec-compliance then code-quality review; no self-approval; no commit/push/deploy/publish/external message without explicit authorization; background/hidden for long-running/ bots; logs/process evidence; no foreground windows. File ownership one writer per file; worktrees/order; snapshot git status/mtime; if collision, re-baseline and stop. Agents inherit same safety boundaries.

**Agent contract per task:** role/reason; objective/scope; context/facts/constraints; file ownership; method (inspect first, evidence, scoped changes, TDD for behavior); tests/acceptance; review; residual risk; no secrets; report with evidence.

**Stop/re-baseline:** unexplained duplicate/loss; signer/RPC/chain mismatch; kill failure; state corruption/unknown; CI red; docs/claim mismatch; collision/timeout; scope creep; missing approval. Pause, investigate, do not increase autonomy/funds.

---

## 12. Open decisions and immediate next actions

### 12.1 T0.6 review log (`deleg_fe803743`, 2026-12-13)

Review target: parent plan `2026-12-13_035300-flh-100-percent-realization-plan.md` v1.1 (556 lines), plus research reports and repo baseline. No code edits/execution by critic. This master plan v1.2 consolidates/fixes the findings. Severity: Critical/High/Medium/Low.

| # | Severity | Finding / evidence | Impact | Fix / status |
|---|---|---|---|---|
| 1 | Critical | Gate testnet vs H-06/security/docs: plan:495 says H-01..H-06/e2e/security/docs before `FLH_DRY_RUN=0`; T3.5/T4/T0.7 have H-06/docs/security later (plan:264-270, 274-288, 447). T0.7 docs fix "NOT YET APPLIED" (plan:140); DoD 1 only H-01..H-06 (plan:410). | Either testnet blocked or live allowed before full docs/security; H-06 is docs drift, not testnet safety. | P2/P3 gate split; H-06 closed/updated at T0.7/T2.5; full security/re-audit only P3. **Fixed in v1.2.** |
| 2 | High | T3.5 "paper mode" can satisfy "testnet pilot"; acceptance only drills (plan:266-268); DoD 4 "one testnet pilot" (plan:413). | Paper/fixture could be reported as testnet; P2 (fee/funding/limits/latency/reorg) untested. | Split T3.5a paper/fixture (P1) vs T3.5b testnet execution (P2); DoD only T3.5b. **Fixed.** |
| 3 | High | One-chain pilot (plan:13/20/77/300) vs blueprint:845 and security:928 (EVM + Solana) / repo report P0-P3 and 655-670. | Narrows source of truth without ADR/change record; Solana expansion reopens gates. | ADR-014 explicit two-engine with per-engine evidence OR one-chain override + approver; R-07/T5.1. **Partial/owner decision.** |
| 4 | High/Medium | 100% only H-01..H-06; DoD only H; §8.1 omits M-05..M-11 (plan:9-15, 409-417, 438-450). Audit M-01..M-12; repo report:313-328/611. | M items (toolchain/CI/ledger/shutdown/exit) may be ungoverned; owner doesn't see full scope. | P0/P1/P2/P3 table + M disposition (M-01..M-04/M-08..M-12 first pass; M-05..M-07 tracked unless exploitable). **Fixed.** |
| 5 | Medium | Missing owner decisions: simulation runtime vs paper, data source RPC vs paper, state store, kill latency, M-scope, audit scope/budget/availability, timeline/team/effort, faucet/provider (plan:456-482; repo:498-670/592-611; security:427-438/928). | Implementation may assume full runtime (zero-dep violation) or paper-only; kill latency/audit budget undefined; owner can't approve. | Add to §12.2: simulation/data/state/kill latency/M-scope/audit scope+budget/timeline-team-effort/faucet-provider; defaults/UNKNOWN; blocking-before-code subset. **Partial.** |
| 6 | Medium | "Rust pinned" (plan:28) but `rust-toolchain.toml` uses `channel="stable"`; rustc 1.100.1 (repo report:324/M-08); CI `rust:1-slim` unpinned. | Claim false; reproducibility/CI gate weak. | Tech stack now "stable/current; exact pin PROPOSED/M-08"; add pin + CI assertion T4.1. **Fixed in v1.2.** |
| 7 | Medium | Blueprint sha256 `993903aa…` is Git blob (LF); worktree `965276b2…` (CRLF, autocrlf). `git show HEAD:<path> \| sha256sum` = 993903aa; worktree hash differs. | On-disk verification fails; provenance ambiguous; "verified identical" misleading. | Label "Git blob sha256 (LF)"; use `git show HEAD:<path> \| sha256sum` or normalize CRLF; record worktree hash if needed. **Partial — provenance note added; standardize in docs/CI.** |
| 8 | Medium | Acceptance audit/review/waiver inconsistent: "sesuai risiko" (plan:243), owner-accepted High/Critical (plan:268), no unresolved without waiver (plan:278), DoD 5/7 (plan:414/416); security:944 G7. | High/Critical acceptance without compensating controls; audit scope/provider undefined; waiver rules inconsistent. | Severity matrix + tier: internal/threat-model for fixture; independent for deployed/real value/mainnet. Every High/Critical accepted needs written waiver + compensating controls + owner/risk owner + expiry, else NO-GO; consistent T3.2/T3.5b/T4.1/DoD. **Partial — severity/waiver rule added; scope/tier per case remains.** |
| 9 | High/Medium | WBS not integrated/duplicated; T0.2-T0.5 "COMPLETE" but still tasks; T1.2/T2.2 duplicate state-before-send/idempotency; repo report:496-630 has ~56 WP tasks/dependency/critical path; plan:87/114-142/155-162/198-204. | Execution may start without validated task graph; duplicate work; T0s re-run. | Adopt WP0-WP-N baseline; map T→WP; merge T1.2/T2.2; T0.2-T0.5 DONE/integrated; add dependency/critical path/parallel tracks. **Partial — integration note added; validate T→WP/effort in T4.2.** |
| 10 | High/Medium | Phase order too rigid: plan:81 sequential 0-4; plan:230-270 Fase 3 mixes P1/P2; plan:397-403 gate one testnet; plan:486-496 sequence. Blueprint:853-869 P1 read-only first; repo report:363-423/630/713-723. | P1 delayed; safety built before pilot proof; P1/P2 gate unclear; testnet before P1 exit; no parallel track. | Split Fase 3 into 3A P1 (T3.1-T3.4+T3.5a) and 3B P2 (T3.5b+drills+go/no-go); P1 exit before 3B; P1/safety parallel after WP0; full security after 3B, minimal before 3B. **Fixed.** |
| 11 | Medium-High | "Dana kecil" testnet vs non-goal "dana nyata" (plan:7/13/18/266/268/460); security:1021 UNKNOWN whether pilot includes mainnet small funds. | Real funds at testnet could be allowed without ADR/approval; faucet-only may not satisfy "small funds"; fee payer/downside unclear. | Define "dana kecil" = faucet/testnet tokens; real funds (incl. testnet) need ADR-014 + owner/risk approval + fee payer/downside; else faucet-only/paper is P1. **Fixed in scope note; T3.5b/T0.1 add.** |
| 12 | Medium | Undefined/unevaluable acceptance: "latency documented" (plan:167-168), "live6 REJECT" undefined (plan:194), "≥4/4 or more" (plan:218), "no flaky" without repetition budget (plan:226), audit "sesuai risiko" (plan:244), owner-accepted High/Critical (plan:268), docs "updated or aged" (plan:139-140). | Agent can mark done with vague criteria; "aged" conflicts with no stale count. | Measured AC: `:6` vs `:18`; 4/4 including spaced path in CI; kill p95 ≤500 ms/max 1 s; e2e 3 clean runs, no misleading retries; audit tier/scope/provider; severity/waiver; docs CI manifest fails on stale count. **Partial — measurable AC added for T1.3/T2.4/T2.5/T4.1; T4.2 CI manifest still pending.** |
| 13 | Medium/Low | Risk register/timeline/effort/T0.6 gaps: plan:421-452/466 (R-01..R-12, 4-8 weeks, M/L undefined, 28 T vs ~56 WP), repo:634-653/611/592-611/498-630/667-670; T0.6 "DISPATCHED" (plan:128-133/489/556). | Blocking/derail risks unowned; schedule/effort not checkable; duplicate critic. | Add R-13..R-17 (simulation/zero-dep, audit availability/cost, flaky e2e/CI, crypto KAT/coverage, faucet/provider/state store, kill latency, receiver upgrade/keys); define S/M/L in person-days or "not estimated"; critical path/parallelism/buffer; log this review as T0.6; don't re-dispatch same critic. **Partial — R-15..R-19/severity rule added; effort/timeline still owner/decision.** |

**Must-fix before v1.2 (10):** 1 P2/P3 gate split; 2 T3.5a/b split; 3 scope override/two-engine ADR-014; 4 P0/P1/P2/P3 + M disposition; 5 missing owner decisions; 6 toolchain pin wording; 7 blueprint hash label; 8 severity/waiver matrix; 9 WBS integration/T→WP; 10 risk acceptance consistency.

**Claims to label UNKNOWN/INFERENCE, not fact:** toolchain pinned (false; PROPOSED/M-08); blueprint hash as generic worktree (Git blob LF only); baseline 270/22/3-4/14-14 is report-verified, not re-executed by critic; H-02 post-send/NoReceipt/success-but-loss static/partial; M-05..M-07 coverage/statis, no fuzzing; 4-8 weeks/M-L is estimate/inference; "one-chain pilot" is PROPOSED/owner decision; "dana kecil" faucet vs real funds is UNKNOWN; zero-dep is build-verified, not supply-chain/audit; "no secrets" inspection-only, not exhaustive scan; mainnet checklist PROPOSED, not executed/approved; shipping/profit readiness NO-GO.

### 12.2 Owner decisions (blocking)

1. Chain/venue/strategy first: Ethereum L1/Base/Solana; Aave/Morpho/Balancer/Sky/Uniswap/Kamino; two-pool/long-tail/liquidation; and whether pilot is two-engine or one-chain override (ADR-014).
2. Fee payer/sponsor/dana kecil + downside/failed-tx budget; faucet-only vs real funds; provider/testnet faucet availability.
3. Signer/key management (local/KMS/HSM/remote) and separation of duties.
4. Receiver: existing router/pool vs deploy minimal; language/runtime; audit/testnet plan.
5. Parameters: limit tx/harian, loss/slippage/gas/compute, min net profit, frequency/expiry, success metric.
6. Simulation method (runtime EVM/Solana vs paper/accounting model), data source (allowlisted RPC vs fixture/replay), state store (JSONL+snapshot vs DB), kill latency target (suggested p95 ≤500 ms/max 1 s), and M-scope disposition.
7. Audit scope/budget/availability, independent review tier, legal/tax/accounting/platform terms; timeline/team/effort/buffer.
8. Confirm “shipping” = local release candidate for scoped pilot (not publish/deploy/mainnet).

### 12.3 Immediate next actions

1. This turn: update Desktop clone docs (README/CHANGELOG/EVIDENCE), copy master plan to `docs/plans/`, create index/baseline/pointer docs, run link/count checks; no commit/push.
2. Owner approves scope/ADR-013/ADR-014/change record and answers open decisions.
3. T0.6 review log integrated; independent review gate T4.3.
4. T1.1-T1.5; then T2.1-T2.5; retest H-01..H-06; e2e/CI.
5. T3.1-T3.4 + T3.5a P1; P1 exit; T3.5b P2 only after P0/e2e/security minimal/owner.
6. T4.1-T4.3 security/docs/re-audit; T5 shipping candidate; T6 mainnet separate.
7. If the owner wants code changes, approve the specific task/file scope; I will not set `FLH_DRY_RUN=0`, use keys, sign/send, deploy/publish, or touch mainnet without explicit authorization.

**Current status:** master plan v1.2 core + v1.3 delta (2026-12-13) with T0.6 review log; Desktop clone created; baseline verified; documentation re-documentation pass prepared/being applied; shipping candidate NO-GO; profit-ready NO-GO. Replan v1.3 remains planning/owner approval pending; no code/live/commit/push.

---

## Appendix A — Commands/baseline

```
cd <path-to-flash-loan-hunter>
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --offline --locked
cargo test --offline --locked --quiet
cargo test --release --offline --locked --quiet
cargo clippy --offline --locked --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run --offline --locked -q -p flh-executor   # exit 2 disabled-by-default
node --test tools/flh-bridge/test/bridge.test.mjs  # 5 pass / 0 fail (M-01 closed)
```

Baseline 2026-12-13: build OK; 270/270 dev+release; clippy/fmt clean; executor exit 2; 22 packages; bridge 5/5 (M-01 closed; pre-fix baseline 3/4). Preflight 14/14 PASS with `:6`; live `:6` rejects `native_decimals,daily_loss_limit`; `:18` plans. H-01 dynamic 5 plans then max-cycle stop (pre-fix); H-02 pre-send error `see-stderr/0`; H-03 restart replans; H-04/H-05/H-06 as above. No signing/sending/real key/funds/testnet RPC.

## Appendix B — Key files/paths

- Repo: `flash-loan-hunter` (repo root)
- Audit: `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md`
- Remediation: task-level T1-T4 in this master plan; separate internal execution plan not published.
- Master plan: this file; copy `docs/plans/FLH-100-MASTER-PLAN.md`
- Research: internal research reports (not published); summary in audit/master plan.
- Key repo: `Cargo.toml`, `.gitlab-ci.yml`, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `docs/EVIDENCE.md`, `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md`, `apps/executor/src/{main,runner,guard,config}.rs`, `crates/live/src/{live,bridge,intent,json,tx,keccak}.rs`, `crates/broadcaster/src/lib.rs`, `crates/reconciliation/src/lib.rs`, `tools/flh-bridge/bridge.mjs`, `tools/flh-bridge/test/*`.

## Appendix C — Source register and labels

- Full register: internal source register (R01-R65 external + I01-I06 internal, accessed 2026-12-13); not published.
- Research: internal research reports (not published); summary in audit/master plan.
- Labels: [PRIMARY] official/standard; [SECONDARY] analysis/vendor/internal; [INFERENCE] reasoning/planning; [UNKNOWN] not verified. Documentation ≠ on-chain/audit/profit.

## Appendix D — E2E/test matrix (summary)

Success; revert; timeout; hash mismatch; NoReceipt; restart pending; duplicate; kill while running; signer/chain mismatch; malformed intent; RPC outage; reorg/replacement; fee payer insufficient; token nonstandard; stale/divergent data; unknown schema; shutdown mid-submit; rollback. Assert state/ledger/exit/metrics/alert; deterministic fake; no real network for CI. Add: spacing path, disallowed endpoint, chain mismatch, signer mismatch, method whitelist/non-https, crash after sign/after send/after ledger, daily rollover/overflow/decimals, exit codes for reject/error/NoReceipt/pending.

## Appendix E — Shipping checklist/release manifest fields

Commit/tag; dependency lock digest; toolchain/build env; non-secret config; chain/protocol target; test evidence; security findings/waivers; artifact digest; provenance/attestation; rollback; approver; effective time; change record; non-goals/mainnet exclusion. No TBD in shipped fields; no secrets; incomplete = not a release.

## Appendix F — Glossary

Flash loan: atomic borrow→operate→repay/revert. Principal: borrowed amount; gas/fee: separate cost. EOA: externally owned account/wallet; receiver contract/program: callback/logika. Fee payer: account/relayer/sponsor paying gas/fee. Profit-funded: replenishment after realized results, not free. Shipping candidate: local release candidate, not live/production. Profit-ready: can measure/validate positive net edge under controlled risk, not guaranteed.
