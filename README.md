# FLASH LOAN HUNTER

![Blueprint v0.4](https://img.shields.io/badge/blueprint-v0.4-243447) | ![status: gated prototype — BUKAN live/production/audited](https://img.shields.io/badge/status-gated%20prototype%20BUKAN%20live%20production%20audited-F9A825) | ![rust 1.100.0 — gates verified](https://img.shields.io/badge/rust-1.100.0%20gates%20verified-3AAFA9) | ![license: TBD owner](https://img.shields.io/badge/license-TBD-lightgrey)

![banner — Flash Loan Hunter](docs/assets/banner.svg)

*(Animasi di atas adalah SVG + SMIL tanpa JavaScript. Bila viewer tidak merender SMIL, gunakan fallback statis: [docs/assets/banner.png](docs/assets/banner.png).)*

---

## Status — pernyataan jujur

> **Status: prototip gated / prototype — BUKAN live, BUKAN produksi, BUKAN audited.** Build offline terverifikasi 2026-12-14: **353 test / 22 package**, clippy/fmt bersih, executor default exit 2. Jalur live/PLAN ada di `crates/live` + `tools/flh-bridge`, tetapi signing/broadcast on-chain **tidak ada**; executor tetap disabled-by-default dan fail-closed. H-01 closed (runtime re-read); H-02..H-06 terbuka; M-01 closed; M-02..M-12 terbuka/sebagian; shipping candidate dan profit-ready **belum**. [VERIFIED di clone Desktop]

- Build: `cargo build --offline --locked` OK; `cargo test --offline --locked` **353 passed / 0 failed** dev dan release; clippy `-D warnings` bersih; `cargo fmt --check` bersih; **0 dependency eksternal**; **22 package (20 crate + 2 apps)**. [VERIFIED 2026-12-14]
- Yang TIDAK diklaim: tidak ada verifikasi on-chain, tidak ada endpoint live, tidak ada uji protokol nyata, tidak ada audit, tidak ada jaminan profit. Live sign/broadcast tidak ada; default reject-all/disabled.
- Dokumen lama 207/21 dan 232/21 adalah historis/skeleton; actual sekarang **353/22** (319 + 1 test recover missing ledger + 7 test drawdown port QNA + 1 test config max_drawdown + 1 test dry-run default + 1 test zero-address intent + 5 test reconciliation spec).

## Tahap sekarang (2026-12-14)

- Fase: H-04 partial. Slice decimals/amount dan identitas/timing/limit sudah di `parse_intent`/`decide`; 353/22, live 79; port `DrawdownMonitor` QNA di risk-policy (belum di-wire ke gate; `policy.max_drawdown_bps` bisa diedit di config, contoh 1000 bps) + 2 fix first-run paper; full dev/release green, fmt/clippy/diff check clean.
- Open: H-04 full (registry/venue, chain binding/receiver/selector/token/route, ABI per-venue, slippage, preflight/live parity, multi-route); H-02 data/PnL aset; shipping/profit NO-GO.
- Integration/e2e rejection coverage sudah ditambah (2 test). Next: registry slice setelah keputusan owner (registry/oracle source, slippage policy, single vs multi-route).
- Verifikasi: `cargo test` 353/0 dev/release; live 79/0; risk-policy 30/0; executor 49/0; clippy/fmt/diff check clean. No commit/push; working tree dirty.
- Dokumen: CHANGELOG.md, docs/EVIDENCE.md, docs/plans/FLH-100-MASTER-PLAN.md, docs/evidence/H04-INTENT-VALIDATION-SPEC.md.

## Deskripsi

Flash Loan Hunter direncanakan sebagai **sistem multi-chain (EVM + Solana)** yang menemukan kandidat transaksi atomik DeFi, **mensimulasikan transaksi penuh**, dan **menolak** kandidat yang tidak memenuhi kebijakan net-profit dan batas risiko (fail-closed) — lalu, hanya setelah tahap validasi dan keputusan pendanaan/owner, dapat mengirim transaksi melalui signer yang dibatasi kebijakan (§3.1, §20).

**Pernyataan nilai yang dapat diuji** (§3.1, verbatim): *"Membantu mengidentifikasi dan mengevaluasi kandidat transaksi atomik dengan perhitungan biaya dan bukti simulasi yang dapat diaudit."* — **Bukan** "menghasilkan profit pasti".

## Gambar cara kerja

![Cara kerja — Flash Loan Hunter](docs/assets/flow-diagram.png)

Sumber interaktif: [docs/diagrams/flow-diagram.html](docs/diagrams/flow-diagram.html) — alur mengikuti blueprint §6.1 (diagram alur logis) + 11 komponen §6.3, layout phased vertical, termasuk panel AI Advisory Plane (read-only, tanpa jalur ke signer/key/submit) dan pita kill switch pada fase eksekusi.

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

Struktur target mengikuti blueprint §6.4 — **seluruh 22 paket sudah ada di disk dan terverifikasi build** (gerbang penuh 2026-11-22, lihat Status implementasi).

```text
flash-loan-hunter/
├── Cargo.toml                    # workspace — 22 package (20 crate + 2 apps)
├── README.md
├── CHANGELOG.md
├── AGENTS.md                     # verbatim §7.4
├── crates/                       # 20 crate
│   ├── domain/
│   ├── registry/
│   ├── ingestion/
│   ├── evm-engine/
│   ├── solana-engine/
│   ├── adapter-aave/
│   ├── adapter-balancer/
│   ├── adapter-uniswap-v2/
│   ├── adapter-uniswap-v3/
│   ├── adapter-kamino/
│   ├── adapter-solend/
│   ├── simulator/
│   ├── strategy/
│   ├── risk-policy/
│   ├── signing-interface/
│   ├── broadcaster/
│   ├── reconciliation/
│   ├── ai-advisory/
│   ├── telemetry/
│   └── live/                     # gated live/PLAN; 79 tests
├── apps/
│   ├── scanner/                  # read-only; default reject-all
│   └── executor/                 # disabled by default; 49 tests
├── tools/
│   └── flh-bridge/               # RPC/signer bridge; 5/5 tests (M-01 closed)
└── docs/
    ├── decisions/                # ADR-001-012 draft; ADR-013/014 setelah keputusan
    ├── evidence/                 # EVIDENCE, baseline, release/change record, work plan index
    ├── plans/                    # FLH-100-MASTER-PLAN.md
    ├── runbooks/                 # pause/kill/restart/recovery/rollback/incident (diperbarui)
    ├── protocol-registry/        # registry pilot/status (setelah T3.1)
    ├── assets/                   # banner.svg + banner.png
    └── diagrams/                 # flow-diagram.html (+ PNG)
```

## Status implementasi

Status per 2026-12-14: **prototype gated terverifikasi** — `cargo build/test/clippy/fmt --offline` lulus penuh (353 tests, 0 failed, 0 external dependency, 22 package). Status ini = fixture/offline/build gate; BUKAN verifikasi protokol/on-chain, audit, atau live (itu butuh ADR + bukti deployment + penutupan H-02..H-06). H-01 closed; M-01 closed.

| Komponen | Status (2026-12-14) |
|---|---|
| crates/domain | verified — 22 tests |
| crates/registry | verified — 9 tests |
| crates/ingestion | verified — 8 tests; fixture/replay offline only + consensus multi-sumber |
| crates/evm-engine | verified — 3 tests |
| crates/solana-engine | verified — 3 tests |
| crates/adapter-aave | verified — 10 tests; status Unsupported |
| crates/adapter-balancer | verified — 9 tests; Unsupported |
| crates/adapter-uniswap-v2 | verified — 9 tests; Unsupported |
| crates/adapter-uniswap-v3 | verified — 9 tests; Unsupported |
| crates/adapter-kamino | verified — 9 tests; Unsupported |
| crates/adapter-solend | verified — 9 tests; inactive s/d verifikasi deployment |
| crates/simulator | verified — 15 tests; fixture/accounting model |
| crates/strategy | verified - 11 tests; siklus same-venue + arbitrase lintas-venue (fixture) |
| crates/risk-policy | verified — 30 tests; drawdown port QNA (belum di-wire ke RiskGate) |
| crates/signing-interface | verified — 11 tests; no key |
| crates/broadcaster | verified — 8 tests; wired in runner via GuardedBridge (in-proses); restart via ledger (H-03) |
| crates/reconciliation | verified — 14 tests; fail-closed empty receipt -> MissingData; not wired to executor (H-02) |
| crates/ai-advisory | verified — 24 tests; read-only default |
| crates/telemetry | verified — 8 tests |
| crates/live | verified - 79 tests; gated live/PLAN path, no signing/broadcast |
| apps/scanner | verified — 4 tests; default policy fail-closed (reject-all) |
| apps/executor | verified - 49 tests; **disabled by default** (exit 2); H-01 closed; H-02..H-06 open; H-04 partial |

**Audit/status:** H-01 closed; H-02..H-06 terbuka; M-01 closed; M-02..M-12 terbuka/sebagian; shipping candidate dan profit-ready **NO-GO**. Lihat `docs/EVIDENCE.md`, `docs/plans/FLH-100-MASTER-PLAN.md`, dan `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md`.

## Roadmap, keputusan, kontrak

- **Master plan 100% / shipping candidate:** [docs/plans/FLH-100-MASTER-PLAN.md](docs/plans/FLH-100-MASTER-PLAN.md) — tahap 0-6, peta komponen/tugas, shipping candidate, profit-readiness.
- **Audit 2026-12-13:** [docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md](docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md) — H-01..H-06/M-01..M-12, baseline 270/22, current 319/22, drift docs.
- **Rencana renovasi live:** task-level ada di `docs/plans/FLH-100-MASTER-PLAN.md` (T1-T4 dan gate); file eksekusi internal tidak dipublikasikan.
- **Riset:** ringkasan/evidence di `docs/evidence/FLH-AUDIT-REPORT-2026-12-13.md`; raw research internal tidak dipublikasikan.
- **Work breakdown legacy 21 task FLH-01..FLH-21:** [docs/evidence/WORK-PLAN.md](docs/evidence/WORK-PLAN.md) (index + EVIDENCE §2; bukan source of truth).
- **Keputusan terbuka (ADR-001..012, status proposed):** [docs/decisions/ADR-001-012-DRAFT-PACK.md](docs/decisions/ADR-001-012-DRAFT-PACK.md); ADR-013/014 setelah owner approval.
- **Kontrak API antar-crate:** [docs/evidence/SPEC-CONTRACT.md](docs/evidence/SPEC-CONTRACT.md).
- **Template release manifest:** [docs/evidence/RELEASE-TEMPLATE.md](docs/evidence/RELEASE-TEMPLATE.md).
- **Release v0.1.0 historis:** [docs/evidence/RELEASE-0.1.0.md](docs/evidence/RELEASE-0.1.0.md) (207/21 skeleton; catatan rekonsiliasi 270/22).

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
| Flash Loan Hunter | Repositori ini — scanner kandidat transaksi atomik DeFi, fail-closed (gated prototype) | repositori ini |

Referensi lanskap (bukan afiliasi): [500 AI Agent Projects](https://github.com/ashishpatel26/500-AI-Agents-Projects) — koleksi kurasi publik 500 proyek AI agent, dipakai sebagai referensi pemetaan lanskap ekosistem AI-agent.

## Kredit (§21, verbatim)

Mulky Malikul Dhaher | mulkymalikuldhr@mail.com | Dhaher Labs | dhaher-labs@email.com

## Lisensi

LicenseRef-TBD — keputusan owner menunggu; seluruh hak cipta (c) 2026 Dhaher Labs s/d keputusan lisensi.

## Keyword

defi · flash-loan · arbitrage · mev · rust · solana · evm · simulation · risk-management · audit
