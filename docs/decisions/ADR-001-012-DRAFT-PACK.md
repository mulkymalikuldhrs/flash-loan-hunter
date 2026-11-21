# ADR-001..012 — Paket Keputusan Terbuka (DRAFT, status: proposed)

**Per template:** `FLASH-LOAN-HUNTER-BLUEPRINT.md` v0.4 §12.1. **Semua status `proposed`** — belum keputusan. Rekomendasi bertanda [USULAN] dan boleh ditolak owner. Owner = Mulky Malikul Dhaher (kredit §21). Tidak ada task implementasi yang bergantung pada ADR berdampak dana/jaringan/kewenangan boleh dimulai sebelum status berubah (gate I-0, §17.1).

Format isian per ADR:
`ID / Tanggal / Status / Keputusan / Konteks dan bukti / Alternatif / Dampak ekonomi-keamanan / Pemilik persetujuan / Syarat pengujian / Rencana rollback / Referensi`

Tanggal semua: 2026-11-22. Pemilik persetujuan semua: **OWNER**.

---

## ADR-001 — Definisi "Target: A" dan ukuran keberhasilan
- **Status:** proposed
- **Keputusan (USULAN):** Target A = pilot terverifikasi read-only: scanner + simulator yang menghasilkan kandidat + alasan audit reproducible pada satu chain/venue. Ukuran keberhasilan: AC-DATA-01/AC-TEST-01 lulus, rejection reasons reproducible (gate I-2). Definisi lanjutan (profitabilitas live) ditunda sampai I-5 data nyata.
- **Konteks/bukti:** §13.1 ("Target: A" tidak dijelaskan di sumber); §14 rekomendasi rilis awal; §3.1 pernyataan nilai teruji.
- **Alternatif:** Target A = eksekusi live berbatas (ditolak draf ini — melanggar gate I-0/§10 tanpa pendanaan).
- **Dampak:** tanpa keputusan ini seluruh ukuran keberhasilan ambigu (P0-1 Blocked §24).
- **Syarat pengujian:** matriks acceptance FLH-04 memetakan ukuran keberhasilan ke test-ID.
- **Rollback:** status ADR → superseded; ukuran keberhasilan baru ditulis sebelum lanjut.
- **Referensi:** §13.1, §14, §3.1, §19.

## ADR-002 — Chain EVM + cluster Solana pilot pertama
- **Status:** proposed
- **Keputusan (USULAN):** EVM pilot pada satu L2 (kandidat: Base atau Arbitrum One — alasan: biaya kegagalan revert lebih rendah daripada mainnet, likuiditas besar; ANGKA biaya TIDAK diasumsikan). Solana: mainnet-beta sebagai engine kedua I-4, pilot instruksional pada fixture/lokal validator dulu. Urutan engine: EVM dulu.
- **Konteks/bukti:** §13.2 ("Both" tidak menjawab deployment mana); §2.2.7 (angka biaya ringkasan = contoh lama, bukan asumsi); §6.2 dua engine independen.
- **Alternatif:** mainnet Ethereum dulu (gas kegagalan mahal); Solana dulu (ekosistem Kamino/Solend belum terverifikasi live, §5).
- **Dampak:** menentukan registry, adapter, cost model; TIDAK mengaktifkan apa pun tanpa verifikasi deployment (R4).
- **Syarat pengujian:** verifikasi alamat deployment on-chain sebelum adapter aktif (§12.3).
- **Rollback:** venue unverified → otomatis nonaktif (§18.3 runbook protocol upgrade).
- **Referensi:** §13.2, §5, §6.2, §17.1 I-3/I-4.

## ADR-003 — Venue/market/token & strategi pilot pertama
- **Status:** proposed
- **Keputusan (USULAN):** Strategi pilot = arbitrase siklik 2-leg pada SATU venue flash-loan (kandidat: Aave V3 `flashLoanSimple()` — jalur satu aset paling terdokumentasi, callback `executeOperation`) pada SATU pair stabilitas-tinggi dari allowlist owner. MVP strategi = arbitrase SAJA (likuidasi/rebalancing = modul terpisah, §4.4).
- **Konteks/bukti:** §13.3; §5 matriks (Aave V3 mekanisme terdokumentasi, deployment belum diverifikasi); §4.4.1 (arbitrase siklik = kandidat riset, bukan strategi terbukti); §24 P0-3 Blocked.
- **Alternatif:** Balancer V2 (repayment eksplisit, fee dinamis); Uniswap V2 flash swap (fee efektif ≠ 0.3%, §5).
- **Dampak:** adapter pilot pertama; semua venue lain tetap `unsupported` sampai I-3 berikutnya.
- **Syarat pengujian:** acceptance test adapter pilot per §17.1 I-3 gate (callback, repayment, fee rounding, caller validation, revert path).
- **Rollback:** adapter → nonaktif; venue unverified.
- **Referensi:** §13.3, §5, §4.4, §17.1 I-3.

## ADR-004 — Sumber dana fee payer / gas awal & biaya gagal
- **Status:** proposed
- **Keputusan (USULAN):** Owner mendanai fee payer wallet dengan budget eksplisit kecil yang ditetapkan sendiri (TIDAK diisi agen). Model "profit-funded" = replenishment saja (§4.2). Transaksi gagal dibayar dari budget yang sama dengan hard cap harian. Tanpa keputusan ini: sistem tetap read-only.
- **Konteks/bukti:** §13.4; §4.2 (zero gas awal bukan syarat layak; relayer/sponsor memindahkan bukan menghapus biaya); P-12; §24 P0-6 Blocked.
- **Alternatif:** sponsor/relayer eksternal (butuh penanggung rugi jelas, §8.1); hibah.
- **Dampak:** tanpa ini tidak ada signing/submission staging (I-5 blocked).
- **Syarat pengujian:** budget kegagalan diuji di ledger (AC-ECON-02); kill switch pada cap.
- **Rollback:** pause submission; replenishment dihentikan; dana ditarik.
- **Referensi:** §4.2, §13.4, §8.1, P-12.

## ADR-005 — Bahasa/runtime komponen on-chain
- **Status:** proposed
- **Keputusan (USULAN):** Off-chain = Rust (sudah disepakati sumber). On-chain receiver EVM = Solidity (toolchain Rust-to-EVM belum dibuktikan kompatibel untuk callback executor; blueprint §6.4 eksplisit memperingatkan hal ini). Solana pilot: tanpa program kustom baru — pakai protokol existing (hanya jika lolos verifikasi §5); keputusan program kustom Solana ditunda.
- **Konteks/bukti:** §13.5; §6.4 ("Keputusan apakah kode on-chain memakai Solidity atau toolchain Rust... belum dibuat; hindari menunda pemeriksaan ini").
- **Alternatif:** Toolchain Rust on-chain (butuh bukti kompatibilitas per target).
- **Dampak:** kontrak receiver Solidity = artefak audit terpisah (§16).
- **Syarat pengujian:** kontrak diuji di fork/lokal (§17.3) sebelum apa pun.
- **Rollback:** contract versioning; adapter menolak code hash tak dikenal (§8 tabel).
- **Referensi:** §13.5, §6.4, §17.3.

## ADR-006 — Pemilik signer & key management
- **Status:** proposed
- **Keputusan (USULAN):** Owner = pemilik risiko dan pemilik signer tunggal. Dev/testnet: key terenkripsi di luar repo, TIDAK pernah di commit/log/prompt; produksi: KMS/managed service bila tersedia (keputusan lanjutan saat mendekati I-5). Key dev TIDAK BISA menandatangani mainnet (§8.1).
- **Konteks/bukti:** §13.6; §8.1 prinsip signer; FR-08; AGENTS.md batas key.
- **Alternatif:** multisig/delayed signer (lebih aman, lebih kompleks; bisa jadi upgrade).
- **Dampak:** tanpa keputusan ini tidak ada signing-interface yang bisa di-wire ke backend nyata.
- **Syarat pengujian:** AC-SEC-01 adversarial; pemisahan env dev/prod diuji.
- **Rollback:** rotate/revoke key (runbook §11.2 signer incident).
- **Referensi:** §13.6, §8.1, FR-08.

## ADR-007 — Angka ambang risiko & ekonomi
- **Status:** proposed — **angka harus diisi OWNER, agen tidak menebak (§13.7 eksplisit)**
- **Keputusan (USULAN struktur saja):** template daftar: numeraire; min_net_profit; slippage maks; fee/tip cap; budget gagal; exposure harian; freshness limit; kondisi kill/pause. Default sistem sampai ADR accepted: SEMUA DISABLED (fail-closed).
- **Konteks/bukti:** §13.7; §19 catatan penutup ("Ambang numerik... tidak boleh ditebak"); §24 P0-7 Blocked.
- **Dampak:** tanpa angka, risk-policy crate berjalan dalam mode reject-all.
- **Syarat pengujian:** vector test AC-ECON-01 dengan angka owner.
- **Rollback:** revert ke disabled; change record §18.2.
- **Referensi:** §13.7, §19, §4.1.

## ADR-008 — Provider RPC/relay tepercaya
- **Status:** proposed
- **Keputusan (USULAN):** Owner menyediakan daftar endpoint (2 provider per chain: primary+fallback) + kebijakan retensi. Sistem menyimpan hanya origin di allowlist registry; tidak ada endpoint lain (R5, §7.2 pola yang sama untuk RPC).
- **Konteks/bukti:** §13.8; FR-02; P-07 (provider disagreement → reject).
- **Alternatif:** self-host node (biaya tinggi, di luar "free").
- **Dampak:** ingestion live tetap blocked sampai daftar ada; fixture/replay tetap jalan.
- **Syarat pengujian:** freshness + cross-check provider diuji (AC-DATA-01).
- **Rollback:** provider dihapus dari allowlist; fallback.
- **Referensi:** §13.8, FR-02, P-07.

## ADR-009 — Provider AI kustom/OpenAI-compatible
- **Status:** proposed
- **Keputusan (USULAN):** Owner menyediakan base URL + model + kelas data per provider. Skema profil siap (FLH-12) dengan default `tools_enabled:false, can_sign:false, can_submit_transactions:false`; semua profil DISABLED sampai uji kompatibilitas lulus (FR-11).
- **Konteks/bukti:** §13.9; §7.2 aturan wajib (SSRF guard, secret ref, klasifikasi data); §7.1 L0-L2.
- **Alternatif:** tanpa AI plane di MVP (advisory kosong).
- **Dampak:** data outbound dibatasi public-docs + metadata simulasi tereduksi default.
- **Syarat pengujian:** compatibility harness per FR-11; AC-AI-01.
- **Rollback:** nonaktifkan profil (runbook §11.2 AI provider).
- **Referensi:** §13.9, §7.1, §7.2, FR-11.

## ADR-010 — Definisi "fully autonomous"
- **Status:** proposed
- **Keputusan (USULAN):** Opsi pertama per §13.10: otonomi = eksekusi route yang sudah disetujui DALAM hard limits, setelah semua gate lulus (L3 §7.1). AI tidak pernah mengubah strategi/policy/allowlist (L4 dilarang). Promosi otomatis limit TIDAK ADA (§9 fase 5).
- **Konteks/bukti:** §13.10; §7.1 tabel otonomi; OWASP excessive agency [29]; §7.3 no online self-modification.
- **Dampak:** kill switch + rate limit wajib sebelum L3 dipertimbangkan.
- **Syarat pengujian:** AC-OPS-01 tabletop.
- **Rollback:** turun ke L2/pause.
- **Referensi:** §13.10, §7.1, §7.3.

## ADR-011 — Definisi "strictly free infrastructure"
- **Status:** proposed
- **Keputusan (USULAN):** Free tier hanya untuk dev/riset offline (fixture, lokal validator); produksi mengasumsikan biaya berulang minimal (RPC, relay, AI, hosting, observability) yang didanai per ADR-004. Tidak ada klaim "gratis total".
- **Konteks/bukti:** §13.11; §4.2 penutup (free tier bukan infra produksi berjaminan); P-12.
- **Dampak:** pengeluaran minimal harus masuk model biaya §4.1 (biaya operasional).
- **Syarat pengujian:** cost model mencantumkan biaya operasional.
- **Rollback:** kembali ke mode offline.
- **Referensi:** §13.11, §4.1, §4.2, P-12.

## ADR-012 — Prosedur verifikasi deployment/aktifasi venue
- **Status:** proposed
- **Keputusan (USULAN):** Aktifasi venue hanya via evidence register §18.1: chain/cluster ID, alamat resmi + sumber, code hash/program ID, ABI/IDL versi, block/slot + waktu verifikasi, verifier; status naik `unsupported → documented → verified-onchain → staging-tested → production-approved`; re-check terjadwal + terpicu perubahan material (§8 tabel upgrade/governance).
- **Konteks/bukti:** §13.12; §12.3; §18.1 field register; P-06.
- **Dampak:** Kamino/Solend/Jupiter-Lend/Marginfi tetap nonaktif sampai bukti primer masing-masing terpenuhi (§5).
- **Syarat pengujian:** registry menolak entri tanpa bukti; regression saat upgrade.
- **Rollback:** status diturunkan otomatis saat mismatch.
- **Referensi:** §13.12, §12.3, §18.1, P-06.

---

## Cara mengisi (untuk owner)

Untuk tiap ADR: tulis `accepted/rejected` + catatan. Untuk ADR-004/007/008/009: isi angka/daftar yang diminta. Setelah ADR berdampak dana/jaringan/kewenangan accepted → gerbang I-0 terbuka untuk item terkait; item lain tetap mengikuti gate §17.1.
