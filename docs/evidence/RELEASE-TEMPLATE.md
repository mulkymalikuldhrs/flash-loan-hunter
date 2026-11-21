# RELEASE MANIFEST — Template (seed FLH-19)

**Status:** TEMPLATE — semua nilai **TBD** sampai ada rilis nyata yang disetujui owner. Template ini menunjuk blueprint v0.4 §18.2 dan §10; ia **tidak membuat kebijakan baru** (§12.13, R8) dan bukan bukti rilis apa pun.

**Sumber:** blueprint v0.4 §18.2 ("Release manifest menghubungkan commit/tag, dependency lock, toolchain, build environment, konfigurasi non-secret, chain/protocol target, test evidence, security findings/waivers, artifact digest, dan provenance bila tersedia.") + §10 (release gates) + §18.2 (change record).

> Larangan: dokumen ini **tidak boleh** berisi private key, API key, seed phrase, credential, data personal yang tidak diperlukan, atau payload sensitif (§18.2, R9). Release dengan bidang yang masih TBD **TIDAK SAH** dianggap rilis.

---

## 0. Identitas rilis

| Field | Nilai |
|---|---|
| Nama/tag rilis | TBD |
| Commit (full sha) | TBD |
| Tag + annotasi | TBD |
| Tanggal rilis (UTC / WIB) | TBD |
| Change record ID terkait (§18.2) | TBD |
| Approver manusia (owner; §10 — tanpa approval tidak ada rilis) | TBD |

## 1. Source & dependency

| Field | Nilai |
|---|---|
| Repository / commit yang di-build | TBD |
| Dependency lock (Cargo.lock) — digest sha256 | TBD |
| Perubahan dependency vs rilis sebelumnya | TBD |
| Advisory scan (cargo-audit) — versi & tanggal | TBD |

## 2. Toolchain & build environment

| Field | Nilai |
|---|---|
| rustc / cargo versi (persis, channel) | TBD |
| rust-toolchain pin | TBD |
| OS / CI runner / image digest | TBD |
| Flag build (profile, features, `--locked`) | TBD |
| Build environment separation (dev/staging/prod) | TBD |

## 3. Target & konfigurasi non-secret

| Field | Nilai |
|---|---|
| Chain/protocol target (chain-id / cluster) | TBD |
| Versi kontrak registry / deployment terverifikasi | TBD |
| Konfigurasi non-secret (path/digest/versi; tanpa nilai secret) | TBD |
| Feature flag / adapter aktif + status verifikasi | TBD |

## 4. Bukti pengujian

| Field | Nilai |
|---|---|
| Test yang dijalankan (unit/property/fuzz/replay/fork) + versi | TBD |
| Hasil + timestamp + lokasi evidence mentah | TBD |
| Gate §10 / AC §19 yang lulus (dengan bukti) | TBD |
| Gate yang TIDAK lulus / dikecualikan + alasan | TBD |

## 5. Keamanan

| Field | Nilai |
|---|---|
| Security findings + status (open/fixed/waived) | TBD |
| Waiver + approver + tanggal kadaluarsa | TBD |
| Audit scope / reviewer independen | TBD |
| Threat model yang direferensikan | TBD |

## 6. Artefak & provenance

| Field | Nilai |
|---|---|
| Artifact digest (sha256, per artefak) | TBD |
| Provenance / attestation (mis. SLSA) bila tersedia | TBD |
| Signer identitas attestation (bukan key!) | TBD |

## 7. Rollback & efektivitas

| Field | Nilai |
|---|---|
| Rencana rollback/disable (langkah eksplisit) | TBD |
| Owner rollback | TBD |
| Waktu efektif rilis | TBD |
| Kondisi yang memicu rollback otomatis/kill switch | TBD |

---

## Checklist sebelum manifest dianggap lengkap

- [ ] Semua bidang di atas terisi (bukan TBD) dan memiliki bukti yang dapat diverifikasi.
- [ ] Change record §18.2 terisi: ID/tanggal, alasan, diff, dampak ekonomi-keamanan-operasi, owner, reviewer, data/sumber, tes, approval, release target, rollback, waktu efektif.
- [ ] Release gates §10 terpenuhi dan terekam; tidak ada klaim tanpa bukti.
- [ ] Scan secret: tidak ada secret di manifest, log, atau artefak (R9).
- [ ] Persetujuan rilis oleh owner terekam (§10; tanpa persetujuan manusia tidak ada merge/deploy/live promotion).
