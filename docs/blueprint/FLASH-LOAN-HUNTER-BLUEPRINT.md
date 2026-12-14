# FLASH LOAN HUNTER — Blueprint Source of Truth

**Status:** Draft rancangan; belum merupakan implementasi, audit, atau persetujuan untuk mengeksekusi transaksi live.  
**Versi:** 0.4 — 22 November 2026  
**Sumber percakapan:** [Tautan ChatGPT yang dibagikan][34]  
**Tujuan dokumen:** Menjadi rujukan tunggal untuk kebutuhan produk, batas kelayakan ekonomi, arsitektur, pengembangan, pengujian, keamanan, operasi, dokumentasi, dan keputusan yang masih terbuka.

> **Kesimpulan paling penting:** flash loan dapat mengurangi kebutuhan modal pokok untuk satu eksekusi atomik; ia tidak menghilangkan kebutuhan pembayar gas/fee, biaya percobaan gagal, likuiditas, atau risiko rugi. Dengan demikian, “zero initial gas balance” dan “strictly free infrastructure” tidak realistis sebagai kondisi sistem secara keseluruhan kecuali ada sponsor/relayer yang didanai pihak lain. Itu memindahkan biaya dan risiko, bukan menghapusnya. [16] [17] [14] [15]

Label yang digunakan: **[SUMBER]** berarti tertulis pada percakapan yang dibagikan; **[TEMUAN]** berarti didukung sumber primer yang dirujuk; **[INFERENSI]** berarti kesimpulan desain dari temuan; **[USULAN]** berarti rekomendasi rancangan yang belum menjadi keputusan pengguna.

## 1. Rekaman percakapan sumber

Tautan share menampilkan materi di bawah. Teks percakapan dinormalisasi dari markup halaman agar dapat dibaca, tetapi isi pesannya dipertahankan. Halaman yang berhasil dibuka menampilkan satu rangkuman awal dan tiga permintaan lanjutan. Tidak ada jawaban asisten yang terlihat setelah tiga permintaan lanjutan tersebut. Karena itu, dokumen ini tidak mengarang jawaban yang tidak ada di sumber.

### 1.1 Rangkuman awal yang terlihat

**“1. brainstorm Flash loan sesi Gemini:”**

> Berikut adalah rangkuman lengkap dari seluruh pembahasan kita mengenai **Flash Loan** di dunia kripto:
>
> 1. **Konsep Dasar & Mekanisme**
>    - **Definisi:** Pinjaman kripto tanpa agunan (*zero collateral*) yang wajib dipinjam dan dikembalikan beserta biayanya dalam **satu transaksi *blockchain* yang sama** (hitungan detik/milidetik).
>    - **Sistem Anti-Rugi Pokok (*Revert*):** Jika dana gagal dilunasi sebelum transaksi selesai, seluruh rangkaian transaksi otomatis dibatalkan (*revert*) oleh *smart contract* sehingga pinjaman tidak akan dibawa kabur maupun menjadi utang pribadi.
>    - **Alur Dana:** Dana pinjaman **tidak masuk ke *wallet* pribadi**, melainkan langsung diputar di dalam *smart contract* atau bundel instruksi. Hanya **selisih keuntungan bersihnya** saja yang dikirim ke *wallet* Anda.
>
> 2. **Platform & Ekosistem**
>    - **Hanya ada di DeFi (Bukan CEX):** Fitur ini tidak tersedia di *centralized exchange* seperti Indodax atau Binance karena membutuhkan eksekusi *smart contract* langsung di *blockchain*.
>    - **Jaringan EVM (Ethereum, Arbitrum, Base, Polygon):** Menggunakan *smart contract* Solidity di protokol seperti **Aave**, **Uniswap** (*Flash Swaps*), atau **Balancer**. Untuk pengguna tanpa koding (*no-code*), bisa memakai **Furucombo** atau **DeFi Saver**.
>    - **Jaringan Solana:** Sangat aktif karena *gas fee* sangat murah. Eksekusi dilakukan dengan merangkai daftar instruksi (tanpa wajib bikin kontrak baru) di protokol seperti **Kamino Finance**, **Jupiter Lend**, atau **Marginfi**.
>
> 3. **Modal, Batasan Token, & Potensi Hasil**
>    - **Modal Minimal:** **$0 untuk jaminan**, Anda hanya butuh saldo koin *native* untuk membayar biaya jaringan (*gas fee*, mulai dari &lt;$0,05 di Solana/Layer-2 hingga puluhan dolar di Ethereum) dan sedikit cadangan biaya protokol (sekitar 0,001% – 0,05%).
>    - **Batas Maksimal:** Secara teori bisa meminjam hingga seluruh likuiditas menganggur di *pool* protokol, namun secara praktis dibatasi oleh *slippage* (perubahan harga akibat transaksi terlalu besar).
>    - **Aturan Token & *Pair*:** Hanya bisa meminjam aset berlikuiditas besar yang tersedia di *pool* protokol pada jaringan yang sama. Selama transaksi berlangsung, dana bebas ditukar ke *pair* apa pun di DEX, asalkan di akhir transaksi dikembalikan dalam **jenis token yang sama persis dengan yang dipinjam**.
>
> 4. **Penggunaan untuk Trading, Leverage, & Memecoin**
>    - **Tidak bisa untuk *trading* biasa / *futures* murni:** Anda tidak bisa menahan aset pinjaman berhari-hari menunggu harga naik karena harus lunas dalam 1 blok transaksi.
>    - **Bisa untuk *Spot Leverage* (*Multiply / Looping*):** Flash loan dipakai di balik layar (seperti di **Kamino Multiply**) untuk memperbesar posisi aset utama secara instan (misalnya 3x *leverage*). Namun, hasil akhirnya menjadi utang berjaminan biasa yang **tetap memiliki risiko likuidasi** jika harga turun drastis.
>    - **Tidak cocok untuk *memecoin*:** *Memecoin* tidak diterima sebagai agunan *leverage* dan memiliki likuiditas tipis (*high slippage*) serta pajak transfer yang membuat arbitrase *memecoin* sangat sulit berhasil.
>
> 5. **Cara Mendapatkan Keuntungan & Peran AI Agent (MCP)**
>    - **Strategi Profit Nyata:** Karena celah pasar diperebutkan oleh bot cepat (*MEV bots*), keuntungan realistis didapatkan dengan membuat **bot otomatis** untuk:
>      1. **Arbitrase Antar-DEX:** Membeli aset di DEX berharga murah dan langsung menjualnya di DEX berharga mahal dalam 1 transaksi.
>      2. **Likuidasi DeFi:** Melunasi utang posisi *lending* yang hampir bangkrut untuk mendapatkan bonus diskon agunan (5%–10%).
>      3. **Rebalancing Pool:** Mengklaim insentif protokol saat membantu menyeimbangkan likuiditas.
>    - **Peran AI Agent & MCP:** Anda bisa menghubungkan AI Client (seperti Claude/Cursor) ke **Solana MCP** untuk membantu menulis, mengaudit, dan mensimulasikan kode bot, namun **jangan gunakan AI untuk eksekusi *live*** karena latensi AI (detik) kalah cepat dibanding skrip bot mandiri (milidetik).

### 1.2 Permintaan lanjutan yang terlihat

**“3. Lanjutkan brainstorming Flash Loan dengan keputusan berikut:”**

- Target: A
- Ekosistem: Both
- Modal: Zero capital, strictly free infrastructure
- Otonomi: Fully autonomous
- Buat analisis mendalam, peluang, arsitektur, economics, risiko dan strategi pengembangan.

**“5. Finalisasi model operasional Flash Loan Hunter:”**

- Sumber biaya: Profit-funded
- Saldo awal: No initial gas balance
- Deployment: Both chains, independent engines
- Susun blueprint teknis, protocol matrix, execution economics, dan desain sistem zero-capital yang realistis.

**“7. siapkan semuanya”**

- kita akan pakai rust
- semuanya super canggih, cepat, lengkap, minimal biaya, maximwl profi, autonomous, self learning, self evaluate, self learning, agents drive custom base url dan custom api key (openai compatible dan custom)
- semuanya beres lengkap.

Frasa “Target: A” tidak dijelaskan lebih lanjut dalam sumber. Pengulangan “self learning” dan ejaan “maximwl profi” dipertahankan di sini sebagai bagian dari permintaan asli, bukan persyaratan teknis yang sudah dirumuskan.

## 2. Interpretasi kebutuhan dan koreksi penting

### 2.1 Sasaran yang tersirat

**[INFERENSI]** Pengguna ingin sistem pencari peluang flash-loan untuk EVM dan Solana, dibangun terutama dengan Rust, menjalankan engine terpisah per ekosistem, mampu mencari dan mengevaluasi strategi secara otomatis, serta dapat memakai provider AI kompatibel OpenAI maupun provider kustom melalui base URL dan API key. Sistem diharapkan berbiaya rendah dan memakai keuntungan untuk membiayai operasi berikutnya.

### 2.2 Klaim sumber yang perlu dibaca dengan batasan

1. **Revert melindungi state pinjaman, bukan membebaskan biaya transaksi.** Pada transaksi EVM yang gagal, perubahan state dibatalkan tetapi gas tetap dapat terpakai. Perlakuan “gagal tanpa biaya” pada Flashbots Protect adalah aturan jalur tertentu, bukan aturan umum untuk semua transaksi atau relay. [17] [18]
2. **Saldo flash loan dan saldo gas adalah dua kebutuhan berbeda.** Protokol meminjamkan token ketika eksekusi sudah berlangsung; transaksi EVM biasa harus lolos pemeriksaan saldo signer untuk nilai dan batas gas sebelum kode kontrak berjalan. Solana menggunakan fee payer yang harus membayar fee dalam SOL. Fee payer sponsor tetap harus punya SOL dan menandatangani transaksi. [16] [14] [15]
3. **Tidak semua jalur Aave selalu dibayar lunas dengan cara yang sama.** Aave V3 `flashLoanSimple()` adalah jalur satu aset yang harus dilunasi; jalur umum `flashLoan()` dapat membuka utang variabel pada mode tertentu. Jangan menyamakan seluruh fungsi Aave dengan satu perilaku repayment. [1]
4. **“Uang tidak masuk wallet pribadi” adalah pilihan implementasi, bukan hukum universal.** Peminjam/receiver kontrak menerima aset dalam callback, lalu mengarahkan aliran dana sesuai kode. Rancangan yang aman memang sebaiknya tidak mengirim pokok pinjaman ke wallet pengguna; namun kata “hanya profit bersih yang dikirim” harus ditetapkan sebagai aturan pada executor, tidak diasumsikan otomatis oleh protokol.
5. **Biaya tidak konstan lintas waktu dan deployment.** Premium Aave dapat diubah governance; Balancer mengirim fee yang dihitung dari konfigurasi; biaya Uniswap bergantung pada pool dan metode pembayaran; contoh fee Kamino 0,001% dalam dokumen yang diteliti hanya berlaku untuk contoh reserve USDC di SOL/BTC Market. Jangan hard-code angka fee dari ringkasan. [1] [2] [4] [5] [7] [9]
6. **Ketersediaan protokol harus dibuktikan per deployment.** Dokumentasi atau repository yang menunjukkan sebuah interface bukan bukti bahwa alamat program/pool tertentu masih aktif, reserve menerima pinjaman, atau likuiditas tersedia di slot transaksi. Status live setiap chain/market belum diperiksa.
7. **Angka biaya jaringan dan rentang gas pada ringkasan adalah contoh lama, bukan asumsi finansial.** Blueprint ini tidak menganggap biaya Solana/Layer-2 tertentu akan selalu di bawah angka tertentu dan tidak menyimpulkan strategi mana yang akan profit.
8. **Klaim dukungan protokol Solana perlu diverifikasi.** Sumber primer yang diteliti membuktikan interface flash-loan Kamino dan interface historis/SDK Solend-SPL yang ditinjau. Bukti yang dibuka belum cukup untuk menyatakan Jupiter Lend atau Marginfi menyediakan flash loan yang dapat dipakai; keduanya tidak dimasukkan sebagai venue yang didukung sampai ada verifikasi resmi. [9] [10] [11] [12]
9. **Bonus likuidasi, token yang diterima sebagai agunan, dan insentif rebalancing bersifat protokol/market-specific.** Angka 5%–10%, klaim memecoin tak bisa dijadikan agunan, dan peluang insentif pool tidak boleh diperlakukan sebagai fakta universal tanpa verifikasi aturan market yang akan dipakai.
10. **Kecepatan bot bukan bukti keunggulan.** MEV kompetitif dapat memindahkan sebagian besar nilai peluang ke biaya gas/bid/inclusion. Private routing dapat mengurangi paparan ke public mempool pada jalur tertentu, tetapi bukan jaminan inclusion maupun profit. [18] [19]

### 2.3 Keputusan dasar dokumen ini

- **[USULAN]** Bangun Rust untuk layanan off-chain: listener, pengumpul data, pencari peluang, simulator, risk engine, orkestrator, telemetry, dan konfigurasi provider AI.
- **[USULAN]** Putuskan bahasa dan runtime komponen on-chain setelah chain dan protocol target dipilih. Permintaan “semuanya pakai Rust” belum menjelaskan bagaimana callback executor EVM akan dikompilasi dan dijalankan pada target EVM. Jangan menganggap satu implementasi kontrak otomatis berjalan seragam di semua chain EVM. Minimalkan kode on-chain dan uji deployment/runtime secara terpisah.
- **[USULAN]** AI boleh membantu riset dan memberi analisis/hipotesis, tetapi tidak memegang kunci, memilih endpoint secara bebas, atau langsung menandatangani dan mengirim transaksi. Mesin deterministik menerapkan batas strategi dan risiko.
- **[USULAN]** Otonomi hanya diizinkan di dalam batas yang sudah ditentukan dan hanya setelah semua gate keamanan, pendanaan fee, dan pengujian lulus. “Fully autonomous” tidak berarti tanpa limit, tanpa pemilik kebijakan, atau tanpa mekanisme pause.
- **[USULAN]** Produk dimulai sebagai simulator/read-only. Tidak ada klaim “profit maksimal”, “profit terjamin”, “gratis”, atau “siap live” sebelum ada hasil terukur dan audit yang relevan.

## 3. PRD — Product Requirements Document

### 3.1 Ringkasan produk

**Nama kerja:** Flash Loan Hunter.  
**Masalah:** Peluang yang tampak menguntungkan di data pasar belum tentu dapat dieksekusi setelah fee pinjaman, fee DEX, slippage, gas/compute, biaya inclusion, dan kemungkinan transaksi gagal diperhitungkan.  
**Solusi yang diusulkan:** Sistem multi-chain yang menemukan kandidat, mensimulasikan transaksi atomik, menolak kandidat yang tidak memenuhi kebijakan net-profit dan batas risiko, lalu—setelah tahap validasi dan keputusan pendanaan—dapat mengirim transaksi melalui signer yang dibatasi.

**Pernyataan nilai yang dapat diuji:** “Membantu mengidentifikasi dan mengevaluasi kandidat transaksi atomik dengan perhitungan biaya dan bukti simulasi yang dapat diaudit.” Bukan “menghasilkan profit pasti”.

### 3.2 Tujuan dan bukan tujuan

**Tujuan**

- Mendukung dua engine yang independen: satu untuk target EVM yang dipilih, satu untuk target Solana yang dipilih.
- Menghitung kewajiban repayment dan seluruh biaya berdasarkan data/configuration aktual, bukan tarif yang di-hard-code.
- Menolak transaksi jika data penting stale, alamat tidak tervalidasi, biaya tak diketahui, slippage terlalu tinggi, fee payer tidak cukup, atau net profit di bawah batas.
- Menghasilkan rekaman lengkap untuk setiap kandidat: data yang digunakan, block/slot, konfigurasi, hasil simulasi, alasan diterima/ditolak, status transaksi, dan hasil akhir.
- Memungkinkan eksperimen strategi secara offline dan evaluasi perubahan sebelum promosi.
- Mengisolasi provider AI kustom yang kompatibel OpenAI dan provider kustom lain di luar jalur signing.

**Bukan tujuan pada MVP**

- Menjanjikan keuntungan atau menetapkan jumlah hasil tanpa data live dan uji eksekusi.
- Memulai transaksi on-chain tanpa pihak mana pun yang menanggung fee.
- Menyediakan leverage yang ditahan lintas transaksi sebagai flash loan murni.
- Mengaktifkan memecoin, token fee-on-transfer, token rebasing, atau token yang tidak terverifikasi secara default.
- Mengaktifkan semua protokol/chain sekaligus hanya karena SDK atau dokumentasinya tersedia.
- Membiarkan model AI mengubah kebijakan live atau memindahkan aset secara mandiri.

### 3.3 Pengguna dan pemilik keputusan

- **Operator/pemilik risiko:** menentukan chain, venue, token allowlist, anggaran gas, ambang profit, batas posisi, izin signer, dan kondisi penghentian.
- **Pengembang:** mengimplementasikan adapter, simulasi, risk checks, test harness, dan observability.
- **AI analyst (bukan operator berotoritas):** menyusun hipotesis, merangkum dokumentasi, membantu menganalisis hasil dan menghasilkan saran yang perlu divalidasi.

Identitas pemegang kunci, batas penggunaan dana, dan pemilik persetujuan perubahan strategi **belum ditentukan**.

### 3.4 Persyaratan fungsional

- **FR-01 — Registry deployment:** Setiap protokol harus memiliki konfigurasi per chain/cluster berisi alamat program/kontrak, versi, token, pool/market, status dukungan, sumber verifikasi, dan waktu pembaruan.
- **FR-02 — Market state:** Baca likuiditas, fee/premium, pause/enable state, harga, reserve/account, dan block/slot yang berkaitan. Data yang tidak dapat divalidasi harus menyebabkan penolakan kandidat.
- **FR-03 — Candidate discovery:** Hasilkan kandidat strategi dari route yang diizinkan. Kandidat harus menyimpan sumber data, block/slot, token, venue, jumlah, perkiraan repayment, batas slippage, dan expiry.
- **FR-04 — Protocol adapter:** Setiap adapter menerapkan callback dan repayment khusus protokol; tidak boleh menutupi perbedaan transfer eksplisit, allowance pull, account ordering, borrow index, fee rounding, atau pemeriksaan caller.
- **FR-05 — Simulation:** Simulasikan transaksi lengkap—bukan hanya harga dua pool—termasuk flash borrow, operasi perantara, repayment, fee/rounding, batas output dan kondisi revert.
- **FR-06 — Net-profit gate:** Hitung net profit secara konservatif. Tolak kandidat bila nilai/fee tidak lengkap, data terlalu tua, ketidakpastian melebihi batas, atau profit setelah biaya berada di bawah ambang.
- **FR-07 — Transaction policy:** Terapkan chain, program/contract, selector/instruction, token, notional, gas/compute, slippage, frekuensi, batas kerugian, dan aturan fee payer sebelum signing.
- **FR-08 — Signing terisolasi:** Signing hanya dilakukan melalui komponen terpisah dengan otorisasi eksplisit. AI dan layanan strategi tidak boleh membaca private key atau mengubah kebijakan signer.
- **FR-09 — Submission/recovery:** Dukungan public/private routing atau relay bersifat konfigurasi per chain. Simpan transaction signature/hash dan idempotency key; rekonsiliasi hasil dan tangani timeout, reorg, blockhash kedaluwarsa, duplicate, atau status yang belum final.
- **FR-10 — Audit log:** Simpan outcome dan alasan keputusan untuk kandidat yang diterima maupun ditolak. Sanitasi rahasia dan batasi data personal yang dicatat.
- **FR-11 — AI provider:** Sediakan profil provider berisi origin/base URL yang di-allowlist, jenis API, model yang diizinkan, secret reference, timeout, batas data, dan status read-only. Provider khusus harus melalui uji kompatibilitas sebelum diaktifkan.
- **FR-12 — Learning/evaluation:** Rekam data hasil untuk evaluasi offline. Perubahan model, prompt, dataset, feature, atau strategi harus terversi dan diuji sebelum promosi. Tidak ada perubahan bobot atau kebijakan live secara diam-diam.
- **FR-13 — Pause dan kill switch:** Operator harus dapat menghentikan pembuatan, signing, dan submission baru dengan satu kontrol yang tidak bergantung pada provider AI.

### 3.5 Persyaratan nonfungsional

- **Keamanan:** least privilege, pemisahan signer, allowlist endpoint, secret manager, redaksi log, pemeriksaan callback/caller, dan defense-in-depth.
- **Konsistensi:** setiap keputusan terkait block/slot dan snapshot konfigurasi yang dapat ditelusuri; tidak menggabungkan harga dari state yang berbeda tanpa aturan eksplisit.
- **Ketersediaan:** dapat pulih dari putusnya RPC/subscription dengan checkpoint dan rekonsiliasi; subscription bukan satu-satunya sumber kebenaran.
- **Kinerja:** optimalkan setelah mengukur latency end-to-end, stale-data rate, simulation-to-inclusion gap, dan biaya. Jangan menetapkan target milidetik tanpa benchmark target jaringan/provider.
- **Keterlacakan:** setiap transaksi harus dapat dikaitkan dengan versi kode, konfigurasi, strategi, provider data, model/prompt yang memberi masukan (jika ada), dan keputusan risk gate.
- **Portabilitas:** tidak mengunci API internal pada satu provider RPC atau AI; koneksi eksternal dipilih dari daftar yang diotorisasi.
- **Kebenaran sumber:** klaim dukungan protokol dan angka fee harus disertai tautan, versi, chain/market, dan status “dokumentasi” versus “diverifikasi on-chain”.

## 4. Kelayakan ekonomi dan desain “profit-funded”

### 4.1 Rumus kelayakan kandidat

Untuk setiap kandidat, gunakan perhitungan pada satu numeraire yang eksplisit:

```text
NetProfitConservative =
    nilai hasil akhir yang dapat direalisasikan
  - nilai pokok flash loan yang wajib dikembalikan
  - premium/fee flash loan aktual
  - fee swap/protokol pada seluruh langkah
  - gas EVM atau base/priority fee Solana
  - tip, bid, relay, builder, atau biaya inclusion jika digunakan
  - slippage, price impact, dan buffer pembulatan
  - biaya percobaan gagal/ulang yang dialokasikan
  - biaya operasional yang memang ditagihkan ke strategi
  - risk buffer
```

Kandidat hanya dapat diteruskan bila `NetProfitConservative` melewati `min_net_profit` yang ditetapkan operator, data masih dalam batas umur, dan seluruh batas risiko lulus. Nilai “profit” di simulator tidak sama dengan hasil realisasi; reconciliation pascatransaksi adalah sumber hasil aktual.

### 4.2 Mengapa saldo gas awal nol bukan syarat yang layak untuk sistem

- Pada transaksi Ethereum EIP-1559 biasa, node memeriksa saldo signer untuk nilai transaksi dan batas maksimum biaya gas sebelum eksekusi. Pinjaman yang baru ditarik di dalam eksekusi kontrak tidak dapat memenuhi pemeriksaan awal tersebut. [16]
- Jika alamat worker sendiri tidak memiliki ETH tetapi relayer mengirim transaksi, relayer menjadi pihak yang membayar gas dan menanggung biaya kegagalan. Pembayaran kembali dari profit dapat menjadi mekanisme pemulihan biaya pada transaksi sukses, tetapi tidak menjadikan sistem tanpa modal atau tanpa pihak yang menanggung downside. [92]
- Solana memerlukan fee dalam SOL. Fee payer dapat dipisahkan dari pengirim, tetapi sponsor harus didanai dan menandatangani transaksi. Ini memindahkan saldo fee dari alamat worker ke sponsor. [14] [15]
- Revert EVM membatalkan perubahan state, tetapi transaksi yang dijalankan tetap memakai gas. Flashbots Protect memiliki ketentuan khusus untuk tidak memasukkan transaksi yang gagal revert pada jalur tersebut; ketentuan ini tidak boleh disamaratakan pada public RPC, relay lain, atau chain lain. [17] [18]
- Infrastruktur gratis mungkin berguna untuk prototipe dan riset, tetapi blueprint ini tidak menganggap free-tier RPC/AI sebagai infrastruktur produksi yang memiliki jaminan latency, throughput, availability, privasi, atau kapasitas.

**Kesimpulan operasional:** “Profit-funded” hanya mungkin sebagai model *replenishment*: setelah ada sumber dana awal untuk fee payer/signer, profit terealisasi dapat menambah saldo kerja. Jika tidak ada modal awal sama sekali, harus ada sponsor eksternal, hibah, relayer, atau sumber fee lain yang mengizinkan transaksi. Syarat dan risikonya perlu disetujui pemilik sistem.

### 4.3 MEV dan hasil bersih

Arbitrase bersaing dengan searcher lain dan dapat mengalihkan sebagian besar nilai peluang menjadi gas/bid/inclusion cost. Private submission dapat mengurangi eksposur terhadap public mempool pada jalur yang mendukungnya, tetapi tetap membawa ketergantungan pada relay/builder, inclusion, dan kebijakan transaksi. [18] [19] Studi flash-loan (working paper) melaporkan bahwa ketersediaan pinjaman mempersempit kendala pendanaan jangka pendek arbitrase dan memperkuat price discovery, dengan kenaikan depth/TVL tanpa penurunan slippage/volatilitas pada pool yang diuji; itu temuan working paper pada satu set pool, bukan jaminan untuk target [93].

Blueprint tidak mengasumsikan adanya peluang yang cukup menguntungkan, tidak membuat estimasi profit tanpa data, dan tidak menjamin transaksi akan masuk blok/slot. Strategi likuidasi, arbitrase, dan rebalancing harus diperlakukan sebagai modul terpisah yang masing-masing punya aturan eligibility, profitability, dan test suite.

### 4.4 Strategi tambahan sebagai hipotesis yang dapat diuji

**Status semua item di bawah: [USULAN].** Ini adalah tambahan rancangan dan arah eksperimen offline, bukan strategi yang sudah dipilih, diimplementasikan, diuji pada target, atau terbukti menguntungkan. Modul tidak diaktifkan hanya karena paper atau dokumentasi membahas mekanismenya.

1. **Arbitrase siklik dengan gerbang nilai bersih.** Jadikan pencarian siklus multi-pool sebagai kandidat riset pada satu chain dan venue yang dipilih. Satu studi Uniswap V2 historis mengidentifikasi arbitrase siklik dan menghitung gas sebagai bagian material dari pendapatan bruto; studi pengukuran lain menunjukkan peluang yang ditemukan atau disimulasikan tidak identik dengan transaksi yang terealisasi. [68] [63] Uji rute pada snapshot state yang sama, beberapa ukuran transaksi, perubahan likuiditas, biaya pinjaman aktual, rounding, slippage, gas/priority bid, risiko gagal, serta biaya kesempatan. Studi slippage historis menunjukkan adanya trade-off antara adverse execution pada toleransi longgar dan kegagalan/biaya gas pada toleransi ketat; itu tidak menetapkan parameter optimal untuk target. [69] Jangan memakai angka hasil studi historis sebagai proyeksi target.

2. **Arbitrase yang sadar ordering dan kompetisi.** Modelkan kemungkinan kalah urutan, perubahan harga sebelum inclusion, biaya bid/tip/private routing, serta pembagian nilai antara searcher dan block builder. Studi Ethereum mendokumentasikan priority-gas competition; pengukuran berikutnya menemukan konsentrasi searcher dan hubungan dengan integrasi builder dalam sampel/masa tertentu. [62] [64] Paper SSRN juga melaporkan pembayaran arbitrageur kepada settlement privat dan konsentrasi lebih tinggi pada flash-loan arbitrage, tetapi kedua tulisan itu berstatus working paper di SSRN, bukan bukti peer-reviewed yang sudah terkonfirmasi di halaman yang diperiksa. [66] [67] Gunakan temuan tersebut sebagai alasan untuk menguji sensitivitas dan akses pasar, bukan sebagai asumsi bahwa jalur privat tersedia atau memberi keunggulan.

3. **Likuidasi berbasis profit konservatif dan dampak pasar.** Eligibility harus diturunkan dari aturan market/versi aktual, lalu dibandingkan antara nilai collateral yang benar-benar dapat direalisasikan dan bonus, fee pinjaman, gas, tip, slippage, dampak swap, biaya gagal, serta buffer. Studi historis atas beberapa protokol menemukan insentif likuidator dapat berjalan bersama penjualan collateral diskon berlebih; working paper OECD menemukan hubungan antara likuidasi dan volatilitas harga pascalikuidasi, dengan batas observasi yang dicatat penulis. [71] [72] Dokumentasi Aave V4 adalah contoh aturan versi-spesifik—termasuk bonus berbasis lelang—dan bukan parameter universal. [73] Simulasikan kondisi likuiditas menipis, kompetisi, perubahan health factor/oracle, serta batas jumlah dan ukuran pelunasan. Tidak ada rentang bonus umum yang dapat dipakai tanpa verifikasi target.

4. **Pemantauan oracle dan komposabilitas sebagai strategi pertahanan.** Perlakukan pola flash-loan sebagai sinyal investigasi, bukan klasifikasi serangan; riset tentang pola transaksi mencatat bahwa pinjaman kilat juga digunakan secara sah, sementara riset serangan menunjukkan pentingnya urutan tindakan lintas-protokol. [60] [59] [61] Tambahkan skenario uji untuk harga spot yang dapat dipengaruhi, likuiditas efektif, jendela TWAP, asumsi konsumen oracle, kendali urutan blok, aliran harga lintas-kontrak, dan invariant pada callback. Studi oracle dan taksonomi insiden menunjukkan mitigasi tertentu dapat menaikkan biaya manipulasi, tetapi tidak memberi jaminan umum bebas manipulasi. [74] [75] [76] Untuk Uniswap V3, dokumentasi primer menjelaskan mekanisme observasi/TWAP; itu dokumentasi proyek, bukan validasi independen keamanan suatu integrasi. [77] Ide ini memperkuat threat model dan evaluator, bukan mengarahkan executor untuk menyerang protokol.

5. **Arbitrase Solana hanya sebagai eksperimen bersyarat.** Bangun model transaksi yang memasukkan base fee, priority fee, compute-unit limit, akun yang terkunci, fee payer, masa berlaku blockhash dan biaya transaksi gagal. Dokumentasi Solana menjelaskan atomicity transaksi dan fee, sementara dokumentasi Jito menerangkan sifat serta keterbatasan bundle pada layanannya, termasuk bahwa penerimaan submission tidak menjamin inclusion. [78] [79] [80] Bahan literatur yang ditelaah di sini tidak menyediakan studi empiris terverifikasi tentang profitabilitas atau microstructure arbitrase khusus Solana; studi blockchain throughput tinggi yang ditemukan memakai data Base, bukan Solana. [70] Karena itu jangan mengekstrapolasi angka chain lain, menyamakan bundle dengan transaksi tunggal, atau menjanjikan peluang Solana.

6. **Validasi strategi melalui invariant dan fuzzing offline.** Ubah repayment, konservasi saldo, batas exposure, otorisasi callback, dan tidak adanya transfer tak terotorisasi menjadi property/invariant eksplisit. Uji urutan aksi dan kondisi batas pada harness/fork yang menyatakan chain, block/slot, konfigurasi serta asumsi. Paper sintesis serangan dan riset fuzzing dapat membantu memilih skenario, sedangkan Foundry/Echidna menyediakan dokumentasi tooling untuk uji invariant/property-based. [61] [81] [82] Hasil pass hanya berlaku pada properti dan ruang pengujian yang dijalankan; itu bukan audit penuh, bukti tidak adanya bug, atau bukti profit.

Strategi seperti sandwich/front-running terhadap pengguna, manipulasi oracle, atau eksploit terhadap protokol **bukan** target produk yang direkomendasikan. Riset mengenai MEV atau serangan dikutip untuk memahami ancaman, batas ekonomi, dan skenario pertahanan. Rebalancing/incentive capture tetap kandidat terpisah yang belum didukung cukup oleh sumber di bagian ini; jangan masukkan sebagai strategi pilot tanpa dokumentasi resmi tentang mekanisme hadiah dan uji ekonomi khusus.

### 4.5 Cara membaca kekuatan dan batas bukti

- **Paper peer-reviewed:** sumber konferensi/jurnal di bawah mencakup periode, chain, protokol, dataset, dan metode tertentu. Peer review tidak berarti semua temuan berlaku pada deployment target atau menjamin hasil strategi. Contohnya studi flash-loan attacks, MEV, arbitrase dan likuidasi yang terbit pada FC, IEEE S&P, USENIX Security, ACM/WWW dan AFT. [59] [62] [63] [64] [68] [71] [76]
- **Preprint/working paper:** naskah arXiv, SSRN, atau working paper dapat memberi temuan awal dan ide pengujian, tetapi statusnya tidak otomatis peer-reviewed. Dalam hasil yang diperiksa, *Searcher Competition in Block Building* dan *Arbitrage on Decentralized Exchanges* merupakan preprint arXiv; *Battle of the Bots* dan *Limits to Arbitrage in Decentralized Finance* tercatat sebagai posting SSRN. Jangan menyebutnya hasil peer-reviewed tanpa metadata publikasi terpisah yang terverifikasi. [65] [66] [67] [70] [92] [93]
- **Dokumentasi proyek/vendor:** sumber resmi Ethereum, Solana, Aave, Uniswap, Jito, Foundry dan Echidna membantu memahami interface atau kebijakan yang didokumentasikan. Dokumentasi bukan audit independen, dan aturan dapat berbeda menurut versi, chain, cluster atau perubahan jaringan. [19] [73] [77] [78] [79] [80] [81] [82]
- **Tidak satu pun sumber ini membuktikan profitabilitas atau keamanan Flash Loan Hunter.** Paper dapat memberi bukti historis atau hasil model; dokumentasi dapat menjelaskan mekanisme. Kelayakan tetap memerlukan pemilihan target, verifikasi deployment, data mutakhir, implementasi, simulasi penuh, pengujian, review keamanan, dan rekonsiliasi biaya serta hasil aktual.

## 5. Matriks protokol

Status di bawah ini membedakan **perilaku interface yang didukung dokumentasi/repository** dari **status live deployment**. Tidak ada pemeriksaan RPC untuk chain atau market tertentu pada tugas ini.

| Protokol/venue | Mekanisme yang terverifikasi dari sumber primer | Aturan desain adapter | Status dan batas bukti |
|---|---|---|---|
| Aave V3 | `flashLoanSimple()` untuk satu reserve dengan kewajiban lunas; `flashLoan()` dapat mengelola beberapa aset dan membuka utang variabel pada mode tertentu. Callback `executeOperation`; Pool dapat menarik pokok + premium lewat allowance. Premium dapat berubah. [1] | Validasi caller adalah Pool target, market/reserve dan payload cocok, hitung premium dari data aktual, batasi allowance, dan jangan menganggap semua jalur harus dibayar tunai dengan pola yang sama. | Mekanisme didokumentasikan. Alamat, reserve borrowing-enabled, parameter premium, pause, dan likuiditas live per chain belum diverifikasi. |
| Balancer V2 Vault | Memindahkan token ke receiver sebelum `receiveFlashLoan`; receiver mengembalikan pokok + fee secara eksplisit. Implementasi memeriksa panjang array, urutan token, likuiditas, saldo pasca-callback, fee, pause dan reentrancy. [2] [3] [4] | Verifikasi Vault dan permintaan tersimpan; urutkan alamat token, tolak duplikasi, cocokkan token/amount/fee, transfer balik secara eksplisit. Gunakan `feeAmounts` aktual; jangan menganggap fee nol permanen. | Implementasi V2 terdokumentasi. Deployment/Vault dan fee konfigurasi pada chain target belum diverifikasi. |
| Uniswap V2 flash swaps | Semua `swap` dapat memindahkan output sebelum input diverifikasi; data non-kosong memicu `uniswapV2Call`. Pair memeriksa saldo aktual dan invariant. Membayar token yang sama memiliki fee efektif sekitar 0,3009027% atas jumlah yang ditarik; jalur beda-token memiliki perhitungan berbeda. [5] [6] | Verifikasi pair canonical, token, reserve, callback dan repayment. Jangan menyamakan fee efektif dengan 0,3% pada semua repayment. Tolak token yang perilakunya tidak didukung. | Mekanisme didukung dokumentasi dan kode resmi. Pair, likuiditas dan deployment live tidak diverifikasi. |
| Uniswap V3 flash | Memiliki fungsi `flash` tersendiri; callback `uniswapV3FlashCallback` wajib membayar pokok + fee. Fee dihitung dari fee tier dan dibulatkan ke atas; saldo akhir harus memenuhi pemeriksaan pool. [7] [8] | Verifikasi factory/pool canonical, token ordering, fee tier dan konteks callback. Gunakan fee aktual, buffer pembulatan, dan batas slippage. | Mekanisme didukung kode/interface resmi. Pool/likuiditas/deployment live belum diverifikasi. |
| Kamino Lending | Dokumentasi menyusun borrow, operasi lain, dan repay di transaksi Solana yang sama. Contoh USDC pada SOL/BTC Market menyebut fee 0,001% dan mengharuskan peminjam menyediakan fee dari saldo token sendiri. [9] | Bangun transaksi atomik; cocokkan indeks borrow/repay, baca fee dari reserve aktual, periksa saldo fee dan ukuran/compute transaksi. Jangan menggeneralisasi angka contoh ke semua reserve. | Dokumentasi dan repository publik membuktikan interface/artefak, bukan bahwa reserve tertentu aktif atau likuid saat ini. [10] |
| Solend / SPL token-lending | SDK yang ditinjau menghubungkan instruksi flash borrow/repay melalui indeks instruksi borrow dan account tertentu; processor yang ditinjau memeriksa reserve, fee receiver, dan repayment. Interface yang diriset menggunakan SPL Token klasik. [11] [12] | Validasi program, market, reserve, authority, token program, fee receiver, indeks instruksi dan saldo. Jangan asumsikan Token-2022 atau status reserve mendukungnya. | Repository/interface yang dibuka bukan verifikasi bahwa program/reserve mainnet aktif saat ini. Perlu pemeriksaan deployment dan slot on-chain. |
| Jupiter Lend / Marginfi | Tidak ada bukti primer yang dibuka dalam riset ini untuk menyatakan keduanya menyediakan flash-loan interface yang sesuai. | Jangan aktifkan sebagai venue sampai dokumentasi/implementasi resmi, alamat program, repayment rules, dan deployment target diverifikasi. | **Belum terbukti dalam riset ini**; ini bukan kesimpulan bahwa fitur pasti tidak ada. |

### 5.1 Batas runtime Solana yang memengaruhi komposisi

Transaksi Solana menjalankan instruksi sebagai satu unit state: bila instruksi gagal, perubahan state dibatalkan. Namun fee payer tetap merupakan bagian penting dari model biaya. Ukuran transaksi, jumlah instruksi termasuk CPI, compute, akun, recent blockhash, dan versi runtime membatasi rute yang bisa dimuat. Dokumentasi yang dirujuk mencantumkan batas ukuran transaksi dan masa berlaku blockhash; angka tersebut harus diperiksa ulang untuk cluster/runtime target sebelum implementasi. [13] [14]

**Aturan:** jangan merancang rute Solana hanya dari daftar instruksi di atas kertas. Ukur serialization, accounts, compute units, prioritas, blockhash age, dan keberhasilan simulation pada target cluster.

## 6. Arsitektur target

### 6.1 Diagram alur logis

```text
RPC / feed / subscriptions
          │
          ▼
  Chain-specific ingestion ───► state checkpoint & reconciliation
          │
          ▼
  Market / deployment registry
          │
          ▼
  Candidate discovery (deterministik)
          │
          ▼
  Full transaction simulator
          │
          ▼
  Risk + net-profit policy gate ─────► reject + auditable reason
          │
          ▼
  Protocol-specific transaction builder
          │
          ▼
  Separate policy-limited signer
          │
          ▼
  Broadcaster / optional relay / fee payer
          │
          ▼
  Receipt / signature monitor & PnL reconciliation
          │
          └──► offline evaluation dataset, rollback-capable

  AI advisory plane (read-only) ──► research, documentation, hypotheses,
                                    post-trade analysis
  AI plane has no path to signer, key material, arbitrary endpoint, or submit API.
```

### 6.2 Dua engine independen dengan control plane bersama

- **EVM engine:** konfigurasi, nonce, gas, chain ID, contract registry, transaction simulation, callback executor dan submission khusus EVM.
- **Solana engine:** cluster, account/market registry, instruction composition, borrow/repay index, compute budget, blockhash, fee payer, simulation dan signature monitoring khusus Solana.
- **Control plane bersama:** konfigurasi kebijakan, allowlist token/venue, dashboard, audit log, evaluation store, secret reference, approval dan kill switch.
- **Batas penting:** engine EVM dan Solana tidak berbagi asumsi tentang callback, fee, state finality, account model, signing, atau atomicity. Dua transaksi pada dua chain bukan satu transaksi atomik lintas-chain.

### 6.3 Komponen

1. **Ingestion dan state tracking:** provider RPC/subscription, block/slot cursor, deduplication, reconnect, freshness, dan rekonsiliasi. Pubsub harus menjadi sinyal cepat, bukan satu-satunya sumber state. Alloy memberi abstraksi provider/network dan fitur WS/pubsub tertentu; pada Solana gunakan crate client/core resmi sesuai kebutuhan. [20] [21] [22]
2. **Deployment registry:** daftar alamat dan versi yang disetujui, factory/program, market/reserve, token, parameter, status dukungan, URL bukti dan waktu verifikasi. Hindari discovery otomatis yang dapat menambahkan kontrak tak tepercaya ke jalur eksekusi.
3. **Opportunity scanner:** hitung kandidat dari data market yang konsisten. Scanner hanya menghasilkan kandidat; tidak menandatangani atau mengirim transaksi.
4. **Simulator:** membangun transaksi penuh, memeriksa callback, repayment, fees, balance invariant, slippage, gas/compute, dan hasil stres. Simulasi tidak membuktikan inclusion atau profit.
5. **Risk/policy gate:** keputusan deterministik yang menegakkan token, venue, size, fresh-data, expected net profit, budget, exposure, route, fee payer, rate limit, dan pause state.
6. **Protocol adapters:** per adapter ada encoding, callback/repayment, account validation, fee interpretation, error mapping, test vectors, dan versi deployment yang terverifikasi. Jangan memakai satu repayment abstraction generik yang menyembunyikan perbedaan.
7. **Signer service:** interface signing terpisah dari strategi. EVM signing membedakan hash mentah, EIP-191 dan EIP-712 sesuai format yang diminta; Alloy memberi API terpisah untuk bentuk-bentuk ini. Solana signing produksi sebaiknya memakai backend key-management yang sesuai, bukan key tertanam di source. [26] [27]
8. **Broadcaster:** public RPC atau private relay sesuai kebijakan. Mencatat biaya, status, expiry, inclusion, error, serta kebijakan biaya gagal yang benar-benar berlaku.
9. **Receipt reconciler:** menghitung nilai aktual dari receipt/state/signature final, merekonsiliasi delta aset, biaya, revert/failure, dan memasukkan hasil ke ledger.
10. **AI advisory plane:** dokumentasi, ringkasan, pembuatan hipotesis dan analisis offline. Tidak punya tool signing, command shell generik, atau endpoint submission.
11. **Observability:** trace, metrics dan logs yang disanitasi; korelasi per kandidat/transaksi; alarm untuk stale data, callback rejection, fee spike, RPC outage, failed simulation, transaksi pending, risk limit dan secret-access anomaly. [32]

### 6.4 Struktur workspace Rust yang diusulkan

```text
flash-loan-hunter/
  Cargo.toml                 # workspace; lockfile dipertahankan
  crates/
    domain/                  # tipe uang, chain, token, candidate, policy result
    registry/                # deployment/token/venue allowlists dan versioning
    ingestion/               # event, polling, checkpoints, freshness
    evm-engine/              # Alloy provider, nonce, gas, tx lifecycle
    solana-engine/           # Solana client, accounts, instructions, blockhash
    adapter-aave/
    adapter-balancer/
    adapter-uniswap-v2/
    adapter-uniswap-v3/
    adapter-kamino/
    adapter-solend/          # nonaktif sampai deployment diverifikasi
    simulator/               # fork/localnet adapters dan stress tests
    strategy/                # discovery/route search, deterministic
    risk-policy/             # allowlists, limits, net-profit threshold, kill switch
    signing-interface/       # abstraction; tidak menyimpan key di domain crates
    broadcaster/             # RPC/relay adapter
    reconciliation/          # receipt/signature, realized PnL
    ai-advisory/             # provider config; no signing capability
    telemetry/               # traces, metrics, redacted logs
  apps/
    scanner/                 # mode read-only
    executor/                # disabled by default; policy-gated
  docs/
    decisions/               # ADRs
    runbooks/
    protocol-registry/
```

**Implementasi on-chain:** bagian off-chain memakai Rust sesuai permintaan. Bila suatu venue membutuhkan receiver/executor kontrak, implementasi on-chain harus mengikuti runtime chain target dan diuji tersendiri. Keputusan apakah kode on-chain memakai Solidity atau toolchain Rust yang terbukti kompatibel belum dibuat. Hindari menunda pemeriksaan ini sampai menjelang live deployment.

## 7. Aturan AI, provider kustom, dan self-learning

### 7.1 Kebijakan otonomi

| Tingkat | Kemampuan | Status yang diusulkan |
|---|---|---|
| L0 — Read-only research | Membaca dokumentasi, merangkum temuan, menghasilkan hipotesis dan laporan | Boleh setelah data yang dikirim ke provider disetujui |
| L1 — Offline evaluation | Mengklasifikasi hasil historis, membandingkan kandidat, menyarankan parameter | Boleh di sandbox; output dinilai dengan benchmark, bukan langsung dipromosikan |
| L2 — Candidate recommendation | Mengusulkan kandidat untuk simulator deterministik | Boleh; mesin deterministik tetap memvalidasi ulang semua angka dan state |
| L3 — Policy-bounded autonomous execution | Executor dapat mengirim transaksi yang lulus semua hard limits pada strategi/venue yang disetujui | Hanya setelah review, funding/fee payer, security gate, staging dan kill switch lulus |
| L4 — AI mengendalikan key/policy/transaksi bebas | Model bebas memilih URL, memegang key, mengubah limits atau mengeksekusi tindakan arbitrer | **Dilarang** |

OWASP memperingatkan risiko excessive agency bila model memiliki fungsi, izin, atau otonomi berlebihan. Terapkan prinsip izin minimum dan approval untuk tindakan berdampak. [29]

### 7.2 Provider OpenAI-compatible dan custom

**[USULAN]** Buat provider registry administratif dengan field seperti:

```yaml
ai_profiles:
  - id: research-provider-1
    protocol: openai-compatible
    base_url: https://provider.example/v1
    api_key_secret_ref: secret://flash-loan-hunter/research-provider-1
    allowed_models: [model-id-approved-by-operator]
    allowed_data_classes: [public-docs, redacted-simulation-metadata]
    timeout_ms: 15000
    max_retries: 1
    tools_enabled: false
    can_sign: false
    can_submit_transactions: false
```

Contoh ini skematis; bukan endpoint/provider yang sudah disetujui. SDK OpenAI mendukung key dan base URL kustom, tetapi kompatibilitas API tidak membuktikan bahwa endpoint tepercaya atau memiliki praktik privasi yang setara. [28]

**Aturan wajib:**

- API key hanya di secret manager atau secret reference runtime. Jangan memasukkan key ke repository, prompt, log, issue tracker, contoh konfigurasi, telemetry, atau dokumen ini. OWASP menganjurkan pengelolaan terpusat, least privilege, rotasi, audit, versioning dan pemulihan secret. [31]
- Base URL harus berasal dari allowlist administrator, memakai HTTPS, dan ditolak bila mengarah ke loopback, private, link-local, atau alamat internal. Blokir redirect lintas-origin dan egress ke host yang tidak disetujui. OWASP menjelaskan risiko SSRF dan perlunya validasi host/IP serta koneksi terhadap tujuan yang tervalidasi. [30]
- Jangan menerima base URL/API key dari output model atau prompt. Provider kustom tidak boleh memberi model akses ke endpoint transaksi.
- Pisahkan key per provider, fungsi dan lingkungan (dev/test/prod). Beri batas penggunaan, timeout, retry rendah, audit akses, dan prosedur revoke.
- Tetapkan klasifikasi data yang boleh dikirim ke tiap provider. Default hanya dokumentasi publik dan data simulasi yang sudah direduksi; tidak mengirim rahasia signer, alamat sensitif, informasi personal, atau payload yang tidak diperlukan.
- Kompatibilitas custom API harus diuji: bentuk autentikasi, endpoint, skema request/response, streaming, rate limits, timeout, error handling, context limit, logging provider dan kebijakan retensi. Provider yang tidak memenuhi kontrak tidak diaktifkan.

### 7.3 Self-learning dan self-evaluation yang terkendali

- **Data pembelajaran:** simpan kandidat yang diambil, data state pada block/slot, simulasi, keputusan gate, hasil inclusion, biaya, realized PnL dan alasan gagal. Label hasil harus berasal dari rekonsiliasi, bukan semata output model.
- **Pipeline offline:** dataset terversi → pemeriksaan kualitas → train/tune atau perubahan strategi → backtest/fork replay → stress/red-team → perbandingan terhadap baseline → persetujuan → canary terbatas → promosi atau rollback.
- **No online self-modification:** model tidak boleh mengubah parameter live atau menambah token/venue/permission secara otomatis. Pembelajaran online dapat menghasilkan saran, bukan perubahan policy langsung.
- **Evaluasi:** ukur false-positive opportunity, false-negative pada dataset yang diketahui, perbedaan estimasi dan realized PnL, stale-data rejection, biaya gagal, latency, perubahan performa per chain/venue, serta stabilitas pada kondisi stres.
- **Lineage:** catat dataset hash, kode, prompt, model/provider/version, configuration, evaluator, reviewer, ambang lulus dan hasil canary. NIST menyarankan pengelolaan versi/provenance, TEVV berulang, pemantauan pascadeploy dan review insiden untuk sistem GenAI. [33]
- **Rollback:** versi stabil sebelumnya harus dapat dipulihkan; perubahan provider, model, prompt, dataset atau strategy policy yang berdampak pada transaksi mengikuti release gate.

### 7.4 Panduan AI agent pengembangan — template AGENTS.md

**Status:** template yang tertanam di source of truth; belum dipasang atau diuji pada repository karena implementasi belum dimulai. Jika repository kelak dibuat, salin/pecah bagian ini menjadi `AGENTS.md` setelah path, toolchain, dan perintah kerja diverifikasi. Jangan memelihara salinan yang bertentangan: perubahan aturan tetap dicatat di blueprint ini.

Contoh `AGENTS.md` di bawah adalah instruksi kerja, **bukan** permission system, isolasi, atau kontrol transaksi. Pembatasan sungguhan harus diterapkan pada arsitektur, izin tool, CI, key management, dan prosedur operasional. Format `AGENTS.md` bersifat Markdown yang fleksibel; pemuatan dan precedence berbeda antar-agent. [86] [89]

```markdown
# AGENTS.md — Flash Loan Hunter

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
```

#### 7.5 Evaluasi contoh repositori dan panduan

Praktik efisiensi yang dirujuk di sini mempunyai batas berbeda: Ponytail menekankan perubahan kecil yang tetap benar, penggunaan ulang, dan pemahaman alur, tetapi benchmark yang dipublikasikannya bukan benchmark Rust/blockchain; jangan menyamakan sedikit baris kode dengan runtime lebih cepat. [83] `hydro-project/infinity` memberi contoh teknis threads, handoff, isolasi, persistence/idempotency, dan validasi tool, tetapi bukan role-agent flash-loan yang siap dipakai. [84] `anti-slop` berguna sebagai inspirasi untuk klaim yang punya bukti dan hasil pemeriksaan nyata, sedangkan banyak aturan dan gate-nya berfokus UI/subjektif sehingga harus diganti acceptance criteria keamanan/ekonomi yang terukur. [85]

Untuk **Skills**, spesifikasi Agent Skills membedakan metadata dan instruksi inti dari referensi yang dibaca sesuai kebutuhan; dokumentasi authoring menganjurkan skill yang terfokus, bertahap, dan diuji pada tugas nyata. Ini mengurangi konteks yang tidak relevan, tetapi formatnya tidak menjamin pemilihan skill benar atau isi aman. [87] [88] Panduan Codex tentang pencarian file instruksi dan precedence hanya menjelaskan perilaku Codex; implementasi agent lain perlu diperiksa tersendiri. [89]

Untuk mutu kode, Clippy dapat dijadikan lint rutin, tetapi lint `perf` adalah peringatan statis, bukan benchmark runtime atau pemeriksaan profit. Ukur profil workload target sebelum menerima optimisasi. [90] Panduan Trail of Bits dapat membantu menyusun rencana spesifikasi, invarian, analisis statis dan fuzzing EVM, tetapi dokumentasi/vendor guide bukan audit proyek dan tidak otomatis mencakup Solana. [91]

## 8. Keamanan dan threat model

| Ancaman | Dampak | Kontrol minimum |
|---|---|---|
| Callback palsu atau payload yang dimanipulasi | Executor membayar/mengirim aset pada konteks yang salah | Batasi caller ke Pool/Vault/pair/program yang disetujui; cocokkan token, amount, fee, chain, market, payload dan konteks panggilan. |
| Kontrak/program atau token palsu | Kerugian aset atau hasil simulasi menyesatkan | Registry alamat resmi terversi, verifikasi factory/program dan token, allowlist; jangan menambah venue otomatis. |
| Data RPC stale/berbeda | Kandidat tidak valid pada state saat inclusion | Freshness limit, block/slot tagging, cross-check provider, simulasi terbaru, reject pada ketidakcocokan. |
| Manipulasi harga/slippage/MEV | Profit lenyap atau transaksi diperdagangkan melawan sistem | Batas min output, maksimum slippage dan fee, simulation, route-specific policy, optional private submission; bukan jaminan. |
| Biaya gagal/nonce/blockhash/timeout | Saldo terkuras atau transaksi duplikat | Budget percobaan, idempotency, status monitor, replacement policy, expiry, ledger biaya dan kill switch. |
| Kebocoran private key/API key | Penyerang signing atau mengakses provider | Secret manager/KMS/HSM bila tersedia; least privilege; key tidak ada di AI plane; audit, rotasi, revoke, redaction. [27] [31] |
| SSRF melalui base URL kustom | Akses ke layanan internal/metadata dan kebocoran key | Origin allowlist, HTTPS, DNS/IP validation, egress firewall, larangan redirect, audit konfigurasi. [30] |
| Prompt injection/excessive agency | AI mengeluarkan perintah atau mengubah perilaku berbahaya | Read-only AI plane, tools minimum, output dianggap data tak tepercaya, tidak ada shell/signing/submission. [29] |
| Token fee-on-transfer/rebasing/nonstandar | Jumlah aktual berbeda dari asumsi callback/repayment | Default unsupported; tes khusus dan review adapter sebelum allowlist. |
| Upgrade/perubahan governance protokol | Interface atau fee berubah dan mematahkan asumsi | Pantau release/upgrade, code hash/version, pause/fee state; adapter menolak versi tak dikenal sampai review. |

### 8.1 Prinsip signer dan dana

- Signing key harus berada di luar proses/model AI dan tidak pernah menjadi data prompt.
- Gunakan signer interface yang memungkinkan kebijakan transaksi dibatasi: chain ID, target, selector/instruction, token, jumlah, gas/compute, dan recipient.
- Jangan menandatangani calldata/instruction yang tidak melewati pemeriksaan format dan batas kebijakan.
- Gunakan lingkungan dev/test/prod yang terpisah. Kunci dan alamat dev tidak boleh dapat menandatangani transaksi mainnet.
- Jika sponsor/relayer/fee payer dipakai, batas dana, sumber replenishment, kerugian percobaan gagal, dan pihak yang bertanggung jawab harus didokumentasikan sebelum live.
- Pause harus menghentikan submission baru bahkan bila AI provider atau RPC bermasalah. Recovery tidak boleh mengirim ulang transaksi tanpa memeriksa status yang ada.

## 9. Pengembangan dan strategi implementasi

### Fase 0 — Keputusan dan batas produk

Pilih chain/cluster pertama, venue, asset allowlist, strategi pertama, model signer/fee payer, asal dana percobaan, risk owner, dan batas net profit. Definisikan “Target A”. Sampai jelas, jalankan hanya riset dan simulator. Catat pilihan dalam ADR.

### Fase 1 — Domain model dan registry

Implementasikan tipe nominal yang aman untuk token/decimal, chain, amount, fee, block/slot, candidate dan policy result. Bangun registry dengan bukti dan status verifikasi. Tambahkan `unsupported`, `documented`, `verified-onchain`, `staging-tested`, `production-approved` sebagai status eksplisit; jangan memakai boolean `enabled` tanpa provenance.

### Fase 2 — Read-only ingestion dan simulator

Sambungkan provider dengan polling/reconnect dan pencatatan block/slot. Implementasikan scanner tanpa key/signing. Buat simulator penuh dan laporan kandidat. Gunakan Anvil untuk EVM fork pada block tetap; dokumentasi Foundry menunjukkan kemampuan fork dan manipulasi state, namun akun default-nya memakai mnemonic publik sehingga tidak boleh digunakan untuk aset/endpoint publik. [25]

### Fase 3 — Adapter satu per satu

Mulai dengan satu venue/market yang dipilih. Buktikan callback, repayment, fee rounding, caller validation, asset checks dan seluruh revert path. Baru setelah acceptance test lulus tambahkan venue berikutnya. Jangan mengaktifkan 6 adapter sekaligus.

### Fase 4 — Pengujian berlapis dan audit

- **Unit tests:** fee math, rounding, sorting, state freshness, route constraints, policy rejection, error translation.
- **Property/fuzz tests:** caller, amount, token order, callback payload, boundaries, precision, fee states, partial fills dan malformed accounts.
- **Integration tests:** adapter dengan local/fork environment, accounts dan transaction builder.
- **Solana tests:** local validator serta LiteSVM/Mollusk atau harness relevan bila program/instruction perlu diuji; dokumentasi Anchor membedakan pilihan tes lokal dan template Rust/Mollusk. [23] [24]
- **Regression tests:** simpan transaksi/candidate yang berhasil dan gagal sebagai fixture tanpa menyimpan rahasia.
- **Security review:** callback authorization, reentrancy, token assumptions, approvals, signer boundaries, SSRF, prompt injection, logs, recovery.
- **Independent review/audit:** wajib sebelum dana bernilai material atau otonomi live; hasil belum tersedia.

### Fase 5 — Staging dan pengukuran

Lakukan dry-run/paper mode. Ukur peluang kandidat versus simulasi versus hasil inclusion nyata; catat biaya aktual, latency, staleness, failure rate, revert, compute, rejected candidates, dan realized PnL. Jalankan hanya dengan dana/fee payer dan batas yang secara eksplisit disetujui. Jangan menaikkan budget otomatis karena beberapa transaksi sukses.

### Fase 6 — Produksi bertahap

Aktifkan hanya chain, venue, token dan strategi yang lulus gate. Mulai dengan limit rendah, canary yang dapat dihentikan, monitoring real-time dan approval manusia untuk setiap perubahan batas risiko. Otonomi transaksi dalam batas yang telah disetujui dapat dipertimbangkan setelah data staging mendukungnya.

## 10. Kriteria penerimaan (release gates)

Sistem tidak boleh mengirim transaksi live kecuali seluruh yang relevan di bawah terpenuhi:

- [ ] Chain/cluster, deployment, alamat Pool/Vault/pair/program, factory, market, reserve dan token target ditentukan serta diverifikasi dari sumber/deployment terpercaya.
- [ ] Callback mengautentikasi caller; token/account/payload/amount/fee dan konteks cocok; panggilan palsu, replay dan akses tak berizin ditolak.
- [ ] Repayment diuji untuk fee aktual, pembulatan, allowance/transfer, ordering, fee receiver, indeks instruksi dan kondisi batas per protokol.
- [ ] Reserve, liquidity, pause/enable, fee, block/slot, provider health dan fee payer diperiksa sebelum signing. Ketidakpastian material menyebabkan fail-closed.
- [ ] Transaksi lengkap disimulasikan; minimum output, slippage, maximum gas/compute, priority/inclusion cost, rounding dan risk buffer tercakup.
- [ ] Net profit konservatif lulus threshold yang disetujui; threshold, numeraire dan kalkulasi dapat diaudit.
- [ ] Ada pendanaan nyata untuk signer/relayer/fee payer dan biaya percobaan gagal. Tidak mengandalkan modal flash yang baru muncul setelah pemeriksaan saldo awal.
- [ ] Fixture unit/integration/fuzz/regression lulus; tidak ada regression pada route atau callback; versi compiler/SDK/chain config dipin.
- [ ] AI tidak memiliki signer/key, shell umum, atau API submission; provider origin allowlisted; secret tidak terlihat di log/prompt.
- [ ] Monitoring, redaksi log, kill switch, alert, rollback, rotasi secret, runbook incident dan rekonsiliasi transaksi diuji.
- [ ] Pemilik risiko menyetujui mode, limit, pendanaan dan risiko; perubahan material tidak dilakukan diam-diam.

## 11. Operasi, pemeliharaan, dan dokumentasi

### 11.1 Metrik yang harus direkam

- Freshness dan gap block/slot; RPC latency, error, reconnect dan provider disagreement.
- Candidate count, reject reason, simulation result, simulation-to-execution drift.
- Estimasi dan aktual fee/premium, gas/compute, tip/bid/relay, slippage, gross dan net PnL.
- Submission latency, pending duration, inclusion/revert/expiry, duplicate/replacement, dan biaya failed attempts.
- Saldo kerja dan fee payer, burn/replenishment, exposure kumulatif, limit harian, trigger pause.
- AI provider/model/versi, timeout/error, kategori data yang dikirim, evaluasi output, dan perubahan konfigurasi—tanpa mencatat API key atau payload sensitif.

Gunakan trace, metrics dan logs yang saling terhubung melalui correlation ID. OpenTelemetry menyediakan framework untuk traces, metrics dan logs; pemilihan backend, retensi dan akses harus ditentukan proyek. [32]

### 11.2 Runbook minimum

- **RPC/provider down:** stop kandidat yang membutuhkan state baru; jangan mengandalkan cache stale; pindah provider hanya yang disetujui; rekonsiliasi block/slot sebelum resume.
- **Fee spike atau profit threshold gagal:** pause strategi; jangan melonggarkan threshold otomatis.
- **Callback/invariant failure:** hentikan adapter/venue tersebut, kumpulkan calldata dan trace yang sudah disanitasi, jangan retry dengan payload yang sama sebelum root cause jelas.
- **Signer/key incident:** pause submission, revoke/rotate key atau secret, verifikasi transaksi yang belum final, pindahkan kendali sesuai prosedur pemulihan dan audit akses.
- **Provider AI/URL mencurigakan:** nonaktifkan profil AI; jangan membiarkan provider baru aktif otomatis; periksa kemungkinan kebocoran key dan rotasi jika perlu.
- **Protocol upgrade/fee change:** tandai venue “unverified”; hentikan route terkait sampai address/interface/fee diperiksa dan regression tests lulus.
- **Profit/loss menyimpang:** pause, rekonsiliasi ledger, bandingkan estimasi dengan receipt, evaluasi input state dan cost model, baru putuskan resume.
- **Solana blockhash/transaction expired atau status tidak pasti:** cek signature dan status pada RPC yang disetujui sebelum membangun atau mengirim ulang transaksi.

### 11.3 Pemeliharaan rutin

- Pin Rust toolchain dan dependency (`Cargo.lock`) untuk release. Perbarui crate/SDK terencana, review changelog, jalankan seluruh test suite dan security scan.
- Pantau perubahan protokol, governance parameters, deployments, program IDs, fee, pause state dan token program requirements.
- Tinjau allowlist/token dan provider origins; hapus yang tak lagi diperlukan.
- Rotasi dan audit secret; batasi akses, simpan audit, uji revoke dan recovery.
- Tinjau threshold dan cost model dengan data realisasi. Jangan mengubah batas live hanya demi meningkatkan jumlah kandidat.
- Uji backup/restore konfigurasi, registry, ledger, model artifact dan audit log; backup harus dilindungi dan pemulihan diuji.
- Evaluasi performa provider AI secara berkala, termasuk pemrosesan data, latency, error, retensi, perubahan model dan biaya.
- Simpan release notes, deployment manifest, versi code, konfigurasi, keputusan manusia, hash artefak, dan prosedur rollback.

## 12. Rules dan tata kelola source of truth

1. Dokumen ini adalah titik awal rancangan, bukan bukti bahwa bot sudah dibuat, dites, diaudit, atau menghasilkan profit.
2. Setiap klaim teknis baru harus memiliki sumber atau diberi label **[INFERENSI]**, **[USULAN]**, atau **[BELUM DIVERIFIKASI]**.
3. Setiap protocol adapter tidak aktif sampai alamat dan versi deployment untuk chain/market tertentu diverifikasi.
4. Fee dan premium tidak boleh hard-coded sebagai fakta universal; gunakan konfigurasi/hasil aktual dan fail-closed bila tidak diketahui.
5. Flash loan tidak boleh disebut “tanpa biaya”, “tanpa modal sama sekali”, atau “bebas risiko”. Bedakan principal, collateral, fee payer, gas, premium dan biaya operasional.
6. Tidak ada transaksi live sebelum release gates dipenuhi dan sumber biaya/fee payer serta limit disetujui.
7. Tidak ada AI yang dapat menandatangani, memegang key, memilih URL bebas, mengubah allowlist, menaikkan limit, atau mengirim transaksi.
8. AI-generated code atau strategi tidak dipercaya otomatis; harus masuk review, test, simulasi dan version control.
9. Provider AI/RPC/relay harus allowlisted, memiliki profil data/secret yang terdokumentasi, dan dapat dinonaktifkan.
10. Token nonstandar dan protocol yang belum diverifikasi ditolak secara default.
11. Semua keputusan ekonomi dicatat per transaksi dan dibandingkan dengan hasil aktual.
12. Satu perubahan kebijakan, signer, fee model, adapter, provider, atau deployment harus mempunyai pemilik, alasan, tes, tanggal, dan rollback plan.
13. Hanya dokumen ini yang menjadi source of truth proyek untuk rancangan, README rencana, changelog, worklog, dan TODO. Semua bagian itu dipelihara di dalam file ini agar tidak ada dokumen rencana yang bersaing. Source code dan bukti pengujian nantinya tentu berada pada repositori/sistem yang sesuai; file tersebut harus menunjuk versi dokumen ini dan tidak boleh mengubah kebijakan tanpa change record.

### 12.1 Template catatan keputusan (ADR)

```text
ID:
Tanggal:
Status: proposed | accepted | rejected | superseded
Keputusan:
Konteks dan bukti:
Alternatif:
Dampak ekonomi/keamanan:
Pemilik persetujuan:
Syarat pengujian:
Rencana rollback:
Referensi:
```

## 13. Keputusan terbuka sebelum implementasi live

1. Apa arti **“Target: A”** dan apa tujuan produk yang menjadi ukuran keberhasilan?
2. Chain EVM dan cluster Solana mana yang dipilih sebagai target pertama? “Both” tidak menjawab deployment mana yang dimaksud.
3. Venue, market, reserve/pool, token allowlist dan strategi pertama apa yang dipilih? Apakah MVP hanya arbitrase atau juga likuidasi/strategi lain?
4. Apa sumber fee awal jika tidak ada saldo gas? Apakah ada sponsor/relayer/fee payer eksternal, dan siapa menanggung transaksi gagal?
5. Apakah sistem hanya Rust off-chain, atau Rust juga wajib untuk komponen on-chain? Runtime/kompatibilitas target harus dibuktikan.
6. Siapa pemilik signer dan limit dana? Apakah signer berada di KMS/HSM/managed service atau desain lain yang disetujui?
7. Berapa ambang net-profit minimum, slippage maksimum, biaya transaksi maksimum, budget gagal, exposure harian, dan kondisi kill? Nilainya belum tersedia dan tidak boleh ditebak.
8. Provider RPC/relay mana yang dipercaya, dengan strategi failover dan data retention apa?
9. Provider AI/custom API mana yang diizinkan; model dan kelas data apa yang boleh dikirim ke masing-masing? Detail vendor/URL/key belum diberikan.
10. Apakah “fully autonomous” berarti bot boleh mengeksekusi route yang sudah disetujui dalam hard limits, atau juga mengubah strategi/policy? Rekomendasi dokumen ini: hanya opsi pertama, setelah gate lulus.
11. Apa definisi “strictly free infrastructure”? Bila berarti tidak ada biaya berulang sama sekali, kebutuhan RPC, relay, AI, hosting dan observability masih belum terpenuhi.
12. Apakah Solend/SPL, Kamino dan setiap EVM deployment masih aktif pada chain yang akan ditarget? Perlu verifikasi on-chain sebelum memilih.

## 14. Ringkasan keputusan yang dapat diambil sekarang

- **Diterima sebagai visi:** dua engine independen EVM/Solana; Rust untuk bot off-chain; sistem melakukan riset/simulasi/evaluasi; provider AI kompatibel OpenAI/custom dapat dikonfigurasi.
- **Tidak dapat dianggap terpenuhi:** zero capital absolut, no initial gas balance untuk seluruh sistem, seluruh infrastruktur gratis, profit maksimum, dukungan semua protokol, otonomi AI bebas.
- **Rekomendasi rilis awal:** Rust read-only scanner + simulator, satu chain dan satu venue terpilih, registry allowlist, model biaya konservatif, log audit, tidak ada signing.
- **Syarat sebelum live:** tentukan sumber pendanaan fee, signer, strategi/venue, parameter risiko; verifikasi deployment; lulus acceptance gates, review keamanan, staging, dan rekonsiliasi hasil.

## 15. Pain points dan kebutuhan yang diturunkan

Bagian ini menghubungkan masalah yang ingin dipecahkan dengan kontrol produk dan bukti yang diperlukan. Pain points berikut adalah analisis rancangan, bukan klaim bahwa kerugian atau kegagalan tertentu pernah terjadi pada pengguna.

| ID | Pain point | Dampak jika tidak ditangani | Kontrol/requirement terkait |
|---|---|---|---|
| P-01 | Selisih harga yang terlihat adalah gross opportunity, bukan profit yang bisa direalisasikan. Persaingan ordering/MEV, premium pinjaman, swap fee, gas, tip, slippage, rounding, dan biaya transaksi gagal dapat menghapus margin. [19] [53] | Kandidat tampak menguntungkan di scanner tetapi rugi setelah inclusion atau tidak masuk blok/slot. | FR-05/06; perhitungan net-profit konservatif; kriteria AC-ECON; telemetry gross vs realized PnL. |
| P-02 | Inklusi tidak pasti dan jalur private/public memiliki perilaku, biaya, latency, dan kebijakan yang berbeda. Fitur proteksi milik penyedia tertentu bukan jaminan universal. [18] [54] | Transaksi tidak masuk, terlambat, terekspos, atau fallback ke jalur dengan asumsi privasi berbeda. | FR-09; matriks routing per endpoint; catat jalur, status inclusion, biaya, dan alasan fallback. |
| P-03 | Kegagalan tidak selalu gratis: revert EVM tetap menggunakan gas; transaksi Solana gagal tetap membayar fee. Pada Solana legacy/v0, priority fee memakai CU limit yang diminta; format transaksi dan runtime harus diperiksa. [14] [17] [55] [56] | Percobaan berulang menguras fee payer walau tidak ada profit. | FR-07/09/13; hard cap fee; budget gagal; stop setelah status belum pasti; AC-ECON/OPS. |
| P-04 | Panggilan eksternal/callback EVM menyerahkan kontrol. Return `false`, allowance lama, perilaku token nonstandar, rounding dan urutan transfer dapat merusak asumsi adapter. [35] [38] | Reentrancy, repayment gagal, allowance berlebih, atau hitung saldo yang keliru. | FR-04/07; review call graph; batas token; pengujian callback, token, allowance dan repayment. |
| P-05 | Di Solana, account/program yang diberikan pemanggil harus divalidasi pada lapisan aplikasi. Batas privilege CPI runtime bukan pengganti validasi owner, signer, PDA, tipe akun, relasi mint/vault, dan program CPI yang diizinkan. [36] [37] | Instruksi dapat memakai akun/program yang tidak diharapkan atau mengasumsikan semantik yang salah. | FR-01/04/07; account validation matrix; uji akun spoof/duplikat/PDA/CPI. |
| P-06 | Dukungan pada dokumentasi atau SDK belum membuktikan alamat deployment, versi, reserve, fee, likuiditas atau status live di chain/market tertentu. | Engine mengeksekusi terhadap target usang/palsu atau menggunakan bukti yang tidak lagi relevan. | FR-01/02; deployment evidence register; status default non-operasional sampai diverifikasi; re-check saat perubahan material. |
| P-07 | Data dari RPC, quote, harga, pool dan simulator dapat berbeda atau stale; komposisi route multileg menambah peluang state berubah sebelum inclusion. | Candidate salah atau profit terestimasi berlebihan. | FR-02/05/06; block/slot tagging, freshness rule, source disagreement rejection, simulasi terbaru dan reconciler. |
| P-08 | Unit test/mocks saja tidak menutup urutan stateful, kegagalan antar-leg, kondisi batas, atau perilaku runtime. Fuzz/formal tools juga hanya memeriksa properti dan model yang benar-benar disediakan. [44] [45] [46] [47] | Bug lintas komponen lolos meski happy path lulus; hasil formal disalahartikan sebagai jaminan umum. | Test matrix per engine/adaptor; invariant, fuzz, replay, fork/validator test; nyatakan coverage dan batas alat. |
| P-09 | Dependency, toolchain, action CI dan konfigurasi build dapat berubah atau disalahgunakan. Tanpa lockfile, review exception, izin minimum dan provenance, artefak rilis sulit direproduksi. [40] [41] [42] [43] [50] | Binary yang diuji bisa berbeda dari yang disetujui; rahasia CI berisiko terekspos. | Secure SDLC; lockfile; CI least privilege; manifest, digest, SBOM/provenance jika dipilih; AC-SDLC. |
| P-10 | Tanpa change record, source register, runbook dan postmortem, operator sulit mengetahui apakah sebuah endpoint/deployment masih valid atau apa yang aman dilakukan saat kejadian. [48] [49] [51] | Respons terlambat, perubahan konfigurasi tidak terlacak, atau resume dilakukan sebelum penyebab dipahami. | Registry, change-control, incident playbook, postmortem action tracker dan tabletop. |
| P-11 | AI kustom menambah risiko endpoint/retensi data dan prompt injection, sementara output probabilistik tidak cocok menjadi otoritas transaksi. [29] [30] [31] | Rahasia/data sensitif bocor atau rekomendasi tak tervalidasi memengaruhi aset. | AI advisory plane read-only; origin allowlist; secret isolation; data classification; review manusia dan log lineage. |
| P-12 | “Zero capital”, “no initial gas” dan “strictly free” mengabaikan pihak yang harus mendanai fee payer, infrastructure, dan transaksi gagal. [14] [15] [16] [17] | Model bisnis tidak dapat beroperasi atau biaya tersembunyi dipindahkan ke sponsor. | Keputusan pendanaan wajib; jangan aktifkan live tanpa fee payer/budget, sponsor yang menyetujui, dan downside budget. |

### 15.1 Prinsip penyelesaian pain points

1. Mesin deterministik, bukan model AI, menjadi otoritas akhir untuk alamat, state, fee, repayment, risk gate, signing dan submission.
2. Ketiadaan data atau bukti penting adalah alasan menolak eksekusi, bukan alasan memakai nilai default yang optimistis.
3. Keberhasilan simulasi, testnet, fork atau audit terbatas tidak membuktikan peluang profit di masa depan maupun keamanan semua deployment.
4. Ukur hasil dengan biaya dan saldo terealisasi. Jangan menyamakan peluang yang ditemukan, simulasi sukses, transaksi terkirim, transaksi included, dan profit bersih.

## 16. Rencana audit dan assurance

**Status saat dokumen ini diperbarui: belum ada kode yang diaudit, belum ada audit internal/eksternal yang dijalankan, dan belum ada deployment yang disahkan.** Ini adalah rencana kerja dan kriteria bukti; statusnya tidak boleh dipromosikan menjadi “audited” tanpa artefak serta sign-off yang sesuai scope.

### 16.1 Jenis review yang direncanakan

- **Design/threat-model review:** arus dana, trust boundaries, privilege, dependency pada RPC/relay/AI, skenario abuse, fail-safe dan kewenangan operator sebelum kode executor dibuat.
- **Code review dan automated security review:** Rust service, parsing/encoding, kalkulasi aritmetika, konfigurasi, adaptor, kontrak EVM/program Solana bila ada, dependency dan pipeline build.
- **Protocol/deployment review:** bukti chain ID/cluster, alamat resmi, code hash/program ID, ABI/IDL, versi, konfigurasi market/reserve/pool dan status yang benar-benar dibaca dari sumber/deployment target. Pemeriksaan dokumentasi saja diberi label “documented”, bukan “verified on-chain”.
- **Economic/control review:** kebenaran numeraire, decimals, rounding, repayment, premium, biaya gas/compute, tip, budget kegagalan, beneficiary, saldo awal/akhir, batas profit dan rekonsiliasi.
- **Operational review:** pause/kill switch, permission signer, recovery, alert, audit log, fee payer, provider failover, insiden, backup/restore dan rollback.
- **Independent audit:** sebelum dana bernilai material atau otonomi live, reviewer independen menilai versi dan cakupan yang disepakati. Audit hanya bukti pada commit/scope/konfigurasi yang disebut; bukan sertifikasi bahwa sistem bebas bug atau profitable. [39]

### 16.2 Invariant dan area pemeriksaan

Sebelum implementasi, pemilik risiko dan engineer harus mengubah aturan berikut menjadi spesifikasi yang tidak ambigu dan test oracle:

1. Flash debt dan premium yang diwajibkan harus dibayar pada transaksi atomik yang sama, atau seluruh jalur gagal sesuai perilaku chain; tidak boleh ada keadaan “berhasil sebagian” yang diasumsikan aman.
2. Perubahan saldo aset executor/beneficiary harus sama dengan transfer yang diotorisasi dan biaya yang dinyatakan. Definisikan perlakuan dust, token decimals, saldo awal, fee token dan token yang tidak standar.
3. Net profit harus dihitung dari hasil/saldo aktual setelah seluruh biaya dan pembulatan konservatif. Tidak ada kandidat yang lolos jika input biaya atau satuan tidak diketahui.
4. Callback hanya diterima dari lender/pool/program yang dikonfigurasi; chain, origin, fase, token, jumlah, premium/fee, payload, signer/account dan tujuan harus cocok.
5. Semua kontrak, program, pool, router, mint/token dan endpoint yang berpengaruh pada aset harus berasal dari registry allowlist yang terversi. Upgrade/config yang tidak dikenal menonaktifkan adapter terkait sampai review.
6. Key tidak tersedia bagi AI, scanner, test job umum atau code path arbitrer. Signer menegakkan target, chain, instruction/call, aset, ukuran dan fee yang disetujui.

Untuk EVM, review call graph dan seluruh external call/callback; uji reentrancy dan urutan interaksi, callback palsu, return `false`, allowance, saldo aktual, pembulatan, token yang didukung, batas selector/target, chain ID dan code/interface. Solidity menjelaskan bahwa external call menyerahkan kontrol dan pola Checks-Effects-Interactions perlu dinilai dalam konteks keseluruhan alur. [35] ERC-20 mengharuskan caller menangani `false` dan mendefinisikan perilaku `approve` yang perlu diperhitungkan. [38]

Untuk Solana, buat matriks akun per instruksi yang memeriksa address/PDA dan seeds, owner, signer, writable, tipe/discriminator, authority/mint/vault, program CPI, token program/extension yang didukung dan akun duplikat. Batas privilege CPI runtime mengurangi kelas risiko tertentu tetapi bukan validasi semantik account/program oleh aplikasi. [36] [37]

### 16.3 Paket kesiapan audit dan penanganan temuan

Sebelum audit eksternal, paket bukti harus berisi tag/commit dan hash, source code yang termasuk scope, toolchain dan dependency lock, deployment register, diagram call/data flow, threat model, asumsi, daftar fitur/token/protokol yang didukung, hasil test yang dapat dijalankan ulang, konfigurasi target, dan daftar komponen yang dikecualikan. Panduan kesiapan audit OpenZeppelin juga menekankan test yang dapat dijalankan dan edge-case, dokumentasi maksud/asumsi, serta proses perbaikan dan peninjauan ulang. [39]

Setiap temuan harus memiliki ID, deskripsi, kondisi pemicu, dampak, severity menurut rubrik proyek, bukti/reproduksi, komponen dan versi terdampak, owner, mitigasi, perbaikan, status retest, residual risk, serta approver jika ada waiver. Definisi severity dan tenggat remediasi adalah keputusan proyek; angka SLA belum ditetapkan. Temuan kritis/tinggi yang belum ditutup memblokir live kecuali pengecualian risiko tertulis disetujui pejabat yang berwenang, punya mitigasi, masa berlaku dan tanggal review.

Perubahan material pada adapter, signer, fee/profit logic, alamat, dependency, compiler/runtime, risk policy, AI egress, atau jalur submission membatalkan bukti terdampak dan memerlukan analisis dampak serta test/audit delta. Audit sign-off mencantumkan versi, scope, asumsi, temuan terbuka, pengecualian dan batasan; tidak boleh ditulis sebagai “aman sepenuhnya”.

## 17. Rencana implementasi dan Secure SDLC

Bagian ini memperinci fase 0–6 yang sudah dijelaskan pada §9; implementasi tetap belum dimulai dalam tugas ini.

### 17.1 Urutan kerja dan artefak per fase

| Tahap | Hasil yang harus diserahkan sebelum maju | Gate |
|---|---|---|
| I-0 — Product/risk decisions | Definisi “Target A”; pengguna dan keberhasilan; chain/cluster pilot; strategi pertama; aset/venue; fee payer dan sumber biaya; risk owner; ambang ekonomi; definisi mode autonomous. | Tidak ada coding executor sebelum keputusan yang memengaruhi dana, jaringan dan kewenangan ditulis sebagai ADR. |
| I-1 — Specification | Domain types, satuan uang/decimals, event/data contract, deployment registry, invariant, state machine kandidat-ke-transaksi, error taxonomy, API antar-engine, acceptance matrix. | Requirement harus punya ID, pemilik, sumber keputusan, kondisi lulus/gagal, dan bukti yang diharapkan. |
| I-2 — Read-only prototype | Ingestion dan snapshot bertanda block/slot; kandidat simulasi; perhitungan net konservatif; audit trail; tidak ada key atau fungsi submit. | Paper/replay konsisten dan rejection reasons dapat direproduksi. |
| I-3 — Satu adapter pilot | Satu chain, satu protocol/market, satu strategi; adapter dan simulator khusus; test vectors; registry dengan bukti deployment. | Review adapter, stateful/fuzz/integration test, verifikasi alamat dan acceptance semua lulus. |
| I-4 — Dual-engine expansion | Port pola ke engine kedua hanya setelah pilot tervalidasi; tidak berbagi asumsi atomicity, fee, account, signer atau recovery. | Bukti terpisah untuk chain/cluster, protocol dan rute; kegagalan satu engine tidak mengirim transaksi melalui engine lain. |
| I-5 — Staging/shadow | Fork/local validator/testnet atau paper mode; telemetry end-to-end; tabletop; rollback/pause; perbandingan estimasi dengan hasil simulasi/inclusion. | Pemilik risiko menetapkan angka minimal dan durasi dari kapasitas/data nyata; belum boleh menambah otonomi otomatis. |
| I-6 — Controlled release (masa depan) | Security review/audit scope, pendanaan fee eksplisit, manifest artefak, operator/on-call, policy signer, alerting dan prosedur penghentian. | Human approval eksplisit; canary limit kecil; hard stop pada penyimpangan; perluasan hanya setelah bukti dan review. |

### 17.2 Secure SDLC dan kebijakan CI

SSDF NIST menyarankan praktik keamanan dimasukkan ke siklus pengembangan, termasuk kriteria pemeriksaan keamanan yang dapat dilacak dan bukti yang dilindungi. Ini adalah kerangka proses umum, bukan audit khusus DeFi atau bukti kepatuhan proyek. [40] Terapkan paling sedikit:

- Pin Rust toolchain, target, komponen formatter/linter, versi SDK, dan `Cargo.lock`. Jalankan build/test terkunci; Cargo menjelaskan `--locked`, `--offline` dan `--frozen`, termasuk batas bahwa mode offline dapat menghasilkan resolusi yang berbeda dari resolver online. [41]
- Gate PR menjalankan format check, lint yang disetujui, unit/integration/property tests, build per target/feature, pemindaian dependency, secret scan, serta pemeriksaan perubahan deployment/config. `cargo audit` membaca RustSec Advisory Database; jika advisory dikecualikan, simpan ID, alasan, owner, approver dan tanggal tinjau. [42]
- Tetapkan policy untuk `unsafe`/FFI: tidak ada penggunaan baru tanpa alasan terdokumentasi, batas safety invariants, reviewer kedua dan pengujian target. Kecualikan hanya melalui keputusan tertulis.
- CI berjalan dengan permission minimum. PR dari fork atau kode tidak tepercaya tidak boleh membaca signing/RPC secrets atau memperoleh akses tulis. Pin third-party actions ke full commit SHA atau gunakan workflow dependency lockfile; proteksi workflow dan branch sensitif melalui review/owner. [43]
- Pisahkan build/test dari job release/signing; artefak yang diuji harus identik dengan artefak yang dipromosikan. Catat source commit, lockfile hash, toolchain/build environment, target/fitur, konfigurasi non-secret, binary digest dan provenance/SBOM bila dipilih. Spesifikasi SLSA terkini menyediakan konteks provenance/build; jangan klaim level tertentu tanpa memenuhi seluruh persyaratan versi yang dipilih. [50]
- Rahasia hanya tersedia pada job yang benar-benar memerlukan dan tidak pernah dicetak ke log. CI tidak memperoleh kuasa untuk membuka posisi atau mengeksekusi transaksi live.

### 17.3 Strategi verifikasi dan pengujian yang ditingkatkan

Uji masing-masing lapisan dan komposisinya: (a) aritmetika/profit oracle; (b) parser, state dan planner Rust; (c) setiap protocol adapter; (d) executor kontrak/program; (e) transaction builder, signer policy dan submission mock; (f) rekonsiliasi saldo/fee end-to-end.

- **Unit/property tests:** decimals, fixed-point, overflow, rounding, token ordering, account validation, stale state, fee/premium, slippage, policy limits, serialization, failure translation dan deterministic replay.
- **Adversarial tests:** callback/callee tak tepercaya, return `false`, allowance tersisa, token transfer fee bila didukung, router/pool salah, pinjaman kurang bayar, gagal pada tiap leg, saldo dust, extreme quote, spoof owner/signer/program/PDA, akun duplikat, CPI target tak diizinkan, compute/size limit, timeout dan duplicate submission.
- **Stateful fuzz/invariants:** Foundry dapat menguji urutan pemanggilan acak; jika `check_interval` diubah dari satu, ada risiko pelanggaran sementara terlewat. Gunakan invariant checks per langkah untuk gate yang menjaga dana, handler/corpus yang disimpan, dan replay seed/counterexample. [44]
- **Solana fuzz/instruction tests:** Anchor/Crucible mendukung rangkaian stateful, pemeriksaan invariant, replay/minimisasi crash dan coverage; Mollusk berguna untuk mengeksekusi ELF/instruksi dengan akun eksplisit, tetapi bukan validator runtime penuh. Tambahkan pengujian runtime/validator untuk perilaku CPI/sysvar/feature yang tidak dimodelkan oleh harness tersebut. [46] [47]
- **Formal checks:** SMTChecker dapat membuktikan assert di bawah asumsi tertentu dan menghasilkan counterexample/unknown; dokumentasikan properti, require assumptions, compiler, timeout, warning serta batas yang belum terverifikasi. Formal check bukan bukti profitabilitas atau kebenaran spesifikasi. [45]
- **Fork/snapshot tests:** catat chain ID/cluster, alamat, code hash/program ID, ABI/IDL, block/slot dan konfigurasi; perubahan material membatalkan bukti sebelumnya. Fork adalah snapshot, bukan prediksi state atau inclusion live.
- **Regression discipline:** tiap bug, fuzz crash, discrepancy biaya atau insiden yang direproduksi menjadi fixture/test; catat seed, versi, state awal, toolchain, expected result dan klasifikasi.

## 18. Dokumentasi, operasi, dan change control

### 18.1 Source of truth dan evidence register

Dokumen ini menampung rancangan produk, README, changelog, worklog dan TODO. File implementasi, hasil test, audit report, serta deployment record di masa depan dapat tinggal pada repositori atau sistem operasional, tetapi harus menunjuk versi dokumen ini dan tidak membuat aturan berbeda. Perubahan kebijakan mengharuskan pembaruan dokumen dan catatan persetujuan.

Setiap entri integrasi menyimpan: engine; chain/cluster ID; protocol/market; address/program/pool/token; factory atau program ID; ABI/IDL version/hash; sumber resmi; code hash atau bukti deployment; block/slot dan waktu verifikasi; verifier; parameter fee/pause/likuiditas yang dibaca; status (`unsupported`, `documented`, `verified-onchain`, `staging-tested`, `production-approved`); masa tinjau/pemicu re-check; dan bukti/test yang menggunakannya. Nilai rahasia dan key tidak boleh dimasukkan.

### 18.2 Berkas bukti dan siklus perubahan

Setiap perubahan kode, dependency, address/interface, market registry, profit model, risk limit, AI provider, RPC/relay, feature flag atau pipeline wajib punya **change record**: ID/tanggal, alasan, deskripsi/diff, dampak ekonomi-keamanan-operasi, owner, reviewer, data/sumber, tes yang dijalankan, keputusan approval, release target, rencana rollback/disable dan waktu efektif. Perubahan darurat tetap dicatat dan menjalani review sesudahnya.

Release manifest menghubungkan commit/tag, dependency lock, toolchain, build environment, konfigurasi non-secret, chain/protocol target, test evidence, security findings/waivers, artifact digest, dan provenance bila tersedia. Dokumen/log/provenance tidak boleh berisi private key, API key, seed phrase, credential, data personal yang tidak diperlukan, atau payload sensitif.

### 18.3 Runbook dan incident response

Runbook untuk setiap mode harus menyebut: sinyal/alert; sumber verifikasi; tindakan aman pertama; kriteria stop/pause; pihak yang berwenang; eskalasi; data/bukti yang dipertahankan; kondisi resume; dan tindakan terlarang. Runbook minimum meliputi:

- RPC/provider outage, block/slot gap, stale atau data silang yang tidak cocok;
- interface/address/code hash/program ID berubah atau deployment tak dikenal;
- simulation gagal, callback/invariant gagal, kenaikan revert, transaksi pending/expired/duplicate;
- fee spike, slippage, compute atau biaya inclusion melampaui limit;
- private relay unavailable, routing berubah/fallback, atau status submission belum pasti;
- credential/signing-key dicurigai bocor, perubahan unauthorized, dependency advisory atau kompromi CI;
- AI provider/URL tak sesuai allowlist atau data yang dikirim melanggar klasifikasi.

Incident playbook menetapkan incident lead, operator per-engine, security contact dan pencatat; severity; kanal eskalasi; timeline; correlation ID; preservasi bukti tanpa secret; containment; rotasi/revocation jika sesuai; recovery/rollback; dan komunikasi yang berwenang. Respons insiden terintegrasi dengan risk management sesuai kerangka NIST SP 800-61 Rev. 3; angka target waktu disepakati proyek, tidak diasumsikan universal. [48]

Untuk insiden bermakna dan near miss, buat postmortem yang mencatat dampak, timeline, pemicu/faktor kontribusi, deteksi, keputusan, tindakan korektif, owner dan tenggat. Template terstandar membantu analisis lintas kejadian; review berfokus pada perbaikan sistem. [49]

### 18.4 Dokumentasi teknis yang wajib tersedia sebelum live

1. Project README yang tertanam pada §20 dan ringkasan struktur repositori.
2. System context, sequence/call-flow dan trust-boundary diagram untuk tiap engine; kode/diagram harus menunjukkan authority, pihak yang menanggung fee dan jalur dana.
3. PRD, domain glossary, risk owner, requirement traceability matrix dan ADR untuk setiap keputusan material.
4. Interface/deployment register, token support policy, protocol assumptions dan sumber verifikasi bertanggal.
5. Threat model, audit scope, invariant, test plan, test evidence, security findings, waiver dan batas audit.
6. Configuration reference tanpa nilai secret; contoh profile diberi tanda placeholder dan tidak dapat dipakai untuk live.
7. Build/release instructions, manifest/provenance, dependency/advisory policy, environment separation dan rollback steps.
8. Operator handbook, monitoring/alert dictionary, runbook, incident playbook, postmortem template, backup/restore dan secret rotation/revocation.
9. Changelog, worklog, TODO dan status keputusan yang tertanam pada §22–24; review owner serta tanggal tinjau di setiap entri.

OWASP ASVS dapat menjadi sumber kontrol teknis yang dipilih untuk komponen aplikasi/service yang relevan, tetapi bukan standar audit flash-loan atau smart contract secara khusus; jika digunakan, catat versi dan alasan applicability. [57] Tata kelola peran, kewenangan serta toleransi risiko perlu ditetapkan proyek; NIST CSF 2.0 adalah kumpulan outcome, bukan checklist implementasi preskriptif. [58]

## 19. Acceptance criteria dan definition of done

Semua kondisi di bawah berstatus **belum diuji / belum lulus** karena implementasi belum ada. “Lulus” di blueprint hanya boleh dicatat setelah bukti tersimpan dan reviewer menandatangani status untuk versi yang dinyatakan.

| ID | Area | Kriteria yang dapat diuji | Bukti minimum |
|---|---|---|---|
| AC-REQ-01 | Traceability | Setiap requirement wajib memiliki ID/version, owner, komponen/chain, metode uji, kriteria pass/fail, reviewer dan evidence link. Tidak ada gate wajib berstatus unknown saat release sign-off. | Requirements matrix dan review record. |
| AC-ECON-01 | Net profit | Pada vector test yang disepakati, profit dihitung dalam numeraire yang dinyatakan, memakai saldo akhir dan seluruh fee/premium/tip/slippage/rounding/buffer; kandidat ditolak bila input biaya hilang atau data stale. | Test vectors, input snapshot, kalkulasi independen dan alasan reject. |
| AC-ECON-02 | Fee payer | Transaksi simulasi memperhitungkan gas/priority fee/compute dan biaya gagal sesuai engine; no-inclusion/revert tidak pernah dicatat sebagai realized profit. Batas numerik mengikuti ADR pemilik risiko. | Simulasi/replay, fee estimate vs receipt/hasil, ledger biaya gagal. |
| AC-ATOM-01 | Atomicity/repayment | Uji kurang bayar/premium salah/gagal repayment ditolak atau revert sesuai protokol; tidak ada profit withdrawal dan tidak ada state parsial yang melanggar invariant. | Integration/fork/local validator evidence per adapter. |
| AC-SEC-01 | Authorization | Callback, target, program, token dan akun yang tidak allowlisted atau tidak sesuai context ditolak; semua kasus palsu/invalid yang didefinisikan menghasilkan fail-closed. | Adversarial tests untuk EVM dan Solana secara terpisah. |
| AC-SEC-02 | Asset invariants | Test suite menunjukkan saldo aset tidak berkurang di luar biaya/transfer yang secara eksplisit diotorisasi; hasil tidak bergantung pada token semantics yang tidak didukung. | Stateful invariant tests, fuzz corpus/replay, saldo sebelum/sesudah. |
| AC-DATA-01 | Freshness/identity | Block/slot, chain/cluster, address/interface, token/mint dan snapshot wajib cocok. Stale, divergent atau deployment yang belum diverifikasi menolak kandidat dan tidak memanggil signer. | Negative integration tests dan log alasan fail-closed. |
| AC-TEST-01 | Test suite | Checkout bersih membangun dengan toolchain/lock yang disetujui; seluruh wajib unit/integration/fuzz/property/regression tests lulus. Tidak ada crash fuzz yang belum ditriase. | CI run, lockfile hash, tool versions, seed/corpus dan test report. |
| AC-TEST-02 | Stateful/formal | Invariant keselamatan diperiksa pada setiap aksi sesuai konfigurasi; counterexample/crash bisa direplay; setiap formal result mencantumkan asumsi, versi dan properti yang benar-benar dibuktikan. | Foundry/Crucible/Mollusk/SMT report sesuai cakupan. |
| AC-SDLC-01 | Supply chain | Lockfile/release dependencies ditinjau; advisory gagal memblokir kecuali exception bertanggal dan disetujui; PR tak tepercaya tidak mengakses secrets/tulis; artefak punya digest terkait commit. | CI policy evidence, advisory report, release manifest/provenance. |
| AC-OPS-01 | Pause/recovery | Kill switch menghentikan kandidat/signing/submission baru tanpa bergantung AI; timeout/unknown transaction status tidak memicu retry buta; rollback/disable diuji di environment non-live. | Tabletop dan test otomatis/non-live dengan rekaman hasil. |
| AC-OPS-02 | Incident | Latihan mencakup sekurangnya RPC/data stale, interface mismatch, dan dugaan credential compromise; peserta dapat menemukan owner/escalation, menahan bukti tanpa secret, dan menghentikan eksekusi sesuai target yang ditetapkan proyek. | Tabletop record, gaps dan action owner. |
| AC-DOC-01 | Documentation | README/status, runbooks, deployment register, change record, test evidence dan version/changelog merujuk commit/config yang sama; alamat tanpa bukti resmi bertanggal tidak dapat menjadi active. | Audit dokumen dan dry-run review oleh operator. |
| AC-AI-01 | AI boundary | AI provider tidak dapat mengakses key/signing/submit API; base URL berada di allowlist; data outbound sesuai kelas yang diizinkan; hasil AI tidak mengubah limit atau memicu aksi. | Permission review, network/config tests dan log redacted. |
| AC-AUD-01 | Audit sign-off | Audit menyatakan scope, version/commit, deployment/config yang termasuk, pengecualian, temuan/waiver, retest dan limitation; temuan residual mempunyai owner/mitigasi/expiry. | Laporan/review tertulis dan closure matrix. |

Ambang numerik seperti minimum profit, budget fee, slippage, jumlah seed/iterasi fuzz, coverage, latency, incident SLA, severity SLA, retention dan canary duration belum diberikan sumber atau keputusan owner. Semua harus ditetapkan sebelum gate yang memerlukannya; jangan menebak atau menyatakan lulus berdasar angka generik. Security checklist/software standard bersifat kerangka yang harus disesuaikan dengan scope, bukan sertifikasi otomatis. [40] [57] [58]

## 20. README proyek (tertanam dalam source of truth)

### FLASH LOAN HUNTER

**Status:** blueprint/rancangan saja. Belum ada implementasi, audit, pengujian, deployment atau transaksi live yang diklaim oleh dokumen ini.

Flash Loan Hunter direncanakan sebagai sistem untuk menemukan dan mensimulasikan kandidat transaksi atomik DeFi pada EVM dan Solana. Tujuannya adalah membantu mengevaluasi apakah suatu peluang tetap melewati semua fee, risiko dan batas kebijakan—bukan menjamin profit atau membuat keputusan investasi.

**Prinsip proyek:** engine on-chain/off-chain dipisah sesuai model chain; Rust dipakai untuk service off-chain; protokol dan deployment diaktifkan satu per satu hanya setelah verifikasi; transaksi ditolak jika data/biaya/alamat tidak pasti; AI hanya advisory; signing terisolasi; tidak ada live operation tanpa pendanaan biaya, risk owner, test, review keamanan dan persetujuan rilis.

**Ruang lingkup rancangan:** EVM dan Solana independent engines, candidate scanner, protocol adapters, full-transaction simulation, net-profit/risk gate, signer policy di masa depan, telemetry, reconciliation, audit plan, secure SDLC, dokumentasi dan acceptance evidence.

**Di luar scope saat ini:** source code siap jalan, endpoint/provider live yang disetujui, wallet/credential, deployment mainnet, strategi profit terbukti, transaksi atau order, dan klaim bahwa setiap protokol/market masih aktif. Rangkuman percakapan bersama yang terbaca tidak mencakup jawaban asisten untuk tiga permintaan lanjutannya; dokumen ini tidak mengarang jawaban tersebut.

**Memulai pekerjaan berikutnya:** gunakan §24 TODO dan §13 keputusan terbuka; pilih satu item P0, catat persetujuan sebagai ADR/change record, lalu turunkan ke requirement dan acceptance criteria. Jangan jalankan kode/transaksi karena README ini bukan instruksi operasional. Repo, bahasa on-chain dan perintah build belum ada/ditetapkan, sehingga perintah install/run sengaja tidak dicantumkan.

**Navigasi:** PRD §3; economics dan strategi berbasis bukti §4; protocol matrix §5; architecture §6; AI policy §7; threat model §8; implementation §9 dan §17; gates §10 dan §19; operations/docs §11 dan §18; rules §12; open decisions §13; pain points §15; audit plan §16; changelog §22; worklog §23; TODO §24.

## 21. Kredit

Mulky Malikul Dhaher | mulkymalikuldhr@mail.com | Dhaher Labs | dhaher-labs@email.com

## 22. Changelog

- **0.4 — 22 November 2026:** menambahkan template instruksi AI agent bergaya AGENTS.md di dalam §7.4 agar source of truth tetap tunggal; mencakup peran, seleksi/penggunaan Skills, efisiensi konteks/tool, pengujian, bukti, handoff dan larangan tindakan live. Menilai tiga repositori yang diberikan dan sumber sejenis untuk AGENTS.md, Agent Skills, Codex, Clippy dan keamanan smart contract. Tidak ada repository Flash Loan Hunter, Skills, kode, atau kontrol runtime yang dibuat/dijalankan.
- **0.3 — 22 November 2026:** menambahkan hipotesis strategi arbitrase siklik, arbitrase sadar ordering, likuidasi, pemantauan oracle/komposabilitas, eksperimen Solana bersyarat, serta strategi uji invariant/fuzzing. Menambahkan literatur peer-reviewed, preprint/working paper arXiv dan SSRN, serta dokumentasi proyek/vendor dengan status dan keterbatasan terpisah. Tidak ada implementasi, pengujian, verifikasi deployment on-chain, audit, atau transaksi live yang dibuat oleh pembaruan ini.
- **0.2 — 21 November 2026:** melengkapi source of truth dengan pain-point register, rencana audit/assurance, invariant pemeriksaan, Secure SDLC dan hardening CI, strategi fuzz/stateful/formal, dokumentasi serta incident/change control, acceptance criteria berversi, README tertanam, TODO/worklog dan kredit. Menambahkan sumber primer tentang Solidity/ERC-20, CPI Solana, SSDF, Rust/Cargo, CI, fuzzing, incident response, SLSA, MEV, fee dan tata kelola. Status tetap rancangan; tidak ada implementasi, audit atau transaksi live.
- **0.1 — 21 November 2026:** versi dasar blueprint yang merangkum materi percakapan yang terlihat, PRD, economics, protocol matrix, arsitektur, AI boundaries, threat model, fase pengembangan, release gates, operasi dan keputusan terbuka.

## 23. Worklog

| Tanggal | Pekerjaan | Hasil/status |
|---|---|---|
| 2026-11-21 | Meninjau blueprint 0.1 dan konteks sumber yang telah direkam di §1. | Mengidentifikasi bahwa dokumen sudah memuat rencana tingkat tinggi tetapi kurang rincian audit, secure SDLC, bukti terdokumentasi, kriteria yang dapat diuji, pain points, README/changelog/worklog/TODO dan kredit. |
| 2026-11-21 | Riset tambahan pada sumber resmi/primer untuk audit executor, CPI/token semantics, Secure SDLC, Rust/Cargo/CI, fuzz/formal, incident response, MEV, fee, provenance dan kriteria. | Temuan dipisahkan antara fakta sumber dan rekomendasi; tambahan sumber ditautkan pada klaim di §15–19 dan bagian Referensi. |
| 2026-11-21 | Integrasi ke satu dokumen. | Ditambahkan §15–24 dan referensi [35]–[58]. Tidak ada kode yang dibuat/dijalankan, audit implementasi, test, verifikasi deployment on-chain atau transaksi live. |
| 2026-11-22 | Menelaah paper dan dokumentasi per tema: flash-loan attacks, MEV/ordering, arbitrase, likuidasi, oracle, Solana, serta fuzz/invariant testing; membuka sumber primer dan halaman SSRN. | Ditambahkan §4.4–4.5 beserta referensi [59]–[82]. Temuan dibatasi pada klaim sumber; SSRN/preprint dan dokumentasi proyek dibedakan dari paper peer-reviewed. Tidak ada implementasi, test target, verifikasi on-chain, audit, atau transaksi live. |
| 2026-11-22 | Meninjau repo Ponytail, Infinity, anti-slop dan sumber primer sejenis untuk AGENTS.md, Agent Skills, Codex, Clippy dan secure-contract guidance. | Ditambahkan template §7.4 dan ringkasan relevansi §7.5, dengan batas bahwa instruksi/Skills tidak menegakkan izin atau keamanan runtime. Referensi repositori/dokumentasi [83]–[91]. Tidak ada Skills atau repo implementasi yang dibuat. |

## 24. TODO dan keputusan kerja

Status TODO adalah backlog rancangan. Item berlabel **blocked** memerlukan keputusan owner; item **future gate** baru relevan setelah implementasi. Tidak satu pun berarti tindakan live sudah diotorisasi.

### P0 — Wajib sebelum mulai membangun executor

- [ ] **Blocked:** definisikan “Target: A”, pengguna, tujuan produk dan ukuran keberhasilan.
- [ ] **Blocked:** pilih chain EVM dan cluster Solana untuk pilot serta urutan engine; tentukan apakah tujuan akhirnya tetap mendukung keduanya.
- [ ] **Blocked:** pilih satu strategi, protocol/market, aset dan aturan token yang didukung untuk pilot. Verifikasi deployment target dari sumber resmi/on-chain saat pilihan ada.
- [ ] **Blocked:** sebelum memilih strategi pilot, gunakan hipotesis dan batas bukti di §4.4–4.5; tetapkan dataset, biaya yang diukur, kriteria penolakan dan acceptance test spesifik untuk strategi tersebut.
- [ ] **Blocked:** tentukan siapa risk owner, pemilik signer, reviewer independen, approver release dan pihak yang boleh menerima residual risk/waiver.
- [ ] **Blocked:** putuskan sumber fee payer/gas awal dan biaya gagal. “Profit-funded” tidak menyediakan modal untuk transaksi pertama; bila sponsor, relayer atau fee abstraction dipertimbangkan, tetapkan pihak penanggung rugi dan syaratnya.
- [ ] **Blocked:** tetapkan numeraire, minimum net profit, cost buffer, fee/tip cap, slippage, transaction size, budget failed attempts, exposure/daily loss, freshness limit serta stop/kill conditions. Setiap angka harus disetujui owner dan diberi dasar.
- [ ] Definisikan invariant saldo/repayment, dust dan perlakuan rounding/token; ubah menjadi requirement/acceptance test.

### P1 — Wajib sebelum menyatakan pilot lolos validasi

- [ ] Susun ADR untuk chain, venue, language/runtime on-chain, provider RPC/relay, signer/key management, AI provider/data class dan autonomy level.
- [ ] Setelah repository nyata dibuat, turunkan template §7.4 menjadi root `AGENTS.md`; verifikasi loading/precedence per agent yang benar-benar dipilih. Tambahkan Skills modular hanya untuk prosedur berulang yang ditinjau; validasi trigger, versi, isi, referensi dan izin sebelum mengaktifkannya.
- [ ] Buat repository/workspace; pin toolchain/dependency dan terapkan CI least privilege, secret separation, test gates dan release manifest.
- [ ] Turunkan acceptance matrix §19 menjadi test IDs, evidence paths, owner/reviewer dan status aktual; semua kriteria saat ini tetap NOT STARTED.
- [ ] Implementasikan read-only scanner dan simulator terlebih dahulu; tetapkan fixtures/snapshots dan bukti rekonsiliasi, tanpa signer atau submit.
- [ ] Pilih satu adapter pilot; siapkan dokumentasi resmi, deployment registry dan bukti versi/config sebelum test integrasi.
- [ ] Uji callback/account spoofing, repayment, failure costs, stateful sequences, fuzz/replay, simulation freshness serta engine-specific failure recovery.
- [ ] Jalankan threat-model/design review dan audit kesiapan; perbaiki temuan sebelum mempertimbangkan signer atau controlled test deployment.

### P2 — Wajib sebelum staging dan calon live release

- [ ] Siapkan staging/paper/shadow mode, on-call ownership, alert/runbook, incident tabletop, secret revocation, backup/restore, rollback dan postmortem process.
- [ ] Lakukan audit independen terhadap commit/scope yang disebut, catat seluruh temuan, retest dan residual risk; jadwalkan delta review setelah perubahan material.
- [ ] Tentukan approval final untuk funding, signer, risk policy, chain/protocol/token, transaction routing, otonomi dan anggaran; jangan infer dari persetujuan blueprint.
- [ ] Jalankan canary terbatas hanya setelah release gates lulus dan otorisasi eksplisit. Tambah cakupan hanya berdasar hasil terealisasi dan review, bukan self-learning otomatis.

### P3 — Pemeliharaan berkelanjutan setelah implementasi

- [ ] Review deployment/interface evidence saat upgrade, governance change, fee/pause change, token extension atau perubahan runtime.
- [ ] Pantau dependency advisories, toolchain, provider, endpoint, AI policy, build provenance dan secret rotation.
- [ ] Tinjau PnL terealisasi, fee gagal, stale-data, inclusion, latency, simulation drift dan temuan incident; buat change record sebelum mengubah kebijakan.
- [ ] Review TODO, changelog, worklog, acceptance evidence dan dokumentasi pada interval yang kelak ditetapkan owner; tandai item selesai hanya dengan bukti.

## Referensi

[1]: https://aave.com/docs/aave-v3/guides/flash-loans "Aave V3 Flash Loans — Aave Docs"
[2]: https://docs-v2.balancer.fi/reference/contracts/flash-loans.html "Flash Loans — Balancer Docs"
[3]: https://github.com/balancer/balancer-v2-monorepo/blob/master/pkg/interfaces/contracts/vault/IFlashLoanRecipient.sol "IFlashLoanRecipient.sol — Balancer V2"
[4]: https://github.com/balancer/balancer-v2-monorepo/blob/master/pkg/vault/contracts/FlashLoans.sol "FlashLoans.sol — Balancer V2"
[5]: https://docs.uniswap.org/contracts/v2/guides/smart-contract-integration/using-flash-swaps "Implementing Flash Swaps on Uniswap V2"
[6]: https://github.com/Uniswap/v2-core/blob/master/contracts/UniswapV2Pair.sol "Uniswap V2 Pair Contract"
[7]: https://github.com/Uniswap/v3-core/blob/main/contracts/UniswapV3Pool.sol "Uniswap V3 Pool Contract"
[8]: https://github.com/Uniswap/v3-core/blob/main/contracts/interfaces/callback/IUniswapV3FlashCallback.sol "IUniswapV3FlashCallback Interface"
[9]: https://kamino.com/docs/build/tutorials/borrow/flash-loans "Flash Loans — Kamino Docs"
[10]: https://github.com/kamino-finance/klend "kamino-finance/klend — GitHub"
[11]: https://github.com/solendprotocol/public/blob/master/solend-sdk/src/instructions/flashBorrowReserveLiquidity.ts "flashBorrowReserveLiquidity.ts — Solend SDK"
[12]: https://github.com/solana-labs/solana-program-library/blob/master/token-lending/program/src/processor.rs "processor.rs — Solana Program Library Token Lending"
[13]: https://solana.com/docs/core/transactions "Transactions — Solana Documentation"
[14]: https://solana.com/docs/core/fees "Fees — Solana Documentation"
[15]: https://solana.com/docs/payments/send-payments/payment-processing/fee-abstraction "Fee Abstraction — Solana Documentation"
[16]: https://eips.ethereum.org/EIPS/eip-1559 "EIP-1559: Fee market change for ETH 1.0 chain"
[17]: https://eips.ethereum.org/EIPS/eip-140 "EIP-140: REVERT instruction"
[18]: https://docs.flashbots.net/flashbots-auction/advanced/understanding-bundles "Understanding Bundles — Flashbots Docs"
[19]: https://ethereum.org/en/developers/docs/mev/ "Maximal Extractable Value (MEV) — Ethereum.org"
[20]: https://docs.rs/alloy-provider/latest/alloy_provider/ "Crate alloy_provider — Rust Documentation"
[21]: https://github.com/alloy-rs/alloy "Alloy — Rust Ethereum Toolkit"
[22]: https://solana.com/docs/clients/official/rust "Rust SDK for Solana"
[23]: https://www.anchor-lang.com/docs/quickstart/local "Local Development — Anchor"
[24]: https://www.anchor-lang.com/docs/testing "Testing — Anchor"
[25]: https://www.getfoundry.sh/anvil "Anvil — Foundry"
[26]: https://docs.rs/alloy-signer/latest/alloy_signer/trait.Signer.html "Trait Signer — alloy_signer"
[27]: https://solana.com/docs/core/transactions/signing-in-production "Signing in Production — Solana Documentation"
[28]: https://developers.openai.com/api/reference/python "OpenAI Python API Library"
[29]: https://genai.owasp.org/llmrisk/llm062025-excessive-agency/ "LLM06:2025 Excessive Agency — OWASP GenAI Security Project"
[30]: https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html "Server-Side Request Forgery Prevention Cheat Sheet — OWASP"
[31]: https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html "Secrets Management Cheat Sheet — OWASP"
[32]: https://opentelemetry.io/docs/ "Documentation — OpenTelemetry"
[33]: https://nvlpubs.nist.gov/nistpubs/ai/NIST.AI.600-1.pdf "Artificial Intelligence Risk Management Framework: Generative Artificial Intelligence Profile — NIST"
[34]: https://chatgpt.com/share/6b01c1a2-72e0-83ec-8fbb-1377ed5df770?ogimg=plain "Percakapan ChatGPT yang dibagikan: Flash Loan Hunter"
[35]: https://docs.soliditylang.org/en/latest/security-considerations.html "Security Considerations — Solidity Documentation"
[36]: https://solana.com/docs/core/cpi/cpi-execution "CPI Execution and Privileges — Solana Documentation"
[37]: https://github.com/solana-foundation/solana-dev-skill/blob/main/skills/solana-dev/references/security.md "Solana Security Checklist (Program + Client) — Solana Foundation"
[38]: https://eips.ethereum.org/EIPS/eip-20 "ERC-20: Token Standard — Ethereum Improvement Proposals"
[39]: https://learn.openzeppelin.com/security-audits/readiness-guide "A Comprehensive Smart Contract Audit Readiness Guide — OpenZeppelin"
[40]: https://csrc.nist.gov/pubs/sp/800/218/final "NIST SP 800-218: Secure Software Development Framework (SSDF) Version 1.1"
[41]: https://doc.rust-lang.org/cargo/commands/cargo-build.html "cargo build — The Cargo Book"
[42]: https://github.com/rustsec/rustsec/blob/main/cargo-audit/README.md "RustSec: cargo-audit README"
[43]: https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions "Security hardening for GitHub Actions — GitHub Docs"
[44]: https://www.getfoundry.sh/guides/invariant-testing "Invariant Testing — Foundry"
[45]: https://docs.soliditylang.org/en/latest/smtchecker.html "SMTChecker and Formal Verification — Solidity Documentation"
[46]: https://www.anchor-lang.com/docs/testing/fuzzing "Fuzzing — Anchor Documentation"
[47]: https://www.anchor-lang.com/docs/testing/mollusk "Mollusk — Anchor Documentation"
[48]: https://csrc.nist.gov/pubs/sp/800/61/r3/final "SP 800-61 Rev. 3, Incident Response Recommendations and Considerations for Cybersecurity Risk Management — NIST"
[49]: https://sre.google/workbook/postmortem-analysis/ "Results of Postmortem Analysis — Google SRE Workbook"
[50]: https://slsa.dev/spec/v1.2/ "SLSA Specification, Version 1.2"
[51]: https://csrc.nist.gov/pubs/sp/800/128/upd1/final "NIST SP 800-128, Guide for Security-Focused Configuration Management of Information Systems"
[52]: https://www.cisa.gov/securebydesign "Secure by Design — CISA"
[53]: https://ethereum.org/developers/docs/mev/ "Maximal Extractable Value (MEV) — Ethereum.org"
[54]: https://docs.flashbots.net/flashbots-protect/overview "MEV Protection Overview — Flashbots Docs"
[55]: https://solana.com/docs/core/fees/fee-structure "Fee Structure — Solana Documentation"
[56]: https://solana.com/docs/core/fees/compute-budget "Compute Budget — Solana Documentation"
[57]: https://asvs.owasp.org/ "OWASP Application Security Verification Standard (ASVS), Version 5.0.0"
[58]: https://nvlpubs.nist.gov/nistpubs/CSWP/NIST.CSWP.29.pdf "The NIST Cybersecurity Framework (CSF) 2.0 — NIST CSWP 29"
[59]: https://link.springer.com/chapter/10.1007/978-3-662-64322-8_1 "Attacking the DeFi Ecosystem with Flash Loans for Fun and Profit — Springer, FC 2021"
[60]: https://dl.acm.org/doi/abs/10.1145/3457977.3460301 "Towards A First Step to Understand Flash Loan and Its Applications in DeFi Ecosystem — ACM SBC ’21"
[61]: https://arxiv.org/html/2206.10708v3 "FlashSyn: Flash Loan Attack Synthesis via Counter Example Driven Approximation — arXiv / ICSE ’24"
[62]: https://ieeexplore.ieee.org/document/9152675 "Flash Boys 2.0: Frontrunning in Decentralized Exchanges, Miner Extractable Value, and Consensus Instability — IEEE S&P 2020"
[63]: https://www.usenix.org/conference/usenixsecurity23/presentation/mclaughlin "A Large Scale Study of the Ethereum Arbitrage Ecosystem — USENIX Security 23"
[64]: https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.AFT.2025.26 "Measuring CEX-DEX Extracted Value and Searcher Profitability: The Darkest of the MEV Dark Forest — AFT 2025"
[65]: https://arxiv.org/abs/2407.07474 "Searcher Competition in Block Building — arXiv:2407.07474"
[66]: https://papers.ssrn.com/sol3/Delivery.cfm?abstractid=4382292 "Battle of the Bots: Flash Loans, Miner Extractable Value and Efficient Settlement — SSRN Working Paper, 2023"
[67]: https://papers.ssrn.com/sol3/papers.cfm?abstract_id=6079846 "Limits to Arbitrage in Decentralized Finance — SSRN Working Paper, 2026"
[68]: https://dl.acm.org/doi/fullHtml/10.1145/3487553.3524201 "Cyclic Arbitrage in Decentralized Exchanges — WWW ’22 Companion"
[69]: https://doi.org/10.1007/978-3-031-78676-1_11 "The Power of Default: Measuring the Effect of Slippage Tolerance in Decentralized Exchanges — FC 2024 proceedings"
[70]: https://arxiv.org/abs/2507.08302 "Arbitrage on Decentralized Exchanges — arXiv:2507.08302"
[71]: https://dl.acm.org/doi/10.1145/3487552.3487811 "An empirical study of DeFi liquidations: incentives, risks, and instabilities — ACM IMC ’21"
[72]: https://doi.org/10.1787/0524faaf-en "DeFi liquidations: Volatility and liquidity — OECD Working Paper No. 48"
[73]: https://aave.com/docs/aave-v4/positions/liquidations "Aave V4 Liquidations — Aave Documentation"
[74]: https://doi.org/10.3390/e25010060 "Oracles in Decentralized Finance: Attack Costs, Profits and Mitigation Measures — Entropy 25(1), 60"
[75]: https://eprint.iacr.org/2022/445 "TWAP Oracle Attacks: Easier Done than Said? — IACR ePrint 2022/445 / IEEE ICBC 2022"
[76]: https://ieeexplore.ieee.org/document/10179435/ "SoK: Decentralized Finance (DeFi) Attacks — IEEE S&P 2023"
[77]: https://developers.uniswap.org/docs/protocols/v3/concepts/price-oracles "Price Oracles — Uniswap v3 Documentation"
[78]: https://solana.com/docs/core/transactions "Transactions — Solana Documentation"
[79]: https://solana.com/docs/core/fees "Fees — Solana Documentation"
[80]: https://docs.jito.wtf/lowlatencytxnsend/ "Low Latency Transaction Send — Jito Documentation"
[81]: https://book.getfoundry.sh/forge/invariant-testing "Invariant Testing — Foundry Book"
[82]: https://ethereum.org/developers/tools/echidna/ "Echidna — Ethereum.org Developer Tools"
[83]: https://github.com/DietrichGebert/ponytail "Ponytail — AI coding-agent workflow and skills example"
[84]: https://github.com/hydro-project/infinity "Infinity — Rust agent runtime and tool protocol"
[85]: https://github.com/miqdadbadjuber/anti-slop "anti-slop — AI coding-agent rules and skills"
[86]: https://agents.md/ "AGENTS.md — open format for coding-agent repository instructions"
[87]: https://agentskills.io/specification "Agent Skills Specification"
[88]: https://agentskills.io/skill-creation/best-practices "Agent Skills — Best Practices for Skill Creation"
[89]: https://developers.openai.com/codex/guides/agents-md "OpenAI Codex — Custom instructions with AGENTS.md"
[90]: https://doc.rust-lang.org/clippy/ "Clippy — Rust Documentation"
[91]: https://github.com/crytic/building-secure-contracts "Building Secure Contracts — Trail of Bits"
[92]: https://papers.ssrn.com/sol3/papers.cfm?abstract_id=4116909 "DeFi Flash Loans: What 'Atomicity' Makes Possible — Why Does This Innovation Not Already Exist in Traditional Finance? — Brad Chandler, Patrick Stiles & Jared Blinken, SSRN working paper, posted 31 May 2022 (6 pp.)"
[93]: https://papers.ssrn.com/sol3/papers.cfm?abstract_id=5932835 "How Does Relaxing Capital Constraints Affect Market Liquidity? Evidence from Flash Loans — Simeng Li, SSRN working paper, posted 18 Dec 2025, revised 31 May 2026 (46 pp.)"
