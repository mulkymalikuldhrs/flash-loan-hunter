# RELEASE MANIFEST — Template (FLH)

**Status:** TEMPLATE. Semua nilai **TBD** sampai ada rilis nyata yang disetujui owner. Template ini menunjuk blueprint v0.4 §18.2/§10 dan `docs/plans/FLH-100-MASTER-PLAN.md`; ia **tidak** membuat aturan baru dan bukan bukti rilis apa pun.

**Sumber:** blueprint v0.4 §18.2, §10, §18.2 change record; master plan §8.
**Larangan:** tidak boleh memuat private key, API key, seed phrase, credential, data personal yang tidak diperlukan, atau payload sensitif (R9). Release dengan bidang TBD **tidak sah** dianggap rilis. Tidak ada publish/deploy/mainnet/penyalinan kredensial dalam template ini.

---

## 0. Identitas rilis

| Field | Nilai |
|---|---|
| Nama/tag rilis | TBD |
| Commit (full sha) | TBD |
| Tag + annotasi | TBD |
| Tanggal rilis (UTC / WIB) | TBD |
| Change record ID terkait | TBD |
| Approver manusia (owner) | TBD |

## 1. Source & dependency

| Field | Nilai |
|---|---|
| Repository / commit yang di-build | TBD |
| Dependency lock (Cargo.lock) — sha256 | TBD |
| Perubahan dependency vs rilis sebelumnya | TBD |
| Advisory scan (cargo-audit) — versi/tanggal | TBD |

## 2. Toolchain & build environment

| Field | Nilai |
|---|---|
| rustc/cargo versi persis (channel) | TBD |
| rust-toolchain pin | TBD |
| OS / CI runner / image digest | TBD |
| Flag build (profile, features, `--offline`, `--locked`) | TBD |
| Build environment separation (dev/staging/prod) | TBD |

## 3. Target & konfigurasi non-secret

| Field | Nilai |
|---|---|
| Chain/protocol target (chain-id/cluster) | TBD |
| Versi kontrak registry / deployment terverifikasi | TBD |
| Konfigurasi non-secret (path/digest/versi; tanpa nilai secret) | TBD |
| Feature flag / adapter aktif + status verifikasi | TBD |

## 4. Bukti pengujian

| Field | Nilai |
|---|---|
| Test unit/property/fuzz/replay/fork + versi | TBD |
| Hasil + timestamp + lokasi evidence mentah | TBD |
| Gate §10 / AC §19 yang lulus (dengan bukti) | TBD |
| Gate yang TIDAK lulus/dikecualikan + alasan | TBD |

## 5. Keamanan

| Field | Nilai |
|---|---|
| Security findings + status (open/fixed/waived) | TBD |
| Waiver + approver + kadaluarsa | TBD |
| Audit scope / reviewer independen | TBD |
| Threat model yang dirujuk | TBD |

## 6. Artefak & provenance

| Field | Nilai |
|---|---|
| Artifact digest (sha256 per artefak) | TBD |
| Provenance/attestation (mis. SLSA) bila tersedia | TBD |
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

- [ ] Semua field di atas terisi (bukan TBD) dan punya bukti yang diverifikasi.
- [ ] Change record §18.2 terisi: ID/tanggal, alasan, diff, dampak ekonomi-keamanan-operasi, owner, reviewer, data/sumber, tes, approval, target release, rollback, waktu efektif.
- [ ] Gate §10 terpenuhi dan terekam; tidak ada klaim tanpa bukti.
- [ ] Scan secret: tidak ada secret di manifest/log/artefak (R9).
- [ ] Persetujuan rilis owner terekam (§10; tanpa persetujuan manusia tidak ada merge/deploy/live promotion).
- [ ] Non-goals eksplisit: tidak live/production/mainnet/audited/profit unless evidence.
- [ ] Tidak ada publish/deploy/mainnet/secret rotation/penyalinan kredensial dalam rilis lokal ini.
