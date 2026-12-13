# ADR-013 — Live Execution Gate & Disabled-by-Default (PROPOSED)

**Status:** PROPOSED — **belum disetujui owner**. Ini usulan, bukan keputusan final, bukan izin live, dan bukan perubahan kode/kebijakan.
**Tanggal:** 2026-12-13.
**Supercedes:** ADR-012 (status draft) — hanya untuk live execution; blueprint v0.4 tetap source of truth.
**Sumber:** `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md` v0.4 §6.4/§8.1/§12.6/§17.1; audit 2026-12-13; master plan §4/§12.

## 1. Konteks

Repo punya gate `disabled-by-default` dan `FLH_DRY_RUN` default 1, tetapi live/PLAN path (`crates/live`, `tools/flh-bridge`) belum punya signing/broadcast. Audit menemukan H-01..H-06 (kill start-only, loss/reconciliation inkomplet, idempotency unwired, intent/preflight mismatch, bridge tanpa allowlist/signer binding, docs drift). Tanpa ADR ini, status live bisa dibaca sebagai “siap” padahal belum.

## 2. Keputusan yang diusulkan

1. Executor **tetap disabled-by-default**; `FLH_DRY_RUN=1` default; `FLH_EXECUTOR_ENABLE` eksplisit + config + kill switch control + preflight sebelum start.
2. **Tidak ada signing/broadcast on-chain** di repo ini sampai: state/persistence/recovery, intent re-verification, bridge allowlist/chain/signer binding, reconciliation/loss budget, e2e matrix, security review, docs/re-audit, dan owner approval tersedia.
3. `FLH_DRY_RUN=0` **tidak boleh** diisi oleh agent/CI; hanya owner setelah gate S0-S5 dan ADR/change record.
4. Key hanya `secret://...`; tidak ada key/seed/API credential di repo/log/artefak. Signer/feepayer terpisah dan policy-limited.
5. Live hanya setelah testnet/scoped pilot dengan dana kecil/fee payer sponsor; mainnet/G8 terpisah dan butuh approval eksplisit.
6. Preflight dan live status konsisten: jika live menolak, preflight tidak boleh READY tanpa catatan/blocking.

## 3. Scope / non-scope

**Scope:** mekanisme gate, config strict, kill switch reactive, state-before-send, idempotency, reconciliation/loss, bridge hardening, e2e/CI, dokumentasi.
**Non-scope:** mainnet/live production, audit pihak ketiga, jaminan profit, multi-chain/multi-strategy sekaligus, AI menyimpan key/mengirim transaksi.

## 4. Konsekuensi

- Build/test bisa lulus tetapi live tetap NO-GO sampai penutupan H/M dan e2e.
- Maksimal satu sisi jaringan per keputusan (RPC/bridge), tanpa URL bebas.
- Operator harus siap dengan fee payer/dana kecil/budget loss/kill/rollback.
- Akan ada peningkatan test count dan perubah perilaku guard/reject/exit code; test baru wajib.

## 5. Kriteria penerimaan

- [ ] H-01..H-06 ditutup dengan test gagal dulu lalu lulus; M-01/M-12 closed/accepted.
- [ ] State/persistence/recovery/idempotency/reconciliation/loss/exit verified.
- [ ] E2E matrix (success/revert/timeout/hash/NoReceipt/restart/duplicate/kill/signer-chain/malformed/RPC/reorg/replacement) lulus.
- [ ] Security review/adversarial/supply chain; no Critical/High unresolved (or waiver).
- [ ] Dokumentasi/runbooks/ADR/change record konsisten; docs dry-run; no secrets.
- [ ] Owner approval + change record + rollback/incident readiness.

## 6. Open decisions (owner)

Chain/venue/strategy pertama; fee payer/funding; signer/KMS; receiver/program; limit tx/harian/loss/slippage/gas/compute; success metric; review/audit/legal; confirm “shipping” = local candidate.

## 7. Approval

**PROPOSED / PENDING OWNER.** Tanpa approval terekam, tidak ada `FLH_DRY_RUN=0`, signing, broadcast, mainnet, atau live.

**Link:** `docs/plans/FLH-100-MASTER-PLAN.md`, `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md`, `BASELINE-2026-12-13.md`.
