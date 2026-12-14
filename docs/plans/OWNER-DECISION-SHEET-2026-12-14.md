# Lembar Keputusan Pemilik — 2026-12-14 (DIRATIFIKASI via chat)

Agen tidak bertindak sebagai pemilik dan tidak menyetujui keputusannya
sendiri. Dokumen ini berisi rekomendasi agen per item yang selama ini
berstatus BLOCKED-OWNER. Rekomendasi **tidak berlaku** sampai pemilik
meratifikasi secara eksplisit (mis. membalas “setuju semua rekomendasi”
di sesi ini, yang lalu dicatat di CHANGELOG — pola yang sama dipakai
untuk ratifikasi drawdown 1000 bps sebelumnya).

| # | Item | Rekomendasi agen (alasan singkat) | Berlaku bila diratifikasi |
|---|---|---|---|
| 1 | Drawdown limit | 1000 bps (10%), bisa diedit di config | Sudah diratifikasi pemilik (“ya”, 2026-12-14); contoh config memakai 1000 |
| 2 | Slippage paper | 50 bps (nilai fixture yang sudah dipakai di seluruh test/contoh) | Hanya config paper/contoh; live.conf tetap diisi pemilik |
| 3 | Freshness paper | 2000 ms (nilai fixture existing) | Hanya config paper/contoh |
| 4 | RPC allowlist hosts | Kosong = semua RPC ditolak sampai pemilik mendaftar hostname riil | Mekanisme sudah wajib di bridge; daftar host adalah milik pemilik |
| 5 | Venue/route pilot | Satu venue terverifikasi dulu (bukan multi-route) setelah alamat+deployment dibuktikan pemilik | Discovery multi-venue paper tetap jalan; eksekusi riil menunggu data venue |
| 6 | Wallet/signer | Satu signer eksternal milik pemilik (blueprint §8.1); multi-wallet ditunda sampai ADR wallet-registry | Agen tidak memegang key apa pun dalam semua skenario |
| 7 | Sumber data PnL (H-02) | Single-numeraire dulu; sumber delta dari receipt logs yang pemilik pilih | Reconciler tetap fail-closed `MixedAssets`/`MissingData` sampai dipilih |
| 8 | Codeberg divergen | Merge `codeberg/main` ke lokal secara manual + review konflik (bukan force-push) | Butuh kalimat persetujuan merge eksplisit dari pemilik |
| 9 | GitHub 403 | Pemilik perbaiki izin/token repo `mulkymalikuldhrs/flash-loan-hunter` | Agen tidak membaca/menyimpan kredensial untuk ini |

## Tanda tangan keputusan
Pemilik meratifikasi rekomendasi di atas, kecuali yang dicoret/diubah di sini:

- Coretan/perubahan: tidak ada
- Kalimat ratifikasi di chat sesi: "setuju" (disusul "ok")
- Tanggal: 2026-12-14

Catatan ratifikasi: pendekatan direkomendasikan disetujui. Nilai/data
konkret yang hanya pemilik bisa memberi tetap menunggu per item:
hostname allowlist (item 4), alamat+bukti deployment venue (item 5),
dan pilihan eksplisit sumber delta logs/trace/balance (item 7).

Tanpa tanda tangan ini, semua rekomendasi di atas berstatus draft dan
tidak mengubah perilaku program (gate tetap 353 hijau paper/offline,
preflight riil tetap NOT READY).
