AUDIT REPORT — flash-loan-hunter
================================

Repo      : https://gitlab.com/mulkymalikuldhr/flash-loan-hunter
Mirror    : https://github.com/mulkymalikuldhrs/flash-loan-hunter (README-only)
Commit    : 1cf825a4b5193842a2e2d48768a07331e42ee750 (main)
Tanggal   : 2026-12-13
Cakupan   : seluruh repo, bukan hanya README: 91 file, ~12.724 baris Rust,
            22 package workspace (19 crate + crates/live + scanner + executor),
            tools/flh-bridge (Node), docs, CI, histori git.
Lingkup   : audit statik + dinamik di clone bersih. Tidak ada key, dana live,
            atau jaringan mainnet yang digunakan. Bridge diuji dengan fake
            RPC/signer lokal.

**Catatan pasca-audit (2026-12-13):** M-01 (`SIGNER_CMD` split whitespace / path ber-spasi) ditutup setelah parser argumen bertanda kutip dan test path ber-spasi + fail-closed kutip tidak konsisten; bridge 5/5 (`CR-FLH-20261213-02`). H-01 (kill switch start-only) ditutup dengan runtime re-read, fail-closed reload, 2 unit test, dan dynamic plan→stop (`CR-FLH-20261213-03`); total 292/22 (baseline 270/22). Temuan lain H-02..H-06/M-02..M-12 tetap terbuka/sebagian; laporan ini adalah snapshot audit awal.

CATATAN: GitHub hanya berisi README.md (1 commit, ~11,7 KB). Kode dan bukti audit ada di GitLab. README di keduanya berbeda dari isi tree.


1. VERDICT
----------

Build gates: PASS.
Live readiness: FAIL / BLOCKED. Proyek ini layak dibaca sebagai prototype
fail-closed yang ketat, tetapi siap percobaan live submission dengan
FLH_DRY_RUN=0 hanya setelah temuan HIGH di bawah diperbaiki dan diuji ulang.

Skor kesehatan gabungan (formula audit 8 dimensi): 6,5/10 — Fair.
Skor itu bukan izin live; kesiapan live dinilai terpisah dan gagal karena
ketiadaan kill switch reaktif, rekonsiliasi/Pnl riil, idempotency, dan
verifikasi ulang independen.

Alasan utama:
- Default aman: executor exit 2 tanpa config+enable; scanner reject-all;
  tidak ada key/unsafe di repo; build offline bersih; 270 test dev & release.
- Tetapi jalur live yang ada belum memenuhi FR-09/FR-13/AC-SEC-01:
  kill switch hanya dibaca saat start, loss tidak dihitung untuk kerugian
  riil/tx yang berhasil tetapi merugikan, NoReceipt kehilangan hash tx,
  idempotency guard tidak dipakai, dan executor memakai intent tanpa
  verifikasi ulang terhadap registry/chain/token/slippage.
- Dokumentasi (README, CHANGELOG, EVIDENCE) mengklaim kontrol yang belum
  terhubung dan menyajikan angka/status yang sudah tidak berlaku (207/232/
  270, 21/22 paket, "not live" padahal ada jalur live gated).


2. REPRODUKSI EVIDENSI
----------------------

Perintah dijalankan di clone bersih, toolchain rustc/cargo 1.100.1:

  cargo clean
  cargo build --offline --locked                 OK
  cargo test --offline --locked                  270 passed, 0 failed
  cargo test --release --offline --locked         270 passed, 0 failed
  cargo clippy --offline --locked --all-targets -- -D warnings   clean
  cargo fmt --all -- --check                     clean
  cargo run --offline --locked -p flh-executor    exit 2
      -> EXECUTOR REFUSED: disabled-by-default
  cargo tree / grep '^source' Cargo.lock          0 external dependency
  node --test tools/flh-bridge/test/bridge.test.mjs  3 pass, 1 fail

Preflight demo (config native limit 6 desimal, intent native_decimals=18):

  FLH_EXECUTOR_CONFIG=... FLH_EXECUTOR_ENABLE=1 \
  FLH_KILL_SWITCH=... cargo run -p flh-executor -- --preflight
  -> 14/14 PASS, exit 0, "PREFLIGHT RESULT: READY"

Live dry-run dengan config yang sama:

  ... cargo run -p flh-executor -- --live
  -> LIVE REJECT cand-1: native_decimals,daily_loss_limit
  -> exit 0

Live dry-run dengan config native limit 18 desimal dan fake bridge:

  -> LIVE PLAN cand-1: hash=0x41df97ea... max_cost=500000000000000
  -> exit 0

Bukti ini menunjukkan preflight tidak memvalidasi desimal native/asset dan
masih bilang READY, sedangkan live menolak semua intent yang desimalnya
tidak cocok. Config contoh di config.rs (garis 204-216) memakai :6 untuk
limit yang seharusnya native/wei, sehingga kalau disalin langsung live
akan reject.

Bridge test gagal karena SIGNER_CMD di-split per whitespace dan path Node
di mesin ini berisi spasi: C:\Program Files\nodejs\node.exe. Dengan
"node" (tanpa spasi) test signer lolos. Ini bug portability/arg quoting
di bridge.mjs, bukan kegagalan kriptografi.

Catatan: temuan di atas hanya berbahaya bila operator mengaktifkan
--live + FLH_DRY_RUN=0. Default saat ini tetap menolak.


3. SKOR HEALTH (8 DIMENSI)
-------------------------

Dimensi           Skor   Catatan
Security          5/10   Default aman, tanpa key/unsafe; tapi trust boundary,
                        kill switch, rekonsiliasi, idempotency, allowlist
                        belum lengkap.
Code Quality      7/10   Build/clippy/fmt/test bersih; ada kontrol yang
                        tidak terhubung, dead code, celah test.
Architecture      6/10   Batas crate jelas; live bypass broadcaster dan
                        reconciliation; keputusan utama di executor/intent.
Dependencies     10/10   0 dependency eksternal; Cargo.lock hanya package
                        workspace; build offline.
Performance       8/10   Tidak di-benchmark; zero-dep dan path sederhana.
                        Tidak ada bukti bottleneck; bukan fokus audit.
Infra/DevOps      6/10   CI ada, tetapi count/konten usang, tanpa e2e
                        bridge, toolchain "stable" bukan pin eksak.
Documentation     3/10   README/CHANGELOG/EVIDENCE usang/overclaim; status
                        "not live" dan angka 207/232 tidak sesuai tree.
Mesh analytics    N/A    Tidak ada .rune/metrics; bukan proyek skill mesh.

Weighted:
0,25*5 + 0,20*7 + 0,15*6 + 0,15*10 + 0,10*8 + 0,08*6 + 0,07*3
= 1,25 + 1,40 + 0,90 + 1,50 + 0,80 + 0,48 + 0,21 = 6,54 -> 6,5/10 Fair.

Verdict dimensi: WARNING untuk kesehatan, tetapi FAIL/BLOCKED untuk live.


4. TEMUAN
---------

HIGH
H-01 Kill switch hanya dibaca saat proses start — FIXED/CLOSED 2026-12-13
  Bukti awal: apps/executor/src/main.rs:49-64 memuat FLH_KILL_SWITCH sekali;
  apps/executor/src/runner.rs:112-116 memeriksa kill.engaged di memori;
  tidak ada re-read file setiap siklus.
  Dampak awal: menukar isi file kill saat proses jalan tidak menghentikan
  signing/submission. Operator harus kill proses, bukan satu kontrol file.
  Perbaikan: runner::run_live menerima kill_path; setiap siklus dan setiap
  intent memanggil reload_kill_switch(path) (fail-closed: hilang/tidak terbaca/
  tak dikenal → engaged); loop berhenti dengan pesan LIVE STOP sebelum submit
  intent. Menambah unit test reload/atomic replace/removal/all verb states.
  Verifikasi: `cargo test -p flh-executor --offline --locked` → 38/38 pass;
  `cargo clippy -p flh-executor --all-targets -- -D warnings` clean;
  `cargo fmt --all -- --check` clean.
  Residual: file-based control + poll latency (default 1000 ms, min 100 ms);
  process-kill fallback tetap tersedia. Fix WP-E/T1.3; lanjutkan test
  engage-while-running di T2.5/e2e. Dokumentasi: CHANGE-RECORD-executor-h01-20261213.md.

H-02 Tanpa rekonsiliasi/PnL riil; akuntansi kerugian salah/inkomplet
  Bukti: apps/executor/src/runner.rs:109 loss_today=0 di memori; :180-182
  hanya menambah cost bila receipt.success=false; :206-212 cabang error
  generik membuang hash dan cost (menulis "see-stderr", 0); crates/
  reconciliation tidak dipakai di executor; guard::DailyLossBudget
  (guard.rs:90-188) juga tidak dipakai. Tx yang berhasil tetapi merugikan
  (gas > profit) tidak dihitung; NoReceipt/timeout tidak dicatat di ledger
  (hash ada di enum LiveError::NoReceipt, tapi cabang error generik
  runner.rs:206-212 membuangnya); restart mengembalikan loss ke 0.
  Dampak: batas kerugian harian bukan batas kerugian nyata; posisi
  in-flight dan tx yang hilang receipt tidak dapat dihitung/dipertanggungjawabkan;
  risiko duplikat/terlewat.
  Perbaikan: tulis state pending/intent sebelum sign; pakai reconciliation
  dari receipt final; hitung semua gas/unknown secara konservatif; wire
  DailyLossBudget; selaraskan dengan ledger yang tersimpan; exit non-zero
  untuk reject/error dan metrik alert.

H-03 Idempotency guard tidak dihubungkan; duplikat mungkin terjadi
  Bukti: crates/broadcaster/src/lib.rs:214+ punya IdempotencyGuard, tetapi
  grep menunjukkan tidak ada pemakaian di apps/crates; jalur live memakai
  ProcessBridge langsung. runner.rs:146-149 menandai intent id sebagai
  "handled" di memori sebelum execute dan tidak membaca ledger/pending
  saat restart. Komentar/changelog menyebut penekan duplikat, tetapi
  tidak ada di jalur eksekusi. FR-09 belum terpenuhi.
  Dampak: setelah crash/restart atau timeout send yang sebenarnya sudah
  terkirim, intent bisa dieksekusi lagi dengan nonce baru; duplikat.
  Perbaikan: simpan intent id/hash/pending sebelum sign; idempotency key =
  hash tx; cek status/reconcile sebelum kirim ulang; pakai guard atau
  setara; test crash-after-send dan restart.

H-04 Executor memakai intent tanpa verifikasi ulang; desimal/native dan
    slippage tidak di-enforce
  Bukti: live.rs:131-227 (decide) hanya mengeceknya angka/kill/freshness/
  expiry; tidak ada registry/chain allowlist/receiver/selector/token/
  decimals/slippage. live.rs:231-252 (build_tx) hardcode ABI (address,
  uint256). guard.rs:216-337 preflight hanya memeriksa Some(...), bukan
  desimal native/asset; guard.rs:193-209 slippage tidak dipakai decide
  apa pun. Bukti reproduksi di bagian 2: preflight 14/14 READY dengan
  limit native :6, lalu live reject native_decimals/daily_loss_limit.
  config.rs:204-216 adalah contoh :6 untuk limit native. Demo dengan
  :18 menghasilkan LIVE PLAN.
  Dampak: intent file yang dimodifikasi/dicompromikan bisa memanggil
  kontrak/selector apa pun; desimal salah bisa reject semua atau menyesatkan
  perhitungan; slippage tidak dicek di execution. AC-SEC-01 dan asumsi
  "policy-gated" tidak terpenuhi secara independen.
  Perbaikan: verifikasi ulang terhadap registry/allowlist versi, chain ID,
  token/decimals, expected/min_out untuk slippage; pisahkan tipe native vs
  asset; tambah validasi desimal di preflight; tolak intent tak dikenal.

H-05 Bridge: allowlist endpoint dan identitas signer tidak di-enforce
  Bukti: tools/flh-bridge/bridge.mjs:19-23 membaca FLH_RPC_URL,
  FLH_SIGNER_CMD, FLH_SIGNER_ADDRESS dari env; :25-35 hanya whitelist
  metode RPC; :42-54 hanya https (kecuali flag uji); tidak ada allowlist
  endpoint/registry. Executor punya live.rpc_endpoint_id dan
  live.signer_endpoint, tetapi nilainya tidak dikirim/diverifikasi ke
  bridge; preflight hanya memeriksa bool "configured" (guard.rs:303-320).
  Tidak ada binding FLH_SIGNER_ADDRESS terhadap kunci signer, dan tidak
  ada cek eth_chainId == intent.chain_id sebelum send.
  Dampak: endpoint https lain dan kunci signer lain bisa dipakai; preflight
  bisa READY sementara bridge menunjuk ke tempat lain; risiko cross-chain/
  signer salah. Trust boundary sebenarnya adalah env operator, bukan allowlist.
  Perbaikan: kirim ID/URL allowlist ke bridge, bandingkan dengan registry;
  cek chain ID; verifikasi alamat signer (recover pubkey atau signer
  mengembalikan address); tolak mismatch; dokumentasikan batas trust.

H-06 Dokumentasi tidak akurat / overclaim (integritas publikasi)
  Bukti:
  - README.md:13-19: "blueprint/rancangan saja", "belum ada implementasi",
    "tidak ada endpoint live", "tidak ada instruksi install/run", 207 test,
    21 paket. Tree sebenarnya: jalur live gated + tools/flh-bridge dengan
    instruksi run, 270 test, 22 package (termasuk crates/live).
  - README.md:54,96,120: 21 paket/207 test/apps executor 5 test; usang.
  - CHANGELOG.md:23: 232 test; docs/EVIDENCE.md:139,142: 232/21 paket.
  - commit c582714 (2026-11-26) secara eksplisit mencatat 270 test dan
    tabel apa yang ada/tidak ada; README kemudian kembali ke versi 207/
    "not live" (256ac6e, 1cf825a). Ini regresi, bukan sekadar usia.
  - docs/EVIDENCE.md:25-40 dan :83-84 mengklaim kill switch runtime,
    DailyLossBudget, slippage, dan IdempotencyGuard "tersedia/ditegakkan",
  tetapi keadaan kode: kill switch start-only, budget/slippage tidak
  dipakai runner, idempotency tidak dipakai executor.
  - Preflight output sendiri bilang "eksekusi live ada di luar repo ini",
  padahal crates/live + tools/flh-bridge ada di repo.
  Dampak: pembaca/evaluator bisa salah menilai kemampuan dan kesiapan;
  klaim 207/232/270 dan 21/22 tidak reproducible; audit sebelumnya
  (b87fbc8, 2026-11-22, 0 kritis) predates jalur live (06a299d, 2026-11-25).
  Perbaikan: generate angka/status dari CI; restore tabel akurat; tandai
  live sebagai prototype/not ready; perbarui EVIDENCE/CHANGELOG; tambah ADR
  untuk jalur live dan samakan blueprint/source of truth (R7/R8).

MEDIUM
M-01 Test signer bridge gagal / arg quoting
  Bukti: tools/flh-bridge/test/bridge.test.mjs:102-119 gagal dengan
  "Cannot read properties of undefined (reading 'r')" di mesin ini karena
  process.execPath = C:\Program Files\nodejs\node.exe dan bridge.mjs:82-121
  mem-split SIGNER_CMD per whitespace. Dengan "node" test lolos.
  Dampak: test portabilitas/integrasi signer tidak andal; path ber-spasi
  gagal. Perbaikan: dukung arg quoted/array atau wrapper; test pakai
  wrapper tanpa spasi; tambah e2e.

M-02 Tidak ada end-to-end Rust executor <-> bridge <-> RPC/signer
  Bukti: ProcessBridge hanya diuji spawn/gagal tertutup (bridge.rs:220-249);
  execute memakai FakeChain (live.rs:342-595); bridge 4 test. Tidak ada
  test alur penuh nonce -> sign -> send -> receipt -> ledger, hash mismatch,
  timeout, atau NoReceipt.
  Dampak: protokol dan integrasi tidak terekam otomatis; regresi silent.
  Perbaikan: e2e dengan fake RPC/signer, skenario sukses/gagal/timeout/
  hash mismatch/NoReceipt, plus ledger assertion.

M-03 Polling receipt tanpa jeda
  Bukti: live.rs:298-304 memanggil receipt berulang tanpa sleep; runner
  hanya sleep antar siklus (runner.rs:220). Tx yang masih pending bisa
  dilaporkan NoReceipt; runner menandai handled dan tidak merekonsiliasi.
  Dampak: konfirmasi normal terhapus sebagai error; hilangnya hash/accounting.
  Perbaikan: interval poll, batas total waktu, perlakukan NoReceipt sebagai
  pending/reconcile, bukan gagal final.

M-04 Tidak ada cek chain ID / replacement / replay di jalur live
  Bukti: bridge menyediakan chain_id (bridge.mjs:132-133), tetapi runner
  tidak memanggilnya; tidak ada validasi intent.chain_id terhadap RPC.
  Dampak: endpoint chain lain bisa menghasilkan tx revert/tergantung;
  belum ada policy replacement/failed tx.
  Perbaikan: cek eth_chainId sebelum sign/send; toko replacement/failed tx;
  rekonsiliasi eksplisit.

M-05 JSON parser: depth/size tanpa limit, bug surrogate pair, grammar number longgar
  Bukti: crates/live/src/json.rs:208-360 rekursif tanpa depth limit;
  :279-282 decode \uXXXX per escape, bukan surrogate pair; :239-257 menerima
  bentuk number longgar. Input intent/bridge bisa crash (stack overflow) atau
  memakan memori; emoji berpasangan terdekorasi.
  Dampak: DoS/robustness, data korup pada string tertentu. Bukan jalan
  eksploitasi jaringan remote karena input dari proses lokal/scanner.
  Perbaikan: limit depth/ukuran, dukung surrogate pair, grammar number
  ketat, fuzz.

M-06 Keccak KAT tidak mencakup batas blok/multi-block secara penuh
  Bukti: crates/live/src/keccak.rs:150-181 hanya vektor empty/abc dan test
  136/137 yang hanya memeriksa hasil berbeda, bukan vektor benar. Keccak
  dipakai untuk hash yang ditandatangani.
  Dampak: jika ada bug pada panjang tertentu, tx hash/signing hash salah;
  kode terlihat benar, tetapi bukti belum memadai untuk crypto.
  Perbaikan: KAT lengkap 0/1/55/56/135/136/137/138 dan >rate, differential
  terhadap library terverifikasi, fuzz.

M-07 EIP-1559 encoding tanpa vektor transaksi nyata
  Bukti: crates/live/src/tx.rs:251-391 hanya self-consistency/stability dan
  type prefix; tidak ada vector tx yang sudah ditandatangani dari testnet/
  mainnet untuk mencocokkan signing hash/raw/hash.
  Dampak: kesalahan field/RLP bisa gagal di chain (fail-closed) atau
  membingungkan debugging; belum terverifikasi terhadap implementasi vetted.
  Perbaikan: vektor tx nyata + differential dengan library/RPC.

M-08 Toolchain tidak di-pin eksak
  Bukti: rust-toolchain.toml memakai channel="stable"; README/badge menyebut
  1.100.0, build memakai 1.100.1; docs/EVIDENCE.md:191 catat pin eksak
  dijadwalkan FLH-V1. Blueprint §17.2 meminta pin exact.
  Dampak: reproducibility antar-mesinkat; gate bisa berubah dengan stable.
  Perbaikan: pin 1.100.0 (atau dokumentasikan actual), rust-toolchain.toml,
  CI memakai toolchain yang sama, --locked.

M-09 CI usang dan tanpa e2e/release
  Bukti: .gitlab-ci.yml:3 menyebut 232 test; tidak ada assertion count,
  tidak ada job bridge/e2e/release; tidak memakai toolchain pin.
  Dampak: CI bisa lulus dengan jumlah test berubah; jalur live/bridge
  tidak divalidasi.
  Perbaikan: perbarui, tambah assertion minimal (mis. 270), job bridge/e2e,
  job release/build, artifact evidence.

M-10 Ledger: tanpa fsync, escaping tidak lengkap, permission/ignore lemah
  Bukti: crates/live/src/live.rs:322-335 append tanpa fsync; mode 0600
  hanya unix; ledger_line:48-58 mengganti quote tapi bukan backslash/newline;
  .gitignore tidak mengeluarkan live.conf/candidates/ledger.
  Dampak: crash bisa kehilangan baris terakhir (pending), JSONL bisa rusak
  oleh input ber-control, file operator bisa ter-commit.
  Perbaikan: sync/fsync, escaping JSON proper, permission/umask, gitignore,
  rotasi.

M-11 Tidak ada graceful shutdown/signal handling
  Bukti: runner loop tidak menangani SIGTERM/SIGINT; in-flight tx tidak
  disimpan/direkonsiliasi saat proses mati.
  Dampak: shutdown bisa meninggalkan pending tanpa rekonsiliasi.
  Perbaikan: signal handler, tulis pending, reconcile saat start.

M-12 Exit code/monitoring tidak mencerminkan reject/error
  Bukti: demo live6/reject keluar exit 0; runner:216-220 return 0 untuk
  max cycles/clean stop; tidak ada ringkasan reject/error/alert.
  Dampak: monitoring/CI bisa menganggap jalan sukses padahal semua
  intent ditolak.
  Perbaikan: exit non-zero atau status file/metrics untuk reject/error,
  hitung rate, alert pada NoReceipt/stale/kill.

LOW
L-01 README tree tidak menampilkan crates/live; per-crate test count usang;
    21 vs 22 paket.
L-02 .gitignore tidak menjamin live.conf/candidates/ledger tertahan; scan
    secret di HEAD/history bersih (0 private key/mnemonic), tapi file
    operator bisa ikut commit.
L-03 ledger_line escaping/validasi id; id kosong bisa jadi kolisi; tx hash
    di detail tapi tidak selalu tertulis (NoReceipt).
L-04 Log/ledger tanpa rotasi/retensi/monitoring; ledger tumbuh tak batas.
L-05 Kontrol dead/unwired (DailyLossBudget, slippage) memberi rasa terpasang
    tanpa jalur eksekusi; wire atau hapus agar tidak menyesatkan.
L-06 Bridge tidak ada rate/size limit; asumsi process lokal terpercaya;
    dokumentasikan batas itu.


5. TEMUAN POSITIF (minimal 3)
-----------------------------

P-01 Default fail-closed sangat jelas: executor exit 2 tanpa config+enable;
     scanner reject-all; kill file kosong/unknown -> engaged; preflight
     butuh config, approval, signer, RPC, kill, dan enable.
P-02 Kualitas build/kesetiaan gate: clean build, 270 test dev+release,
     clippy -D warnings bersih, fmt bersih, 0 dependency eksternal,
     Cargo.lock hanya package workspace.
P-03 Desain kunci/risiko terpisah: Rust tidak memegang key/URL; bridge
     eksternal melakukan RPC/signing; #![forbid(unsafe_code)] di crate
     live; tidak ada secret di tree/history (scan).
P-04 Config parser ketat: key unknown/duplicate ditolak, error tidak
     menebak nilai, semua error dikumpulkan; tipe raw:decimals tanpa float.
P-05 Logika gate punya kasus konservatif: missing limit dilaporkan semua,
     overflow dicek, decimals mismatch ditolak, stale/expired ditolak,
     dry-run tidak sign/send, kill switch file fail-closed.
P-06 Bridge punya whitelist metode RPC, https-only (kecuali flag uji),
     timeout, signer external, dan tidak menyimpan key; test nonce/send/
     receipt dan penolakan metode/non-https lolos.
P-07 RLP/EIP-1559/keccak punya KAT dasar dan test encode/validate; build
     offline berhasil; tidak ada unsafe/unwrap di library (grep).


6. REKOMENDASI URUT (SEBELUM LIVE)
---------------------------------

1. H-01: kill switch reaktif (poll/signal) + test engage-while-running.
2. H-02/H-03: state pending sebelum sign; reconciliation/PnL riil;
   akuntansi kerugian konservatif; idempotency/persist; exit code/metrics.
3. H-04/H-05: verifikasi ulang registry/chain/token/decimals/slippage;
   typed native/asset; preflight decimal; bridge allowlist/chain/signer
   verification; perbaiki quoting arg.
4. M-01/M-02/M-03/M-04: e2e bridge/RPC/signer, poll interval, chain check,
   skenario timeout/hash mismatch/NoReceipt.
5. M-05..M-12: KET/toolchain pin, CI/e2e, ledger durability, shutdown,
   dokumentasi.
6. H-06: regenerate docs/status/angka dari CI; restore tabel akurat;
   ADR/blueprint untuk jalur live; jangan klaim "not live" saat ada path
   gated.
7. Review keamanan tambahan + staging testnet dana kecil sebelum mainnet.
   Jangan set FLH_DRY_RUN=0 pada tree ini sampai H-01..H-05 tertutup dan
   e2e lulus.

Prioritas risiko jika live diaktifkan sekarang:
- Tertinggi: H-01/H-02/H-03 (kontrol, akuntansi, duplikat).
- Selanjutnya: H-04/H-05 (intent/bridge trust boundary).
- Dokumentasi H-06 adalah masalah kredibilitas/reproduksi, bukan bug eksekusi.


7. KESIMPULAN
-------------

Tree ini layak sebagai prototipe fail-closed dan build-nya bersih. Tetapi
jalur live belum memenuhi gate sendiri (FR-09/FR-13/AC-SEC-01) dan
dokumentasi melebih-lebihkan koneksi kontrol. Untuk penggunaan live,
treat sebagai NOT READY; perbaiki H-01..H-05, tambah e2e, lalu audit ulang.
Default dry-run/exit 2 tetap disayangkan dan sebaiknya dipertahankan.

Catatan metodologis: ini audit baca+tes, bukan audit pihak ketiga atau
pentest on-chain. Tidak ada key/dana live; bridge diuji dengan fake lokal.
Temuan "no confirmed bug" pada M-05/M-06/M-07 berarti coverage/katagori
karya, bukan bukti adanya kesalahan implementasi.


APPENDIX A — PERINTAH DAN HASIL
------------------------------

  cargo clean
  cargo build --offline --locked                 OK
  cargo test --offline --locked                  270 passed / 0 failed
  cargo test --release --offline --locked         270 passed / 0 failed
  cargo clippy --offline --locked --all-targets -- -D warnings   clean
  cargo fmt --all -- --check                     clean
  cargo run --offline --locked -p flh-executor    exit 2 (disabled-by-default)
  node --test tools/flh-bridge/test/bridge.test.mjs   3 pass / 1 fail
  preflight config :6 native limits               14/14 PASS, exit 0
  live dry-run config :6 + intent native 18        REJECT native_decimals,
                                                  daily_loss_limit, exit 0
  live dry-run config :18 + fake bridge            LIVE PLAN max_cost=5e14

  Cargo.lock: 22 package workspace; grep '^source' -> none (0 external).
  Git: clean worktree at 1cf825a4b5193842a2e2d48768a07331e42ee750.


APPENDIX B — FILE/LINE UTAMA
---------------------------

  apps/executor/src/main.rs:49-64          load kill sekali
  apps/executor/src/runner.rs:109          loss_today=0
  apps/executor/src/runner.rs:146-151      handled di memori, sebelum execute
  apps/executor/src/runner.rs:180-182      hanya success=false dihitung
  apps/executor/src/runner.rs:206-212      error generik buang hash/cost
  apps/executor/src/runner.rs:216-220      exit 0 untuk max cycles/stop
  apps/executor/src/guard.rs:90-188        DailyLossBudget (tidak dipakai runner)
  apps/executor/src/guard.rs:193-209       slippage (tidak dipakai decide)
  apps/executor/src/guard.rs:216-337       preflight (tanpa cek desimal)
  apps/executor/src/config.rs:204-216      contoh limit native :6
  crates/live/src/live.rs:131-227          decide (numeric only)
  crates/live/src/live.rs:231-252          build_tx ABI hardcode
  crates/live/src/live.rs:298-304          poll receipt tanpa jeda
  crates/live/src/live.rs:322-335          append ledger tanpa fsync
  crates/live/src/json.rs:208-360          parser tanpa depth limit
  crates/live/src/keccak.rs:150-181        KAT terbatas
  crates/live/src/tx.rs:251-391            EIP-1559 self-consistency
  crates/broadcaster/src/lib.rs:214+        IdempotencyGuard (tidak dipakai)
  tools/flh-bridge/bridge.mjs:19-23         env RPC/signer
  tools/flh-bridge/bridge.mjs:82-121        split SIGNER_CMD per whitespace
  tools/flh-bridge/test/bridge.test.mjs:102-119  test signer yang gagal
  README.md:13-19,54,96,120                status/angka usang
  CHANGELOG.md:23                           232 test
  docs/EVIDENCE.md:25-40,83-84,139,142      klaim/kount usang
