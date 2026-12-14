# Rencana Testnet/Shadow — FLH

Status: **DOKUMEN RENCANA, bukan bukti dan belum dijalankan.** Tanggal: 2026-12-14.
Tidak ada order nyata/mainnet dalam dokumen ini. Rencana ini tidak menyetujui live/mainnet,
tidak menaruh modal, dan tidak boleh dipakai untuk mengklaim profit.

## Tujuan
Menguji jalur live kode FLH (sign → send → receipt → ledger/reconciliation) di testnet atau
shadow, sebelum ada pilhan live kecil. Fokus: divergensi, latensi, biaya, recovery, dan
duplikasi — bukan mengharapkan profit.

## Dua mode (bisa dijalankan terpisah)
A. Shadow replay (read-only / tanpa broadcast)
- Jalankan keputusan kode live vs simulator pada data historis/real, tapi transaksi tidak
  ditandatangani/dikirim (dry-run atau shadow bridge yang mengembalikan hasil simulasi).
- Ukur: selisih keputusan/eligibility, estimasi vs biaya simulasi, latensi pipeline.
- Cocok untuk validasi logika/ledger/recon tanpa risiko on-chain.
B. Testnet micro (sign + kirim ke testnet)
- RPC testnet di allowlist, faucet, kontrak mock DEX/router, signer testnet (kunci terpisah,
  bukan produksi).
- Nilai testnet kecil; tujuan teknis, bukan profit.
- Ukur: latensi sign/send/receipt, sukses/gagal, biaya nyata vs estimasi, recon ledger,
  duplikasi (harus 0), drill kill/restart.

## Prasyarat
- Otorisasi tertulis owner untuk testnet/shadow (bukan live mainnet).
- RPC testnet di allowlist; endpoint id dicatat; TLS/https; tanpa kunci produksi.
- Signer testnet terpisah; kunci di secret manager; FLH_SIGNER_CMD/ADDRESS diset benar;
  FLH_SIGNER_ADDRESS harus sama dengan yang dipakai; config `live.signer_address` wajib
  dan harus sama (H-05 full pinning).
- Config: `live.rpc_endpoint_id`, `live.signer_endpoint` (atau mapping ke env bridge),
  `FLH_BRIDGE_CMD`, `FLH_INTENT_FILE`, `FLH_LEDGER_FILE` (temp), path kill switch,
  `FLH_DRY_RUN` sesuai mode.
- Ledger bersih/valid; satu engine (lock); scheduler/watchdog visible bila dipakai.
- Kontrol: limit keras, daily loss budget, kill switch, dry-run default.

## Tahap
1. Persiapan & preflight: config valid, preflight lulus, signer address sesuai, chain ID
   sesuai, kill switch disengaged, ledger kosong/valid, satu engine. Uji gagal: signer kosong
   atau chain mismatch → tolak sebelum side effect.
2. Shadow replay 24–72 jam (atau N inten): bandingkan keputusan live vs simulator; ukur
   divergensi; pastikan planned/submitted/recovered konsisten; tanpa broadcast.
3. Testnet micro (banyak kali, kecil): sign/send/receipt; ukur latensi (p50/p95), sukses,
   biaya vs estimasi, recon; uji replan/resend ditolak; uji restart setelah submitted/pending
   (tanpa blind resend); uji kill switch (stop/flatten sesuai magic) dan drill.
4. Uji tinjauan: review log/ledger; pastikan tidak ada duplicate/error tak dijelaskan;
   secret tidak di log; allowlist/izin benar.
5. Gate ke pilot live kecil: hanya jika metrik di bawah lulus + otorisasi owner + modal/risk
   ditetapkan. Baru lalu pilot live dengan modal minimal dan skala bertahap (bukan otomatis).

## Metrik & ambang (contoh, perlu disetujui owner)
- Divergensi keputusan shadow vs simulator: 0 pada inten yang diuji (atau semua selisih
  terdokumentasi dengan alasan).
- Recon: 0 baris pending tak terjelaskan setelah reconcile; 0 duplikat submit.
- Latensi: catat p50/p95; bandingkan target; jangan anggap mainnet = testnet.
- Biaya: actual vs estimasi dalam batas; termasuk gas/fee/slippage.
- Drill: kill/restart/reject signer kosong/chain mismatch → tolak sebelum side effect;
  recovery sesuai keputusan.
- Engine: tepat 1 proses; tanpa double-trade.

## Gate ke pilot live (contoh)
Semua di atas lulus untuk M jam/N inten, tanpa insiden tak dijelaskan, owner memberi
otorisasi + batas risiko/modal — baru pilot live minimal dan skala bertahap.

## Non-tujuan / catatan jujur
- Testnet/shadow bukan bukti profit; mainnet punya latensi/MEV/fee/reorg yang berbeda.
- Profit belum terbukti; perlu backtest/walk-forward + shadow + pilot + recon + risk monitor
  independen (lihat tahap di FLH-100-MASTER-PLAN).
- Dokumen ini tidak menyetujui live/mainnet dan tidak self-authorize apa pun.

## Risiko
- Faucet/kontrak testnet bisa berubah; jangan mengandalkan angka spesifik.
- Kunci/credential testnet harus terpisah dan dirotasi; jangan di log.
- Shadow bridge yang terlalu idealisasi bisa menyembunyikan realita; pakai data/latensi
  sekadar realistis.
