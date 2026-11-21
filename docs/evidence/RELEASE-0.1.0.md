# RELEASE v0.1.0 — Manifest (pola §18.2)

**Tanggal:** 2026-11-22 · **Status: skeleton release — TIDAK untuk operasi live.** Executor disabled by default; scanner policy default reject-all; tidak ada endpoint live; tidak ada key; tidak ada klaim profit/audit/on-chain.

| Field | Nilai |
|---|---|
| Tag | `v0.1.0` (annotated) |
| Commit | lihat `git rev-parse v0.1.0^{commit}` — commit terkunci pada tag |
| Scope | Paket perencanaan (WORK-PLAN, ADR-001..012 draft, SPEC-CONTRACT, AGENTS.md) + workspace skeleton 19 crate + 2 apps + dokumentasi/assets |
| Toolchain | rustc/cargo **1.100.0** (`rust-toolchain.toml` channel=stable — pin versi eksak dijadwalkan FLH-V1) |
| Dependency lock | `Cargo.lock` tersimpan — 21 paket flh-*, **0 dependency eksternal** (offline-buildable, ENV-04) |
| Build env | sandbox lokal, `--offline`, edition 2021, `#![forbid(unsafe_code)]` di 21 lib/bin |
| Test evidence | `cargo test --offline` = **207 passed / 0 failed** · `cargo clippy --all-targets -- -D warnings` bersih (3 fix clone_on_copy oleh integrator) · `cargo fmt --check` bersih |
| Behavioral evidence | `flh-executor` tanpa env → `EXECUTOR REFUSED: disabled-by-default` exit 2 (§6.4, FR-13) · `flh-scanner` default → reject-all fail-closed dengan alasan audit FR-10 |
| Compliance greps | 0 unsafe (hanya `forbid`), 0 network code, 0 secret, 0 live URL runtime, 0 fee hard-coded runtime, adapter semua `Unsupported` |
| Findings/waiver | Tidak ada. Temuan lintas-agen transien (compile error saat penulisan paralel) sudah tervalidasi hilang oleh gerbang penuh |
| Non-goals | Verifikasi on-chain, adapter pilot, live ingestion, signing, staging — semua BLOCKED pada ADR (WORK-PLAN §10) |
| Rollback | `git revert`/checkout ke commit sebelumnya; tidak ada state eksternal |
| Blueprint | FLASH-LOAN-HUNTER-BLUEPRINT.md v0.4, sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3` |
