# H-02 — Rekonsiliasi/PnL: spesifikasi blocker (bukan implementasi)

Status: **BLOCKER data + desain (single-numeraire).** Dokumen ini merancang apa yang perlu
ada; **tidak** ada implementasi PnL palsu dan **tidak** ada klaim profit. Tanggal: 2026-12-14.

## Yang sudah ada (jujur)
- `crates/reconciliation`: `ReceiptModel` memakai `realized_deltas` dan `fees_paid` per aset;
  `reconcile` hanya mendukung **satu numeraire** (semua entri harus aset identik), dan menolak
  multi-aset (`MixedAssets`). Status `Unknown` → tidak ada PnL; `Reverted/Expired` dengan
  profit positif ditolak (`ImpossibleProfit`).
- Live ledger: bila `realized_deltas` tidak tersedia, hasil tetap `pnl_unknown` / tidak
  diklaim profit (success-but-loss tidak difake).
- `crates/live::Receipt` saat ini hanya `success`, `gas_used`, `effective_gas_price`;
  `tools/flh-bridge/bridge.mjs` `receipt` mengembalikan status/gas/harga/block, **tanpa logs
  dan tanpa delta aset**.

## Mengapa ini blocker, bukan cuma "data kurang"
1. **Data:** untuk delta aktual perlu logs transaksi (ERC-20 `Transfer`/events) atau saldo
   sebelum/sesudah per aset, plus fee yang benar-benar dibayar. Receipt saja tidak cukup.
2. **Desain:** strategi flash loan biasanya multi-aset (token in/out + native gas). PnL
   multi-aset butuh kebijakan numeraire/konversi (mis. USD/NAV) yang **belum ditetapkan
   owner**; skeleton saat ini sengaja menolak multi-aset daripada menebak kurs.
3. **Identitas aset:** setiap entri butuh chain + address/mint + decimals; simbol tidak
   boleh dipakai sebagai identitas.

## Spesifikasi keadaan target (dipakai uji)
- Input: final status, logs/receipt yang cukup, daftar aset dengan identitas, fee per aset.
- Hitung delta per aset (inflow−outflow) dari event/balance yang terverifikasi; fee terpisah.
- Satu numeraire: net = sum(deltas) − sum(fees) dalam aset terpilih.
- Multi-aset: **menolak** (`MixedAssets`) sampai owner menyetujui kebijakan numeraire/
  konversi; jangan agregasi kasar.
- Data hilang/ambiguous/log tidak bisa diparse → **tidak ada PnL** (`pnl_unknown`), bukan nol
  dan bukan profit.
- Reverted/Expired: net ≤ 0; profit positif ditolak.
- Uji wajib: single-aset profit/break-even/loss; reverted/expired; mixed-aset ditolak;
  log hilang/invalid → unknown; tanpa zero-fill; overflow → Err.

## Yang perlu diputuskan owner (bukan kode)
- Numeraire/valuation untuk multi-aset (dan apakah single-aset saja dulu).
- Sumber data: logs RPC (`eth_getTransactionReceipt`), trace, atau balance sebelum/sesudah;
  dan siapa menyediakannya (bridge/signer/monitoring).
- Apakah fee gas masuk numeraire yang sama atau aset terpisah (jika berbeda, perlu aturan).

## Non-tujuan
- Tidak menulis PnL tanpa bukti; tidak live/mainnet; tidak mengklaim profit.
