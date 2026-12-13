# RELEASE v0.1.0 — Manifest (historis + rekonsiliasi 2026-12-13)

**Tanggal:** 2026-11-22 · **Status: skeleton release — TIDAK untuk operasi live.** Executor disabled by default; scanner default reject-all; tidak ada endpoint live; tidak ada key; tidak ada klaim profit/audit/on-chain.

**Tag/commit:** `v0.1.0` → `c9b83c61e29572e97ac0d6e059e02c87b5bdaa6b`.
**Scope:** paket perencanaan (WORK-PLAN, ADR-001..012 draft, SPEC-CONTRACT, AGENTS.md) + workspace skeleton 19 crate + 2 apps + dokumentasi/assets.
**Toolchain:** rustc/cargo 1.100.0 (`rust-toolchain.toml` channel=stable; pin eksak dijadwalkan FLH-V1).
**Dependency lock:** `Cargo.lock` 21 paket `flh-*`, 0 dependency eksternal; sha256 @ tag `89e5cc225d7fd882…`.
**Test evidence:** 207 passed / 0 failed; clippy `-D warnings` bersih; fmt bersih; re-verified from `cargo clean` 2026-11-22.
**Behavioral evidence:** executor tanpa env → `EXECUTOR REFUSED: disabled-by-default` exit 2; scanner default reject-all fail-closed.
**Compliance greps:** 0 unsafe (hanya `forbid`), 0 network code, 0 secret, 0 live URL runtime, 0 fee hard-coded runtime; adapter semua `Unsupported`.
**Security findings/waivers:** tidak ada pada release skeleton; temuan lintas-agen transien sudah tervalidasi hilang.
**Change record:** `CR-FLH-20261122-01` — inisialisasi skeleton v0.1.0; lokal saja, tidak ada efek jaringan/dana.
**Approver manusia:** pending owner untuk langkah apa pun setelah skeleton (pilot, live, push remote).
**Artifact digest (16-hex):** Cargo.lock `89e5cc225d7fd882` · Cargo.toml `f0d22ad42198f64d` · AGENTS.md `2b9e518a1bda225b` · README.md `e1ce94ebcd2de81b` · CHANGELOG.md `bc71360255f8bd31` · RELEASE-TEMPLATE `f29ab1f6771bb87d` · WORK-PLAN `24ff9f3f52c89fee` · ADR-001-012 `ac3634166b29e92c` · SPEC-CONTRACT `8e7492bd3b572964` · banner.svg `dd72d5deed6b6ba6` · banner.png `7cba207e43cda424` · flow-diagram.png `03e3c9a5faeb4ba4` · flow-diagram.html `23117e22a99b8089`.
**Provenance:** blueprint v0.4 (2026-11-22), sha256 `993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3`.
**Non-goals:** verifikasi on-chain, adapter pilot, live ingestion, signing, broadcast, staging — semua BLOCKED/untested pada v0.1.0.

---

## Rekonsiliasi 2026-12-13 (document-only, no code change)

Pada 2026-12-13 build/clippy/fmt/exit-2/bridge dari HEAD `1cf825a4b5193842a2e2d48768a07331e42ee750` menghasilkan **270 passed / 0 failed / 22 package** (baseline; setelah penambahan test H-01 dan T1.1 journal, current **292/22**) (20 crate + 2 apps), 0 external dependency; executor default exit 2; bridge 3/4 (M-01 path ber-spasi). Ini **bukan** release baru: kode/tag v0.1.0 tidak diubah, dan repo belum commit/push. Artefak `README.md`, `CHANGELOG.md`, `docs/EVIDENCE.md` diperbarui ke 292/22; `docs/plans/FLH-100-MASTER-PLAN.md`, audit 2026-12-13, dan baseline ditambahkan. Status tetap: **shipping candidate NO-GO**, **profit-ready NO-GO**, H-01..H-06/M-01..M-12 terbuka/sebagian, tanpa signing/broadcast/on-chain/audit/profit claim.

**Catatan:** angka 207/21 dan 232/21 adalah historis v0.1.0; actual saat ini 292/22 (baseline 270/22). Don't confuse historical release with current state.
