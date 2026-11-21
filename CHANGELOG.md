# Changelog — Flash Loan Hunter (artefak repositori)

Format: Keep a Changelog (ringkas). Bahasa Indonesia.

**Ruang lingkup changelog:** file ini HANYA melacak artefak repositori. Kebijakan changelog proyek tetap pada blueprint v0.4 §22 (entri 0.1–0.4) — source of truth tunggal per §12.13. Entri di bawah tidak mengubah kebijakan blueprint dan tidak membuat aturan baru (R8).

## [Unreleased]

### Planned — BLOCKED menunggu keputusan owner (ADR)

- Adapter pilot (satu chain, satu protocol/market, satu strategi) — **BLOCKED** menunggu ADR-002/003 (+ verifikasi deployment on-chain).
- Live ingestion — **BLOCKED** menunggu ADR-008 (allowlist provider RPC/AI oleh owner). Sampai itu: ingestion hanya fixture/replay offline.

## [0.1.0] - 2026-11-22

### Added

- Paket perencanaan: `docs/evidence/WORK-PLAN.md` (work breakdown 21 task + ledger), `docs/decisions/ADR-001-012-DRAFT-PACK.md` (12 keputusan terbuka, status proposed), `docs/evidence/SPEC-CONTRACT.md` (kontrak API antar-crate), `AGENTS.md` (verbatim §7.4).
- Workspace skeleton 19 crate + 2 apps (FLH-02) per struktur §6.4 — status build: **UNVERIFIED-NO-TOOLCHAIN (ENV-01)**.
- Dokumentasi & aset: `README.md`, `docs/assets/banner.svg` + `docs/assets/banner.png` (banner animasi SMIL + fallback statis), `docs/diagrams/flow-diagram.html` + `docs/assets/flow-diagram.png` (diagram alur §6.1/§6.3), `docs/evidence/RELEASE-TEMPLATE.md` (template release manifest §18.2).
- Cron konsolidasi (ENV-02, kuota cron terbatas): `flh-driver-6h` (driver task), `flh-audit-daily` (audit kepatuhan R1–R10), `flh-progress-daily` (digest progres).

### Catatan kejujuran

- **Semua build/test UNVERIFIED-NO-TOOLCHAIN (ENV-01)** — toolchain Rust (cargo/rustc) absen di lingkungan kerja; tidak ada gerbang yang dihitung lulus. Tidak ada klaim audit, uji, deployment, ataupun profit.
- Keputusan angka ambang, chain/venue/strategi, provider, signer, dan pendanaan tetap menunggu owner (WORK-PLAN §10; ADR pack) — agen tidak mengisinya.
