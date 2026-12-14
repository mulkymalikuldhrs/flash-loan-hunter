# AGENTS.md — Flash Loan Hunter

> Provenance: turunan blueprint v0.4 (2026-11-22), sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`, §7.4 — salinan embed: `docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md`.
> Blueprint adalah satu-satunya source of truth (§12.13); perubahan aturan dicatat di blueprint/ADR, bukan file ini. File ini BUKAN permission system.
> Embed blueprint di working tree bisa drift dari sha di atas — cek `git status`/`git diff` + hash sebelum mengklaim identik.

## Status: percaya sumber bertanggal, bukan file ini

- Repo adalah **prototip gated**, bukan live/production/audited/profit-ready. Jangan klaim signing/broadcast/on-chain/audit/profit; shipping tetap NO-GO sampai gate blueprint dan keputusan owner terpenuhi.
- Angka test/tahap berubah cepat: baca `README.md` (Status), `CHANGELOG.md` [Unreleased], dan `docs/EVIDENCE.md`. Angka lama (207/21, 232/21, 270/22) historis — jangan disalin sebagai status kini. Bila konflik dengan `Cargo.toml`/CI, percaya config executable lalu jalankan ulang.
- Rencana & blocker terbuka: `docs/plans/FLH-100-MASTER-PLAN.md`; spec H-04: `docs/evidence/H04-INTENT-VALIDATION-SPEC.md`. Slice yang belum diputuskan owner (registry/oracle, slippage, single vs multi-route, ABI per-venue) jangan diisi asumsi.

## Batas keras

- Jangan baca/tampil/simpan/kirim secret, private key, seed, atau credential. `.gitignore` menutup `*.key`, `*secret*`, `.env*` — itu bukan izin memakai file semacam itu.
- Jangan sign/send/broadcast/trigger transaksi live, jangan pilih endpoint bebas, jangan ubah risk policy/limit/allowlist/fee budget/kill switch/signer permission tanpa keputusan owner tercatat (blueprint/ADR).
- Jangan commit/push/merge/deploy/publish tanpa otorisasi owner eksplisit. `scripts/push_flh.sh` adalah jalur publish 5-remote yang membaca file creds saat runtime — jangan jalankan/baca creds; nama remote di skrip bisa beda dari `git remote -v` aktual.
- Working tree sering dirty: `git status` + `git diff` sebelum edit; jangan reset/overwrite perubahan user. Disk C ketat — jangan `cargo clean` tanpa izin; cek free space dulu.
- Secure by Design (§7.4) adalah prinsip desain, bukan bukti keamanan kontrak/protokol target.

## Perintah (terverifikasi dari config/CI)

`cargo`/`rustc` mungkin TIDAK ada di PATH shell baru — aktifkan dulu: PowerShell `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`, Git Bash `export PATH="$HOME/.cargo/bin:$PATH"`. Noise `NativeCommandError` di stderr PowerShell saat cargo sukses = abaikan, nilai dari exit/output.

```bash
cargo build  --offline --locked
cargo test   --offline --locked
cargo test   --release --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo fmt --all -- --check
cargo test --offline --locked -p flh-live --lib parses_complete_intent   # test fokus (substring)
cargo run  --offline --locked -q -p flh-executor   # WAJIB exit 2 (disabled-by-default)
cargo run  --offline --locked -q -p flh-scanner    # read-only; exit 0 dengan baris REJECTED = fail-closed, bukan approved
node --test tools/flh-bridge/test/bridge.test.mjs  # 5 test lulus
```

CI (`.gitlab-ci.yml`) menjalankan test → clippy → fmt → cek executor exit 2; ia tidak menjalankan test release — release adalah gate lokal README, laporkan apa adanya.

## Peta workspace & trap

- Root `Cargo.toml` = 22 member (20 crate + `apps/scanner` + `apps/executor`), **zero dependency eksternal** (hanya `std`, `publish=false`, edition 2021, `overflow-checks` di dev+release). Menambah dependensi eksternal adalah pelanggaran kontrak (`docs/evidence/SPEC-CONTRACT.md`).
- **`apps/ui` BUKAN member root**: ia workspace terpisah (`[workspace]` sendiri, deps `eframe`/`toml`). Gate offline root tidak mencakupnya; jangan gabung ke root workspace.
- Entrypoint: `apps/scanner` (fixture offline, tak pernah sign) dan `apps/executor` (`--preflight` = 16 cek + opsional `--preflight-intent <path>` parity dengan `decide`, tanpa network/sign; `--live` hanya bila `FLH_EXECUTOR_CONFIG` + `FLH_EXECUTOR_ENABLE` + kontrol `FLH_KILL_SWITCH` terpasang). Default `FLH_DRY_RUN=1`.
- `crates/live` adalah jalur PLAN/gated: `parse_intent`/`decide`/`execute`/`execute_with_ledger` + ledger idempotent. Tidak ada key/URL/alamat live di crate; signer & RPC hanya lewat proses bridge.
- `tools/flh-bridge` (Node 20+) satu-satunya bagian yang menyentuh network/signer: JSON per baris via stdin/stdout, whitelist metode RPC (termasuk `eth_getBlockByNumber` read-only untuk `nonce_tx`), host allowlist wajib via `FLH_RPC_ALLOWLIST_HOSTS`, userinfo URL selalu ditolak, multi-RPC failover via `FLH_RPC_URLS` (semua divalidasi di muka; failover hanya gagal transport), `FLH_SIGNER_CMD` di-parse tanpa shell (argumen berspasi wajib dikutip; kutip tak konsisten ditolak fail-closed). Uji hanya dengan fake RPC/signer fixture di `tools/flh-bridge/test/`.
- `config/flh.example.toml` adalah contoh paper-only, bukan config live. Secret hanya sebagai referensi (`env:`/`keychain:`/`file:0600`).
- Adapter (`aave`, `balancer`, `uniswap-v2/v3`, `kamino`, `solend`) berstatus `Unsupported`/`NotImplemented` untuk encode — jangan karang alamat/ABI/fee live. Venue/token hanya boleh lolos lewat registry sesuai status verifikasinya.
- `graphify-out/` artefak regenerable (di-gitignore) — jangan edit sebagai sumber kebenaran.

## Invariant kode

- Uang = `Amount { raw: u128, decimals: u8 }`; tidak ada float di logika finansial; aritmetika checked, fee ceil, profit floor (§4.1, SPEC-CONTRACT).
- Fail-closed: biaya/limit tak diketahui = `None` = REJECT; field wajib hilang di intent = error. Tidak ada default optimistis.
- `#![forbid(unsafe_code)]`, tanpa panic di library code (`expect` hanya di test), error = enum manual + `Display` + `Error`. Tiap crate punya test: happy path + fail-closed + edge.
- Header `lib.rs` memuat provenance blueprint — pertahankan pola itu saat menambah modul.
- Perubahan terkecil yang lengkap; reuse helper yang ada; jangan perluas chain/protokol/endpoint/strategi tanpa keputusan tercatat. Logika finansial/parser/route wajib test edge case.

## Eskalasi & handoff

Berhenti dan eskalasi bila scope/izin ambigu; menyentuh dana/risk policy; chain/fee/unit/finality/callback belum dipahami; ada secret/endpoint eksternal; konflik dengan perubahan existing; atau test penting tak bisa dijalankan.

Handoff hanya melaporkan command yang benar-benar dijalankan + hasilnya; nyatakan yang tidak dijalankan/belum diketahui secara eksplisit (fakta vs inferensi vs usulan).
