# V2 — Konfigurasi tunggal, UI full-Rust, dan AI agent-driven (rencana)

**Status:** rancangan (document-only, tanpa kode live). Blueprint v0.4 tetap source of truth
untuk kebijakan/risiko (§12.13); dokumen ini hanya merancang cara membangun di atasnya dan
tidak membuat aturan baru. Prinsip yang tidak boleh berubah: R1 (no live default), R2 (AI tidak
sign/submit/ubah policy/key), R9 (tanpa secret di repo/log), fail-closed.

**Batas penting:** prototipe ini masih **shipping/profit NO-GO**. "Full Rust UI" dan "AI agents
driven" dibangun sebagai **paper/dashboard + rekomendasi**, bukan eksekusi live. Live butuh ADR
terpisah + signer/KMS + pendanaan + approval manusia (lihat §7).

---

## 1. Tujuan

1. **Satu tempat konfigurasi**: satu file (`flh.toml`) untuk executor, bridge, risk, UI, dan AI,
   dengan validasi ketat dan hot-reload berbasis re-read (pola H-01).
2. **Secret di satu tempat, tapi aman**: kunci tidak di dalam repo dan tidak dieksekusi oleh
   AI/executor. Secret disimpan di store aman (OS keychain / env / file 0600 di luar repo) dan
   dirujuk oleh *reference*, bukan nilai. Signer proses terpisah memegang kunci.
3. **UI full-Rust**: dashboard paper/dashboard + editor intent/konfigurasi + pemantauan agent,
   semuanya Rust (tanpa stack web bila bisa).
4. **AI agents driven**: agen mengusulkan/menganalisis/memantau, tetapi **tidak** menandatangani,
   mengirim, mengubah limit, atau menyentuh key. Semua tindakan melewati policy + gate yang sama
   dengan jalur non-AI.

---

## 2. Konfigurasi tunggal (`flh.toml`)

Satu file, deskripsikan semuanya; nilai rahasia **tidak** ditulis langsung.

```toml
[app]
name = "flh"
env = "paper"                 # paper | staging | live (live = owner-gated)
timezone = "Asia/Jakarta"

[executor]
poll_ms = 1000
receipt_polls = 5
receipt_poll_ms = 250
max_cycles = 0                # 0 = unlimited
intent_file = "var/flh/intent.jsonl"
ledger_file = "var/flh/ledger.jsonl"
dry_run = true                # default true; live butuh false + approval eksplisit

[bridge]
command = "node tools/flh-bridge/bridge.mjs"
allowlist_rpc_ids = ["local-fixture"]
chain_id = 1
signer_endpoint = "unix:///run/flh-signer.sock"
signer_secret_ref = "env:FLH_SIGNER_KEY_REF"   # REFERENSI, bukan nilai

[risk]
min_net_profit = "1000000:6"
max_gas_or_compute = "2000000:6"
daily_loss_limit = "100000000:6"
max_slippage_bps = 50
freshness_limit_ms = 2000

[ui]
backend = "egui"              # egui | iced | tauri-web
bind = "127.0.0.1:8787"
theme = "dark"

[ai]
enabled = false
provider = "..."
model = "..."
advisory_only = true          # hard: tidak sign/submit/ubah limit/key
max_proposals_per_cycle = 5
```

Aturan:
- **Fail-closed**: field wajib hilang/tak dikenali → tolak start (exit 2), bukan default optimistis.
- **Hot-reload**: baca ulang file tiap siklus/onde; perubahan yang merusak validasi → tahan konfigurasi
  lama dan alarm (jangan apply parsial).
- **Secret reference**: `env:VAR`, `keychain:<service>/<account>`, atau `file:/path/0600`. Loader
  menerjemahkan ke nilai hanya di proses signer (dan/atau proses yang butuh), bukan di executor/AI.
- **Tanpa secret di repo**: `.gitignore` sudah memblokir `*.key`, `.env*`, `*secret*` (R9).
- Validasi dikodekan di `config.rs` (schema existing) + test; tidak ada default angka ambang.

---

## 3. "Edit private key di satu tempat" — pola aman

Yang diminta "satu tempat" diimplementasikan sebagai **satu referensi secret**, bukan satu file
plaintext di repo:

- Simpan kunci di **OS keychain** (Windows Credential Manager) atau env terproteksi / file `0600`
  di luar repo. Referensi: `signer_secret_ref = "keychain:FLH/signer"` atau `"env:FLH_SIGNER_KEY_REF"`.
- **Signer proses terpisah** membaca referensi itu, menandatangani, dan mengembalikan signature/
  receipt. Executor/AI **tidak pernah** melihat kunci (R2/R9).
- Rotasi: ganti value di store; referensi tetap. Audit log mencatat `key_id`, bukan kunci.
- **Saya tidak akan membaca/menggunakan** `Desktop\private key.txt` (file `*key*` dilarang; live
  NO-GO; tidak ada jalur on-chain yang memakai key file). Kalau butuh key, alurnya: pindahkan ke
  keychain/signer + ADR + approval owner.

---

## 4. UI full-Rust (rencana)

Opsi:
- **egui/eframe (rekomendasi untuk "full Rust")**: native, murni Rust, cepat, cocok dashboard
  real-time; grafik via `egui_charts`/`plotekit`; form editor; mudah di-distill (native).
- **iced**: Elm-like, declaratif, bagus untuk form/state map; bobot lebih besar.
- **Tauri 2 + web (React/Next)**: UI kaya/cepat dikembangkan, tapi bukan "full Rust" (web stack)
  dan butuh toolchain web; pilih hanya jika butuh komponen web matang.

Gate: egui/iced/tauri adalah **dependency eksternal** → butuh akses crates.io (ENV-04) + ADR +
disk. Repo saat ini **zero-dependency offline**; jadi UI butuh gate ini lebih dulu (lihat §7).

Rencana layar (paper/dashboard):
1. **Overview**: PnL/harian, posisi/queue, status gate/kill switch, ledger ringkas.
2. **Intents**: daftar/buat/edit intent (chain, target, selector/instruction, jumlah, fee),
   validasi real-time, tombol submit (hanya paper/staging; live terkanal).
3. **Konfigurasi**: edit `flh.toml` dengan validasi live + uji connect bridge/signer (dry-run).
4. **Agents**: daftar agen, proposal, alasan, tingkat otonomi, kanal/approval.
5. **Audit/ledger**: timeline tindakan, exit code, rejection reason, rekonsiliasi.
6. **Kunci/keamanan**: status secret reference (bukan nilai), rotasi, status signer.

Desain: tema dark, readable numeral (fixed-point string, bukan float), state eksplisit
(ready/refused/pending), aksesibel (kontras, keyboard), tanpa crash loop; semua aksi berujung
state + log audit.

---

## 5. AI agents driven (arsitektur)

Peran (masing-masing punya batas tool tegas):
- **Orchestrator**: baca state/ledger, susun siklus, delegasi, panen hasil; tidak sign/submit.
- **Strategist/Advisor**: usulkan param/intent, analisis edge, beri alasan + keyakinan; output
  proposal, bukan order eksekusi.
- **Risk Monitor**: cek limit/freshness/anomali, tolak/beri alarm; tidak override policy.
- **Data Analyst**: ingest/replay, kualitas data, deteksi drift; read-only.
- **Documenter/QA**: buka dokumen/test, cek drift, siapkan bukti; tanpa aksi write di produksi.

Alur: **Proposal → Validasi (policy/guard seperti jalur non-AI) → (human or auto-within-limit)
→ Execute lewat signer/bridge → Reconcile/Ledger → pelajari/alert**. AI hanya bisa *menulis*
intent/proposal ke queue; eksekusi tetap lewat `execute_with_ledger` + signer + bridge yang sama.
`advisory_only = true` dipaksakan di tipe/kode: agen tidak punya capability sign/submit/ubah limit.
Model routing lewat `crates/ai-advisory` (disabled default; SSRF/allowlist/filter kelas data existing).

Evaluasi: set kasus (success/revert/timeout/hash mismatch/pending/duplicate/kill), metrik akurasi
proposal, latensi, dan red-team "coba agar agen sign/submit" → harus gagal fail-closed.

---

## 6. Alur end-to-end (paper dulu)

scanner/fixture → strategy (deterministic) → simulator (konservatif) → risk gate (policy) →
intent (validasi ulang) → executor loop (H-01 re-read, ledger recovery, replacement guard) →
signer (eksternal) → bridge (allowlist/chain/quoting) → chain → receipt → ledger/reconcile →
UI + agen. Semua sambungan murni offline/fixture sampai ada ADR + endpoint owner.

---

## 7. Gate sebelum kode UI/agents/live

1. **Dependency/ENV-04**: akses crates.io + ADR untuk egui/iced (atau Tauri) — sekarang offline zero-dep.
2. **Disk C**: cek free space sebelum build native/tauri.
3. **ADR live** (chain/venue/strategi/ambang/signer/fee payer) + pendanaan + approval owner — live terpisah.
4. **Signer/KMS** proses terpisah; referensi secret; rotasi/audit.
5. **Security review** UI/agent (SSRF, prompt-injection, tool allowlist, redaction).

Tidak ada langkah ini yang menyimpang dari R1/R2/R9 atau mengklaim live/profit/audit.

---

## 8. Fase

- **P0 (ini)**: dokumen desing + schema `flh.toml` + contoh + kebijakan secret (ini file).
- **P1**: skema config di `config.rs` + validasi/hot-reload + test (dependency-free).
- **P2**: scaffold UI full-Rust (egui/eframe) — setelah gate §7.1; dashboard read-only paper.
- **P3**: orkestrasi agen (proposal-only) + eval.
- **P4**: e2e paper + CI matrix; baru testnet terkontrol dengan ADR/owner.
- **P5**: live — hanya dengan ADR/approval/funding/signer; masih NO-GO sampai semua.

## 9. Keputusan terbuka (owner)

1. Framework UI final: **egui/eframe (rekomendasi, full Rust)** vs iced vs Tauri+web.
2. Lingkah awal: **paper/dashboard only** (rekomendasi) vs ada staging.
3. Tingkat otonomi agen: proposal-only (rekomendasi) vs auto-within-limit tertutup.
4. Store secret: OS keychain vs env vs file 0600 (rekomendasi keychain).

## 10. Keputusan default (2026-12-13; clarifikasi tidak dibalas)

Karena pertanyaan tidak dibalas dalam 10 menit, dipakai rekomendasi bawaan:
1. UI: **egui/eframe** (native full-Rust).
2. Lingkup awal: **paper/dashboard only**.
3. Otonomi agen: **proposal-only** (tidak sign/submit/ubah limit).
4. Secret: **OS keychain** (referensi, bukan nilai).

Ini masih harus dicatat di ADR saat implementasi dimulai, dan gate §7 (dependency/ENV-04, disk,
ADR live, signer/KMS, security review) tidak dilewati.

### Status implementasi (2026-12-13)

Scaffold `apps/ui` (egui 0.29, workspace terpisah) sudah dibangun dan diverifikasi: `cargo build`,
`cargo test` (**2 passed**: contoh config parse + paper/dry_run/advisory_only/secret ref, dan
kill-switch fail-closed classification), `cargo clippy -- -D warnings` bersih, `cargo fmt --check`
bersih, dan `--dump` menampilkan `env=paper dry_run=true advisory_only=true
signer_secret_ref=env:FLH_SIGNER_KEY_REF kill=not configured (fail-closed...)`.
Fitur UI: auto-refresh 2s (config/ledger), panel **kill switch** (klasifikasi fail-closed sama
dengan guard), **ledger tail**, dan **editor konfigurasi** (Validate/Save, aman untuk paper).
Workspace inti **tidak berubah**: tetap 319/0, zero-dependency/offline. Engine agen proposal-only **sudah diterapkan** di `crates/ai-advisory/src/agents.rs` (`Proposal`/`ProposalAction`, tanpa sign/submit/execute; fail-closed tanpa `advisory_only`; ai-advisory 24, total 319/22). Push remote masih terblokir (GitHub 403; GitLab/Codeberg hang).