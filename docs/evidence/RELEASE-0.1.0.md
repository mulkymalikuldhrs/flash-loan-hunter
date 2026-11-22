# RELEASE v0.1.0 — Manifest (pola §18.2)

**Tanggal:** 2026-11-22 · **Status: skeleton release — TIDAK untuk operasi live.** Executor disabled by default; scanner policy default reject-all; tidak ada endpoint live; tidak ada key; tidak ada klaim profit/audit/on-chain.

| Field §18.2 | Nilai |
|---|---|
| Tag | `v0.1.0` (annotated) |
| Commit | `c9b83c61e29572e97ac0d6e059e02c87b5bdaa6b` (pinned pada tag; commit setelah tag hanya revisi dokumentasi) |
| Scope | Paket perencanaan (WORK-PLAN, ADR-001..012 draft, SPEC-CONTRACT, AGENTS.md) + workspace skeleton 19 crate + 2 apps + dokumentasi/assets |
| Toolchain | rustc/cargo **1.100.0** (`rust-toolchain.toml` channel=stable — pin versi eksak dijadwalkan FLH-V1) |
| Dependency lock | `Cargo.lock` tersimpan — 21 paket flh-*, **0 dependency eksternal** (offline-buildable, ENV-04) · sha256(Cargo.lock @ tag) = `89e5cc225d7fd882…` |
| Build env | sandbox lokal, `--offline`, edition 2021, `#![forbid(unsafe_code)]` di 21 lib/bin |
| Konfigurasi non-secret | 0 dep eksternal; `.cargo/config.toml` tanpa registry/network override; rustfmt + clippy `-D warnings` di-enforce; `.gitignore` anti-secret; **tidak ada nilai secret dalam konfigurasi** |
| Chain/protocol target | **none** — tidak ada chain, cluster, protocol, market, address, program ID, atau RPC/AI endpoint yang menjadi target release ini |
| Test evidence | `cargo test --offline` = **207 passed / 0 failed** · `cargo clippy --all-targets -- -D warnings` bersih (3 fix clone_on_copy oleh integrator) · `cargo fmt --check` bersih · **re-verifikasi 2026-11-22 dari `cargo clean` hasil identik** (build OK, 207/0, clippy/fmt bersih) |
| Behavioral evidence | `flh-executor` tanpa env → `EXECUTOR REFUSED: disabled-by-default` exit 2 (§6.4, FR-13) · `flh-scanner` default → reject-all fail-closed dengan alasan audit FR-10 |
| Compliance greps | 0 unsafe (hanya `forbid`), 0 network code, 0 secret, 0 live URL runtime, 0 fee hard-coded runtime, adapter semua `Unsupported` |
| Security findings/waivers | Tidak ada. Temuan lintas-agen transien (compile error saat penulisan paralel) sudah tervalidasi hilang oleh gerbang penuh |
| Change record | `CR-FLH-20261122-01`: inisialisasi repositori skeleton v0.1.0 · alasan: bootstrap per §6.4/§17.2 · dampak: lokal-saja, tidak ada efek jaringan/dana · owner: owner (akuisisi/resi belum diminta) · reviewer: integrator session · approval: **release lokal planning saja — approval apa pun di luar skeleton tetap owner-gated §10/§17.1** · rollback: `git revert`/checkout commit sebelumnya (tidak ada state eksternal) |
| Approver manusia | **Pending owner** untuk langkah apa pun setelah skeleton (pilot, live, push remote). Skeleton release ini = artefak planning lokal, diterbitkan di bawah mandat pengembangan berkelanjutan tanpa push |
| Artifact digest (sha256 @ commit tag, 16-hex) | Cargo.lock `89e5cc225d7fd882` · Cargo.toml `f0d22ad42198f64d` · AGENTS.md `2b9e518a1bda225b` · README.md `e1ce94ebcd2de81b` · CHANGELOG.md `bc71360255f8bd31` · RELEASE-TEMPLATE `f29ab1f6771bb87d` · WORK-PLAN `24ff9f3f52c89fee` · ADR-001-012 `ac3634166b29e92c` · SPEC-CONTRACT `8e7492bd3b572964` · banner.svg `dd72d5deed6b6ba6` · banner.png `7cba207e43cda424` · flow-diagram.png `03e3c9a5faeb4ba4` · flow-diagram.html `23117e22a99b8089` · (manifest ini sendiri tidak dapat mendigest dirinya; identitas = commit hash) |
| Provenance | FLASH-LOAN-HUNTER-BLUEPRINT.md **v0.4** (2026-11-22), sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3` — source of truth tunggal §12.13 |
| Non-goals | Verifikasi on-chain, adapter pilot, live ingestion, signing, staging — semua BLOCKED pada ADR (WORK-PLAN §10) |
