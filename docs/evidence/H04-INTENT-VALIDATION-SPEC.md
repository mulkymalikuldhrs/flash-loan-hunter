# H-04 — Validasi intent / slippage / ABI: spesifikasi + slice implementasi intent (decimals/identitas/timing/limit)

Status: **OPEN (HIGH)** untuk registry/slippage/ABI/parity. **Slice decimals/amount + identitas/timing/limit
2026-12-14 sudah diterapkan:** `parse_intent`/`decide` menolak asset >30, native 0/>18,
est >30 (`Invalid*Decimals`), id kosong/whitespace, chain 0, snapshot > expiry/now, gas 0,
max fee 0, priority > max fee (`InvalidId/Chain/Timing/Limits`); asset 0 dan batas
30/18/30 diterima; +8 test (live 69, total 319). Integrasi `execute`/`execute_with_ledger` untuk kasus invalid sudah diuji (+2 test);
registry/chain binding/receiver/selector/route/ABI/slippage/parity masih open. Dokumen ini merancang target;
tidak ada validasi palsu. Tanggal: 2026-12-14.

## Masalah saat ini
- `decide` memakai angka (profit/gas/freshness/expiry) tetapi belum memverifikasi ulang
  identitas transaksi: registry/venue, chain, receiver, selector, token, route. Decimals,
  id/chain 0/timing/limit sudah dibatasi pada slice 2026-12-14, tetapi belum
  dikonsistenkan dengan registry/token/route.
- Encoding ABI hardcode 2-arg; tidak ada per-venue/per-signature yang aman.
- `max_slippage_bps` didefinisikan sebagai helper tapi tidak dipakai di `decide`.
- Preflight (14 check) bisa READY dengan config yang live tolak; ketidakcocokan preflight/
  live adalah risiko fail-open pada edge.

## Target (acceptance)
1. **Typed amounts/decimals:** seluruh jumlah pakai `Amount`/decimals eksplisit; tolak
   decimals tidak wajar/ campur; native vs asset dipisah secara eksplisit.
2. **Intent schema diperkaya:** registry/venue, route/expected output, min_out, slippage,
   token/decimals, receiver, selector, chain; field wajib hilang = error (tidak default).
3. **Re-validasi di execute (sebelum side effect):** chain == intent.chain_id; receiver/
   selector/token/route valid dan sesuai registry; decimals konsisten; slippage vs state
   fresh; expiry/freshness; no blind reuse. Gagal = reject tanpa side effect.
4. **Per-venue encoding:** encoder transaksi per jalur (EVM/Solana/adaptor), bukan hardcode
   2-arg; test vector per venue.
5. **Preflight/live parity:** preflight memakai pemeriksaan yang sama dengan live (atau
   memanggil fungsi validasi bersama); tidak ada config yang READY tapi live REJECT tanpa
   alasan eksplisit.
6. **Tamper/negative tests:** chain/sender/receiver/selector/token/decimals/route salah,
   stale, slippage terlampaui, ABI malformed, duplicate intent → tolak sebelum side effect;
   dua jalur (live/e2e) menunjukkan perilaku sama.

## Keputusan owner yang dibutuhkan (bukan kode)
- Sumber registry/venue dan cara refresh.
- Sumber oracle/expected output & kebijakan slippage (bps, dinamis/static).
- Enumerator per-venue dan batasan (EVM vs Solana; adaptor).
- Apakah single-route dulu atau multi-route.

## Non-tujuan
- Tidak menambah validasi yang menganggap lulus tanpa bukti; tidak live/mainnet; tidak
  klaim profit.
