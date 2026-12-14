# FLH Work Plan Index / Consolidated Work Breakdown (2026-12-13)

**Status:** index + consolidated map. **BUKAN** source of truth aturan/blueprint dan **bukan** evidence shipping/profit. Blueprint v0.4 tetap source of truth desain/kebijakan; `docs/plans/FLH-100-MASTER-PLAN.md` adalah peta tahap/tugas/ship/profit readiness.

**Owner/track:** Mulky (owner) + Hermes (orchestrator/implementer). Repo: `flash-loan-hunter`.
**HEAD:** `1cf825a4b5193842a2e2d48768a07331e42ee750`, branch `main`; working tree berisi perubahan dokumentasi 2026-12-13 (belum commit/push).
**Baseline:** 270 passed / 0 failed (22 package); build/clippy/fmt clean; executor default exit 2; bridge 3/4 (M-01) pre-fix, current 5/5 after 2026-12-13 quoted-arg fix. Current: 319/22 (baseline 270/22 sebelum penambahan H-01/T1.1). Detail `BASELINE-2026-12-13.md`.
**Audit:** H-01..H-06, M-01..M-12; H-01 closed (runtime re-read); H-02..H-06 open/partial; M-01 closed; M-02..M-12 open/partial; `FLH-AUDIT-REPORT-2026-12-13.md`.
**Rule:** satu sumber kebijakan = blueprint v0.4 (`sha256 993903aa…`); file ini hanya perencanaan/trace dan tidak membuat aturan baru (R8).

---

## 1. Peta urutan

```
T0.1 freeze scope/ADR/change
  └─ T0.2-T0.5 riset (complete)
       ├─ T0.6 kritik plan → revisi
       ├─ T0.7 baseline + docs drift fix
       ├─ T1.1-T1.5 fondasi (state/persistence, kill, ledger/config/types)
       │    ├─ T2.1-T2.5 intent/state-before-send/idempotency/reconciliation/bridge/e2e
       │    └─ T4.1-T4.3 security/docs/re-audit
       ├─ T3.1-T3.5 pilot scope/receiver/simulator/adapter/testnet/drills (setelah dasar)
       └─ T5.1-T5.4 release candidate/manifest/review (NO-GO sekarang)
T6.1-T6.3 mainnet/expansion/AI (terpisah; tanpa eksesi)
```

**Urutan wajib:** T0 → T1 → T2 → T3 (pilot) → T4 → T5. Mainnet/G8 terpisah. Jangan set `FLH_DRY_RUN=0` sebelum H-01..H-06/e2e/security/docs pass dan owner approve.

---

## 2. Task induk dan work packages

| WP | Fokus | Task | Exit minimal |
|---|---|---|---|
| WP0 | Governance/scope/ADR/change | T0.1 | Owner approval + ADR/change |
| T0.2-T0.5 | Riset/evidence/synthesis | T0.2-T0.5 | Complete/integrated |
| T0.6-T0.7 | Kritik/baseline/docs drift | T0.6-T0.7 | Findings fixed/accepted; 270/22/docs consistent |
| T1.1-T1.5 | Fondasi state/kill/ledger/config | T1.1-T1.5 | Crash/restart/duplicate/kill/preflight green |
| T2.1-T2.5 | Intent/state-before-send/idempotency/reconciliation/bridge/e2e | T2.1-T2.5 | H-01..H-05 retest, e2e matrix, CI clean |
| T3.1-T3.5 | Pilot scope/receiver/simulator/adapter/testnet | T3.1-T3.5 | One adapter/strategy/testnet pass; drills; go/no-go |
| T4.1-T4.3 | Security/docs/re-audit | T4.1-T4.3 | No Critical/High unresolved (or waiver); docs consistent |
| T5.1-T5.4 | Shipping candidate/manifest/review | T5.1-T5.4 | NO-GO sekarang; checklist complete setelah gates |
| T6.1-T6.3 | Mainnet/expansion/AI (separate) | T6.1-T6.3 | Separate approval/gate; no execution |

**Detailed 2-10 minute WBS:** `repo-workbreakdown.md` §7 (research memo). Ringkasan:
- WP0 10; D state/crash-safe 6; E kill 4; F state-before-send/idempotency 5; G reconciliation/PnL/loss/exit 5; C intent/native-asset/preflight 6; H bridge/quoting 5; I e2e/CI 4; J toolchain/tooling/count 5; K ledger/shutdown/monitoring/secrets 4; L docs/re-audit 4; M on-chain receiver/protocol 3; N testnet drills 4.

**Remediation Task 1-12 mapping:** T0.1/T0.7; T1.1/T1.2; T1.3; T1.2/T2.2; T2.3; T1.5/T2.1; T2.4; T2.5; T1.5/T4.2; T4.2; T1.4/T4.2; T4.3/T3.5. Remediation plan adalah handoff task-level; ini induk.

---

## 3. Task-by-task (ringkas, detail di master plan §5)

| ID | Output | Kunci | Gate |
|---|---|---|---|
| T0.1 | ADR-013 + change record | `docs/decisions/ADR-013-*`, `docs/evidence/CHANGE-RECORD-*` | Owner approval; coherent; no mainnet/profit claim |
| T0.2 | Protocol/economics memo | `protocol-economics.md` | 34 sources; G0-G5; 10 questions |
| T0.3 | Security/threat model | `security-threat-model.md` | EVM/Solana; adversarial; G0-G8 |
| T0.4 | Repo/WBS/baseline findings | `repo-workbreakdown.md` | 270/22; H/M; WBS; drift |
| T0.5 | Synthesis/register/feasibility | `research-synthesis.md`, `source-register.md`, `feasibility.md` | Labels/sources; pilot boundaries |
| T0.6 | Kritik plan/revisi | revisi master | Findings; fixes/residuals |
| T0.7 | Baseline + docs drift | `BASELINE-2026-12-13.md`; README/CHANGELOG/EVIDENCE | 270/22; consistent; no secrets |
| T1.1 | State schema/persistence | `crates/state/...` or executor state; tests | Crash/restart/duplicate/truncation |
| T1.2 | State-before-send/recovery | runner/main/state; tests | Crash after sign/send/ledger; no blind resend |
| T1.3 | Reactive kill | guard/runner; tests | Engage-while-running; missing→engaged |
| T1.4 | Ledger/metrics/exit/shutdown | live/runner/telemetry/.gitignore | fsync/escaping/permission/retention; SIGTERM; exit |
| T1.5 | Config/preflight/amount types | config/guard/live; tests | Tampered/decimals/native-asset; no secret echo |
| T2.1 | Intent re-verification | live/guard/verifier; tests | Tamper/unknown/stale/slippage; preflight consistent |
| T2.2 | State-before-send/idempotency | live/runner/broadcaster; tests | Crash after send/restart/timeout/hash mismatch |
| T2.3 | Reconciliation/PnL/loss/exit | runner/reconciliation/guard; tests | Success-but-loss/revert/timeout/rollover/overflow |
| T2.4 | Bridge hardening | bridge/test/runner/config; e2e | Allowlist/chain/signer/quoting; 4/4 |
| T2.5 | E2E matrix + CI | fake RPC/e2e/CI | Full matrix; clean CI; count increases |
| T3.1 | Pilot scope/registry | protocol-registry/registry/ADR-014 | One chain/venue/strategy; provenance/status |
| T3.2 | Receiver contract/program | onchain/contracts; tests | Callback auth/token/allowance/reentrancy; hash matched |
| T3.3 | Simulator/vectors | simulator/adapters/fixtures | Full-tx/fork/local; negative; replayable |
| T3.4 | Adapter implementation/tests | pilot adapter/simulator/registry | Tests/fuzz/integration; review; no live |
| T3.5 | Testnet drills/go-no-go | runbooks/drill/TESTNET-PILOT | Drills pass; no live/mainnet |
| T4.1 | Security/adversarial/supply chain | docs/security/tests/CI | Matrix/scans; High/Critical closed/waiver |
| T4.2 | Docs/evidence/runbooks/ADRs | README/CHANGELOG/EVIDENCE/runbooks | Docs dry-run; traceable; no stale count |
| T4.3 | Re-audit/go-no-go | re-audit/findings/go-no-go | H-01..H-06/M-01/M-12; residuals/approval |
| T5.1 | Release candidate/artifacts | dist/checksums | Build/tests; artifacts; no secrets |
| T5.2 | Shipping checklist/manifest | manifest/checklist | No TBD; evidence/approver/CR |
| T5.3 | Shipping review/rollback/incident | review/runbooks/rollback | Review/rollback drill; owner sign-off |
| T5.4 | Mainnet readiness assessment | checklist only | Complete or NO-GO; no execution |
| T6.1-T6.3 | Mainnet/expansion/AI | respective | Separate proof/approval |

---

## 4. Dokumentasi yang perlu ada/diperbarui

| File | Fungsi |
|---|---|
| `docs/plans/FLH-100-MASTER-PLAN.md` | Induk terpadu: tahap, komponen, task, ship, profit readiness |
| `docs/evidence/WORK-PLAN.md` | Index ini + work breakdown/WP + task ringkas |
| `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md` | Audit H/M dan baseline |
| `docs/evidence/BASELINE-2026-12-13.md` | Perintah/hasil reproducible |
| `docs/evidence/CHANGE-RECORD-live-pilot.md` | Purpose/risk/tests/approval/rollback |
| `docs/decisions/ADR-013-live-execution.md` | Scope/signer/fee payer/limits/exit (proposed) |
| `docs/decisions/ADR-014-pilot-scope.md` | Chain/venue/strategy/pilot (proposed) |
| `docs/runbooks/` | Pause/kill, restart/recovery, duplicate/timeout, rollback, incident, secret rotation |
| `docs/evidence/GO-NO-GO-*`, `RE-AUDIT-*`, `TESTNET-PILOT-*`, `FINDINGS-*` | Evidence ketika dibuat |
| `README.md`, `CHANGELOG.md`, `docs/EVIDENCE.md` | Status 319/22 (baseline 270/22), H-01 closed, H-02..H-06 open, master plan links; no stale 207/232/21 |

**Rules:** no secrets/private keys/API keys/seed/personal data; placeholders only; `.gitignore` operator; secret scan; docs dry-run; link checker; no stale counts; no claim live/production/audited/profit without evidence; no commit/push/deploy/publish without approval. Re-audit docs vs code/CI; record version/date/commit.

---

## 5. Status terkini

- T0.2-T0.5 COMPLETE/integrated.
- T0.1 PROPOSED (owner approval pending); T0.6 COMPLETE (13 findings/10 must-fix; master §12.1); T0.7 docs pass COMPLETE in working tree (uncommitted; commit/push pending).
- T1-T6: NOT STARTED/blocked by gates, except T0.
- Shipping candidate NO-GO; profit-ready NO-GO.
- Repo docs updated in working tree (README/CHANGELOG/EVIDENCE, master/audit/baseline, WORK-PLAN/RELEASE-TEMPLATE/RELEASE-0.1.0, ADRs); no commit/push.

**Next:** owner approval/ADR/change record → T0.6 → T1.1-T1.5 → T2.1-T2.5 → retest H-01..H-05/e2e → T3.1-T3.5 pilot → T4.1-T4.3 → T5.1-T5.4 shipping candidate review. No live/keys/funds without explicit authorization.
