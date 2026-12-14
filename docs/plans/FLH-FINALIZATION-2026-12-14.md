# Finalisasi & Audit Shipping — 2026-12-14

Dokumen ini mencatat rencana yang dieksekusi sesi 2026-12-14 (CLI, skills,
UI/settings, launcher, push) dan hasil audit kesiapan. Verdict di bawah
berdasarkan bukti run sesi ini, bukan klaim dokumen lama.

## Rencana → eksekusi

| # | Rencana | Status | Bukti |
|---|---|---|---|
| 1 | CLI terpadu mudah dipanggil | SELESAI (launcher) | `flh.ps1`/`flh.sh` perintah: status, build, test, release, gate, clippy, fmt, bridge, scanner, preflight, paper, ui, uidump. CLI biner yang ada: `flh-executor` (`--preflight`, `--preflight-intent`, `--live` gated), `flh-scanner`, `flh-ui --dump`. |
| 2 | Bisa dipanggil AI agent sebagai skills + `SKILLS.md` | SELESAI | `SKILLS.md` (indeks) + `.opencode/skills/flh-operator/SKILL.md` (skill terdaftar lokal: trigger, batas keras, workflow verifikasi). Skill eksternal yang tidak terdaftar sesi ini tidak diklaim. |
| 3 | Fitur setting di UI + tata letak/desain UI full-Rust | SELESAI (paper) | Layout saat ini di `docs/plans/UI-LAYOUT-DESIGN.md`. Settings: field `risk.max_drawdown_bps` terikat config (validasi 1..=10000, Terapkan+Save lewat editor yang sama); panel risk menampilkan max_gas/drawdown/freshness. Test UI 3/3 (workspace terpisah). |
| 4 | Executable launcher command all-in-one | SELESAI | `flh.ps1 paper` dan `./flh.sh paper` keduanya terverifikasi: 2 kandidat `LIVE PLAN`, ledger 4 baris, exit 0, tanpa network/sign. |
| 5 | Rencanakan yang kurang semuanya | SELESAI (dokumen ini) | Tabel kekurangan di bawah; item BLOCKED-OWNER tidak diisi karangan. |
| 6 | Eksekusi + finalisasi dokumentasi | SELESAI | Gate penuh di bawah; README/EVIDENCE/MASTER/CHANGELOG sinkron 351→352→353 sesuai hitungan run terakhir (lihat Verifikasi). |
| 7 | Push remotes + review + audit shipping-ready | SEBAGIAN | Review+commit+push GitLab OK; GitHub 403; Codeberg divergen — lihat Hasil Push. Audit shipping: NO-GO live/profit. |

## Kekurangan yang tersisa (semua BLOCKED-OWNER kecuali dinyatakan lain)
1. **H-02 data/PnL**: sumber `realized_deltas`/`fees_paid` (transfer-log/trace/balance) + kebijakan numeraire multi-aset — keputusan pemilik.
2. **H-04 full**: registry venue/token riil, oracle, ABI per-venue, nilai slippage terhadap state, single vs multi-route — keputusan+data pemilik.
3. **Equity sumber untuk drawdown**: enforcement nilai drawdown butuh saldo/equity aktual (bridge belum punya metode balance; whitelist tidak diperluas diam-diam).
4. **Preflight nilai riil**: 15 dari 16 cek gagal tanpa config pemilik (limit, approval, signer pin, RPC allowlist, kill control, enable). READY hanya tercapai dengan fixture paper.
5. **Signer/RPC/pendanaan**: proses signer terpisah + endpoint allowlist + dana gas dioperasikan pemilik; agen tidak memegang key.
6. **Codeberg divergen**: SELESAI via merge manual terverifikasi (lihat Hasil Push); tidak ada force-push.
7. **GitHub 403**: kredensial push yang tersedia ditolak untuk repo `mulkymalikuldhrs/flash-loan-hunter` — pemilik perlu memperbaiki token/izin repo.
8. Sisa teknis minor (offline, belum dikerjakan): wiring journal sebagai store kedua (keputusan arsitektur), golden-vector TX dari spek EIP-1559, timeout thread vs lock multi-proses penuh, pin versi node CI.

## Audit shipping-ready
- Gate offline: `cargo test --offline --locked` dev+release hijau,
  clippy `-D warnings` bersih, fmt bersih, bridge 11/11, UI 3/3,
  executor default exit 2, paper end-to-end (2 kandidat) tanpa sign.
- Keamanan: scan diff ter-stage bersih dari secret (satu-satunya hit
  adalah string fixture test telemetry); tidak ada file `.env`/kredensial
  yang ter-stage; tidak ada jaringan dari crate Rust.
- **Verdict: GO untuk paper/offline. NO-GO untuk shipping candidate,
  NO-GO untuk live/testnet, NO-GO untuk profit-ready** sampai item
  BLOCKED-OWNER di atas terpenuhi dan direview ulang. Alasan utama:
  adapter venue masih `Unsupported`, data harga/PnL riil tidak ada,
  preflight nilai-riil kosong, dan tidak ada bukti deployment on-chain.

## Hasil push (2026-12-14)
- `origin` (GitLab): **OK** — `main` = commit finalisasi sesi ini
  (`bf94f5c` saat dokumen ini ditulis; dokumen ini menyusul sebagai
  commit berikutnya). Terverifikasi via `git ls-remote origin main`.
- `github`: **403 Permission denied** untuk `mulkymalikuldhrs/flash-loan-hunter`
  dengan kredensial yang tersedia di mesin ini. Tidak dicoba paksa; tidak
  ada kredensial yang dibaca untuk memperbaikinya.
- `codeberg`: **OK setelah merge manual** — commit sync Codeberg
  (`2f09252`, `769fdf1`) adalah salinan lineage GitLab yang lebih lama;
  konflik add/add diselesaikan mempertahankan versi lokal (terbukti
  superset: diff tree pasca-resolusi kosong vs pra-merge), lalu merge
  commit `7bf0949` di-push ke Codeberg (dan GitLab). Tanpa force-push.
  Kedua remote terverifikasi `ls-remote` = `7bf0949` (sebelum commit
  dokumen ini).
