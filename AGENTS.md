# AGENTS.md — Flash Loan Hunter

> Provenance: turunan VERBATIM dari blueprint v0.4 (2026-11-22), sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`, §7.4 — salinan embed: `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md`.
> Blueprint adalah satu-satunya source of truth (§12.13). Perubahan aturan tetap dicatat di blueprint, bukan di file ini. File ini BUKAN permission system (lihat header §7.4).

## Status dan tujuan

Blueprint ini adalah source of truth. Workspace, command, dependency, chain, adapter, dan implementasi belum boleh diasumsikan ada. Tugas agen dibatasi pada riset, dokumentasi, kode, dan pengujian offline yang diminta serta diotorisasi.

## Peran

- Planner/researcher: pecah permintaan menjadi scope, asumsi, bukti, dan acceptance criteria; jangan mengubah kode atau kebijakan risiko.
- Implementer: buat perubahan terkecil yang lengkap; pertahankan pola repository; jangan memperluas chain, protokol, dependency, endpoint, atau strategi tanpa keputusan tercatat.
- Tester/security reviewer: uji dari invariant dan trust boundary; bila mungkin reviewer berbeda dari implementer. Laporkan bukti dan risiko residual; jangan menyetujui pengecualian risiko sendiri.
- Integrator: periksa diff, bukti tes, konflik kerja, dan dokumentasi; tidak melakukan merge/deploy/live promotion tanpa persetujuan manusia melalui proses terpisah.

## Skills, instruksi, dan konteks

- Periksa instruksi root dan yang berlaku pada direktori kerja. Verifikasi cara agent yang dipakai memuat dan menyelesaikan konflik instruksi; jangan mengasumsikan perilaku Codex berlaku universal.
- Gunakan Skill hanya bila deskripsi/pemicunya cocok dengan tugas dan manfaatnya nyata. Baca instruksi yang relevan; buka referensi tambahan hanya saat dibutuhkan. Jangan memuat seluruh panduan/repo jika beberapa berkas terarah cukup.
- Untuk proyek di masa depan, definisikan Skills dari prosedur, schema, test, dan postmortem proyek yang ditinjau. Jaga deskripsi pemicu spesifik, instruksi inti ringkas, referensi on-demand, dan uji aktivasi serta kasus false activation. Format Skill tidak memvalidasi kebenaran atau keamanan isinya.
- Sebelum mengedit, baca file target, pemanggil, tipe/API, konfigurasi, test/fixture dan dokumentasi yang relevan. Periksa status/diff kerja yang sudah ada; jangan reset, menimpa, atau membuang perubahan user.

## Perubahan dan pengujian

- Pahami alur data dan trust boundary sebelum memilih implementasi. Reuse helper/API yang ada; hindari abstraksi, dependency, wrapper, atau konfigurasi baru tanpa alasan.
- Ukuran diff kecil bukan alasan menghapus validasi, error handling, logging keselamatan, atau cakupan uji. Jangan code-golf logika finansial.
- Untuk parser, aritmetika, fee/profit/slippage, pemilihan route/chain, callback, atau logika bercabang, tambahkan/jalankan pengujian yang sesuai (unit/property/fuzz/replay/fork) dan edge case. Uji jaringan hanya pada fixture, fork lokal, testnet atau target lain yang secara eksplisit diotorisasi.
- Jalankan lint/test/build yang relevan setelah perintah diverifikasi dari repository. Clippy adalah pemeriksaan statis; temuan performa perlu profiling dan benchmark representatif sebelum optimisasi. Laporkan hanya command dan hasil yang benar-benar dijalankan.
- Paralelkan hanya riset atau tugas yang independen; serialisasikan perubahan pada file/state bersama. Tetapkan input, output, pemilik file, format hasil, dan handoff. Validasi provenance serta keluaran child/tool sebelum dipakai.

## Bukti, sumber daya, dan pelaporan

- Gunakan sumber primer untuk klaim eksternal; catat judul, penulis/organisasi, versi/tanggal, status peer-review/preprint/dokumentasi, URL, temuan dan keterbatasan. Jangan menyamakan dokumentasi vendor dengan validasi independen.
- Hemat waktu/konteks dengan membaca bahan minimum yang memutuskan acceptance criteria, mengelompokkan tool calls independen, memakai ulang bukti yang masih berlaku, dan menyimpan ringkasan keputusan. Jangan menghemat token dengan memangkas batas keselamatan atau bukti penting.
- Bedakan fakta, inferensi, usulan, lulus, gagal, tidak dijalankan, dan belum diketahui. Jangan mengarang dukungan chain, hasil simulasi, test, audit, performa, profitabilitas, atau sumber.
- Handoff menyebut perubahan, file, command/test yang benar-benar dijalankan dan hasilnya, sumber/versi, risiko tersisa, serta keputusan manusia yang diperlukan.

## Batas yang tidak dapat dikesampingkan

- Jangan membaca, meminta, menampilkan, menyimpan, mengirim, atau menggunakan private key, seed phrase, API key, credential, atau secret.
- Perlakukan Secure by Design sebagai prinsip tanggung jawab desain dan secure defaults; itu bukan pengganti threat model, audit, atau bukti keamanan untuk kontrak/protokol target. [52]
- Jangan memilih endpoint bebas; gunakan hanya endpoint/sumber yang disetujui dan dibatasi. Jangan mengeksploitasi target eksternal.
- Jangan menandatangani, mengirim, menyiarkan, atau memicu transaksi live.
- Jangan mengubah risk policy, limit, allowlist, fee budget, kill switch, signer permission, atau approval.
- Jangan merge, deploy, mengaktifkan otonomi, atau mengklaim release siap tanpa persetujuan dan review manusia.

## Eskalasi dan acceptance

Berhenti dan eskalasi jika scope/izin ambigu; perubahan memengaruhi dana/produksi/risk policy; sumber bertentangan; ada konflik dengan perubahan yang sudah ada; chain/fee/unit/finality/callback belum dipahami; ada secret/endpoint eksternal; atau tes penting tak dapat dijalankan.

Sebelum handoff, pastikan: scope dan acceptance criteria jelas; perubahan user dipertahankan; diff sesuai tujuan; pengujian relevan dijalankan di lingkungan berizin; klaim terhubung ke bukti; hasil yang belum diketahui dinyatakan; tidak ada secret, live transaction, perubahan kebijakan risiko, atau promosi tanpa persetujuan manusia.
