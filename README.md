# FLASH LOAN HUNTER

![Blueprint v0.4](https://img.shields.io/badge/blueprint-v0.4-243447) | ![status: skeleton — TIDAK live](https://img.shields.io/badge/status-skeleton%20%2F%20NOT%20live-C6866A) | ![rust 1.100.0 — gates verified](https://img.shields.io/badge/rust-1.100.0%20gates%20verified-3AAFA9) | ![license: TBD owner](https://img.shields.io/badge/license-TBD-lightgrey)

![banner — Flash Loan Hunter](https://gitlab.com/mulkymalikuldhr/flash-loan-hunter/-/raw/main/docs/assets/banner.svg)

*(Animasi di atas adalah SVG + SMIL tanpa JavaScript. Bila viewer tidak merender SMIL, gunakan fallback statis: [https://gitlab.com/mulkymalikuldhr/flash-loan-hunter/-/raw/main/docs/assets/banner.png](https://gitlab.com/mulkymalikuldhr/flash-loan-hunter/-/raw/main/docs/assets/banner.png).)*

---

## Status — pernyataan jujur

> **Status: blueprint/rancangan saja.** Belum ada implementasi, audit, pengujian, deployment, atau transaksi live yang diklaim oleh repositori ini. *(verbatim dari blueprint v0.4 §20 — "README proyek (tertanam dalam source of truth)")*

- Dokumen ini **BUKAN** bukti bahwa bot sudah dibuat, dites, diaudit, atau menghasilkan profit (§12.1).
- Verifikasi build (2026-11-22, integrator): cargo/rustc **1.100.0** (`~/.cargo/bin`) — gerbang penuh dijalankan dan **diulang dari kondisi bersih (`cargo clean`) dengan hasil identik**: `cargo build --offline` OK · `cargo test --offline` **207 passed / 0 failed** · `cargo clippy --all-targets -- -D warnings` bersih · `cargo fmt --check` bersih (bukti: docs/evidence/RELEASE-0.1.0.md).
- Status build skeleton: **terverifikasi pada tingkat skeleton** — 21 paket (19 crate + 2 apps) kompilasi, 207 unit test lulus, 0 dependency eksternal (offline-buildable, ENV-04).
- Yang TIDAK diklaim: tidak ada verifikasi on-chain, tidak ada endpoint live, tidak ada uji protokol nyata, tidak ada audit — semua tetap fail-closed (executor menolak jalan by default; scanner default policy = reject-all).
- Tidak ada klaim profit, tidak ada endpoint live, tidak ada secret, dan tidak ada instruksi install/run di README ini — perintah install/run **sengaja tidak dicantumkan** sampai repo dan toolchain resmi ditetapkan (§20).

## Deskripsi

Flash Loan Hunter direncanakan sebagai **sistem multi-chain (EVM + Solana)** yang menemukan kandidat transaksi atomik DeFi, **mensimulasikan transaksi penuh**, dan **menolak** kandidat yang tidak memenuhi kebijakan net-profit dan batas risiko (fail-closed) — lalu, hanya setelah tahap validasi dan keputusan pendanaan/owner, dapat mengirim transaksi melalui signer yang dibatasi kebijakan (§3.1, §20).

**Pernyataan nilai yang dapat diuji** (§3.1, verbatim): *"Membantu mengidentifikasi dan mengevaluasi kandidat transaksi atomik dengan perhitungan biaya dan bukti simulasi yang dapat diaudit."* — **Bukan** "menghasilkan profit pasti".

## Gambar cara kerja

![Cara kerja — Flash Loan Hunter](https://gitlab.com/mulkymalikuldhr/flash-loan-hunter/-/raw/main/docs/assets/flow-diagram.png)

Sumber interaktif: [https://gitlab.com/mulkymalikuldhr/flash-loan-hunter/-/raw/main/docs/diagrams/flow-diagram.html](https://gitlab.com/mulkymalikuldhr/flash-loan-hunter/-/raw/main/docs/diagrams/flow-diagram.html) — alur mengikuti blueprint §6.1 (diagram alur logis) + 11 komponen §6.3, layout phased vertical, termasuk panel AI Advisory Plane (read-only, tanpa jalur ke signer/key/submit) dan pita kill switch pada fase eksekusi.

## Prinsip proyek (§20) + 10 larangan keras

**Prinsip proyek** (ringkas dari §20): engine on-chain/off-chain dipisah sesuai model chain; Rust untuk service off-chain; protokol dan deployment diaktifkan satu per satu hanya setelah verifikasi; transaksi ditolak jika data/biaya/alamat tidak pasti; AI hanya advisory; signing terisolasi; tidak ada live operation tanpa pendanaan biaya, risk owner, test, review keamanan, dan persetujuan rilis.

**10 larangan keras** (R1–R10, WORK-PLAN §1 — dirujuk, bukan diubah):

| # | Larangan | Sumber blueprint |
|---|---|---|
| R1 | Tidak ada transaksi live; executor disabled by default; signer terpisah | §12.6, §7.1 L3-L4, §6.4 |
| R2 | AI tidak boleh pegang key, pilih URL bebas, ubah policy, kirim transaksi; L4 DILARANG | §12.7, §7.1 |
| R3 | Fee/premium tidak boleh hard-coded; fail-closed bila tidak diketahui | §12.4 |
| R4 | Adapter nonaktif sampai deployment terverifikasi; status eksplisit `unsupported/documented/verified-onchain/staging-tested/production-approved` | §12.3, §17.1 I-1 |
| R5 | Token nonstandar ditolak default; tidak ada venue otomatis baru | §12.10, §6.3.2 |
| R6 | Tidak ada klaim "tanpa modal/tanpa biaya/bebas risiko"; profit-funded = replenishment saja | §12.5, §4.2, P-12 |
| R7 | Setiap keputusan material → ADR + change record; tidak ada perubahan diam-diam | §12.12, §18.2 |
| R8 | Sumber kebijakan tunggal = blueprint; artefak repo harus menunjuk versinya | §12.13, §18.1 |
| R9 | Tidak ada secret di repo/log/prompt/artefak | §7.2, §17.2, AC-SEC |
| R10 | Semua keputusan gate direkam untuk kandidat diterima MAUPUN ditolak | FR-10 |

## Struktur repositori (target)

Struktur target mengikuti blueprint §6.4 — **seluruh 21 paket sudah ada di disk dan terverifikasi build** (gerbang penuh 2026-11-22, lihat Status implementasi).

```text
flash-loan-hunter/
├── Cargo.toml                    # workspace — skeleton FLH-02
├── README.md
├── CHANGELOG.md
├── AGENTS.md                     # verbatim §7.4
├── crates/                       # 19 crate (skeleton)
│   ├── domain/                   # tipe uang, chain, token, candidate, policy result
│   ├── registry/                 # deployment/token/venue allowlists + versioning
│   ├── ingestion/                # event, polling, checkpoints, freshness
│   ├── evm-engine/               # Alloy provider, nonce, gas, tx lifecycle
│   ├── solana-engine/            # Solana client, accounts, instructions, blockhash
│   ├── adapter-aave/
│   ├── adapter-balancer/
│   ├── adapter-uniswap-v2/
│   ├── adapter-uniswap-v3/
│   ├── adapter-kamino/
│   ├── adapter-solend/           # nonaktif sampai deployment diverifikasi
│   ├── simulator/                # simulasi transaksi penuh + stress
│   ├── strategy/                 # discovery/route search deterministik
│   ├── risk-policy/              # allowlists, limits, net-profit threshold, kill switch
│   ├── signing-interface/        # abstraksi signing; tidak menyimpan key
│   ├── broadcaster/              # RPC/relay adapter
│   ├── reconciliation/           # receipt/signature, realized PnL
│   ├── ai-advisory/              # provider config; no signing capability
│   └── telemetry/                # traces, metrics, redacted logs
├── apps/
│   ├── scanner/                  # mode read-only
│   └── executor/                 # disabled by default; policy-gated
└── docs/
    ├── decisions/                # ADR (ADR-001-012-DRAFT-PACK.md)
    ├── evidence/                 # WORK-PLAN, SPEC-CONTRACT, RELEASE-TEMPLATE
    ├── runbooks/                 # diisi FLH-20 (belum ada)
    ├── protocol-registry/        # diisi FLH-01 lanjutan (belum ada)
    ├── assets/                   # banner.svg + banner.png
    └── diagrams/                 # flow-diagram.html (+ PNG)
```

## Status implementasi

Status per 2026-11-22: **skeleton terverifikasi** — `cargo build/test/clippy/fmt --offline` lulus penuh (207 tests, 0 failed, 0 external dependency). Status ini = skeleton berfungsi pada fixture offline; BUKAN verifikasi protokol/on-chain (itu butuh ADR + bukti deployment).

| Komponen | Status |
|---|---|
| crates/domain | skeleton verified — 22 tests |
| crates/registry | skeleton verified — 9 tests |
| crates/ingestion | skeleton verified — 7 tests |
| crates/simulator | skeleton verified — 15 tests |
| crates/strategy | skeleton verified — 10 tests |
| crates/risk-policy | skeleton verified — 23 tests |
| crates/signing-interface | skeleton verified — 11 tests |
| crates/broadcaster | skeleton verified — 5 tests |
| crates/reconciliation | skeleton verified — 8 tests |
| crates/ai-advisory | skeleton verified — 20 tests |
| crates/telemetry | skeleton verified — 7 tests |
| crates/evm-engine | skeleton verified — 3 tests |
| crates/solana-engine | skeleton verified — 3 tests |
| crates/adapter-aave | skeleton verified — 9 tests · status Unsupported |
| crates/adapter-balancer | skeleton verified — 9 tests · status Unsupported |
| crates/adapter-uniswap-v2 | skeleton verified — 9 tests · status Unsupported |
| crates/adapter-uniswap-v3 | skeleton verified — 9 tests · status Unsupported |
| crates/adapter-kamino | skeleton verified — 9 tests · status Unsupported |
| crates/adapter-solend | skeleton verified — 9 tests · **inactive** s/d verifikasi deployment |
| apps/scanner | skeleton verified — 4 tests · default policy fail-closed (reject-all) |
| apps/executor | skeleton verified — 5 tests · **disabled by default** (exit 2 tanpa config+enable) |

## Roadmap, keputusan, kontrak

- **Roadmap / work breakdown (21 task FLH-01..FLH-21):** [docs/evidence/WORK-PLAN.md](docs/evidence/WORK-PLAN.md)
- **Keputusan terbuka (ADR-001..012, status proposed):** [docs/decisions/ADR-001-012-DRAFT-PACK.md](docs/decisions/ADR-001-012-DRAFT-PACK.md)
- **Kontrak API antar-crate:** [docs/evidence/SPEC-CONTRACT.md](docs/evidence/SPEC-CONTRACT.md)
- **Template release manifest (§18.2):** [docs/evidence/RELEASE-TEMPLATE.md](docs/evidence/RELEASE-TEMPLATE.md)

## Navigasi blueprint

Source of truth tunggal: [FLASH-LOAN-HUNTER-BLUEPRINT.md](docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md) **v0.4** (2026-11-22) — sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3` (salinan embed verbatim; identik dengan sumber owner).

| Topik | Seksi |
|---|---|
| PRD (persyaratan produk) | §3 |
| Economics & strategi berbasis bukti | §4 |
| Matriks protokol | §5 |
| Arsitektur (alur §6.1, komponen §6.3, workspace §6.4) | §6 |
| AI policy (otonomi, L0–L4) | §7 |
| Threat model | §8 |
| Release gates & acceptance criteria | §10 dan §19 |
| Rules & tata kelola source of truth | §12 |
| Dokumentasi, operasi & change control | §18 |
| Changelog (entri kebijakan 0.1–0.4) | §22 |
| Worklog | §23 |
| TODO & keputusan kerja | §24 |

## Ekosistem Dhaher Labs

Flash Loan Hunter adalah salah satu proyek dalam portofolio ekosistem Dhaher Labs (Mulky Malikul Dhaher):

| Proyek | Keterangan | Tautan |
|---|---|---|
| KUTA Ecosystem | Proyek ekosistem Dhaher Labs (mirror publik lintas platform) | [GitHub](https://github.com/mulkymalikuldhaher/kuta-ecosystem) · [GitLab](https://gitlab.com/mulkymalikuldhr/kuta-ecosystem) |
| DhaherOS | Proyek OS Dhaher Labs (kontrol plane + operasi) | [GitLab](https://gitlab.com/mulkymalikuldhr/dhaheros) |
| Flash Loan Hunter | Repositori ini — scanner kandidat transaksi atomik DeFi, fail-closed (skeleton v0.1.0) | repositori ini |

Referensi lanskap (bukan afiliasi): [500 AI Agent Projects](https://github.com/ashishpatel26/500-AI-Agents-Projects) — koleksi kurasi publik 500 proyek AI agent, dipakai sebagai referensi pemetaan lanskap ekosistem AI-agent.

## Kredit (§21, verbatim)

Mulky Malikul Dhaher | mulkymalikuldhr@mail.com | Dhaher Labs | dhaher-labs@email.com

## Lisensi

LicenseRef-TBD — keputusan owner menunggu; seluruh hak cipta (c) 2026 Dhaher Labs s/d keputusan lisensi.

## Keyword

defi · flash-loan · arbitrage · mev · rust · solana · evm · simulation · risk-management · audit
