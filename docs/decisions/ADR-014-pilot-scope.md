# ADR-014 — Scoped Pilot Scope (PROPOSED)

**Status:** PROPOSED — **belum disetujui owner**. Tidak mengaktifkan adapter/live/testnet/mainnet.
**Tanggal:** 2026-12-13.
**Sumber:** blueprint v0.4 §5/§12.3/§17.1; research `protocol-economics.md`, `feasibility.md`; master plan §4/§10.

## 1. Konteks

Pilot butuh satu scope yang jelas: satu chain/venue/strategi, satu adapter, fee payer/funding, receiver/program, limit, dan success metric. Tanpa ini, testnet hasil tidak bisa dievaluasi dan risiko bocor ke luas.

## 2. Usulan pilot

- **Satu jaringan:** Ethereum L1/Base/Sepolia/Base Sepolia (EVM) atau Solana devnet (pilih satu; jangan dua).
- **Satu protokol/market:** Aave V3 `flashLoanSimple` (EVM) atau Kamino (Solana); bukan multi-protocol.
- **Satu strategi:** sederhana arbitrage dua-pool atau liquidation; bukan memecoin/fee-on-transfer/rebasing/long-tail multi-hop.
- **Satu receiver/program:** minimal callback auth, token/amount/fee/repayment/allowance checks; deploy/testnet, record address/program ID/bytecode hash/verification.
- **Fee payer/funding:** owner/sponsor/min working balance; dana kecil + budget failed tx/kerugian; tidak “tanpa modal/tanpa biaya”.
- **Limit:** tx/harian, loss/slippage/gas/compute, min net profit, frequency/expiry, success metric, risk owner/legal/rollback.
- **Mode:** read-only scanner/simulator dulu, lalu testnet small-fund; mainnet terpisah/G8.

## 3. Opsi

A. EVM + Aave V3 + Sepolia/Base Sepolia (terdokumentasi).
B. Solana + Kamino + devnet (fixture/local validator).
C. Paper/replay only (tanpa jaringan) untuk mengukur logika/accounting.

Rekomendasi: mulai C/A read-only/fixture, lalu B/A testnet kecil; jangan langsung mainnet.

## 4. Kriteria penerimaan

- [ ] Registry entry: chain/protocol/market/address/program/fee/pause/liquidity/verification status (`documented`/`verified-onchain`).
- [ ] Adapter/strategy + receiver/program tests: callback auth, token/allowance, fee/rounding, nonstandard default unsupported, reentrancy/order, fuzz/negative.
- [ ] Simulator full-tx/fork/local + vectors; no live claim.
- [ ] Testnet/paper run + drills: pause/kill, restart mid-submit, duplicate/timeout/NoReceipt, rollback, loss/exit/monitoring.
- [ ] Go/no-go dengan evidence; residual risk/owner/expiry; no live/mainnet.

## 5. Non-scope

Mainnet/production, audit pihak ketiga, jaminan profit, multi-chain/multi-strategy, AI key/submit.

## 6. Approval

**PROPOSED / PENDING OWNER.** Tanpa approval + registry verification + change record, tidak ada adapter aktif/testnet/mainnet.

**Link:** `docs/plans/FLH-100-MASTER-PLAN.md`, `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md`.
