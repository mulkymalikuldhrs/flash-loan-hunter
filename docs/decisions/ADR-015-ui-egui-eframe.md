# ADR-015 — UI full-Rust (egui/eframe) dan pelarangan dependency pada crate inti

**Status:** Accepted (owner setuju 2026-12-13). Scaffold `apps/ui` (egui 0.29, workspace terpisah) sudah dibangun & diverifikasi.
**Tanggal:** 2026-12-13.
**Keputusan:** UI akan dibangun dengan **egui/eframe** (native, murni Rust) sebagai crate
`apps/ui` terpisah. Crate inti (`crates/*` + executor/scanner) tetap **zero-dependency/offline**.
UI adalah satu-satunya konsumen dependency GUI + parser TOML.

**Konteks**
- Blueprint v0.4 & RELEASE menekankan workspace zero-dependency (ENV-04) dan build `--offline`.
- Permintaan owner: UI full-Rust, mudah dikonfigurasi, semua Rust, AI agent-driven.
- egui/eframe dan `toml` adalah dependency eksternal (crates.io). Akses crates.io tersedia
  (periksa 2026-12-13), tetapi menambah dependency dan mengubah `Cargo.lock`.

**Keputusan teknis**
1. Tambah crate `apps/ui` sebagai **workspace terpisah** (bukan member workspace inti), dengan
   dependensi `eframe`, `egui`, `toml`. Workspace inti tetap **zero-dependency/offline** dan
   `cargo test --offline --locked` tidak berubah.
2. `apps/ui` hanya membaca/menampilkan konfigurasi (`flh.toml`), memuat ulang (hot-reload),
   dan menampilkan status paper. UI **tidak** menandatangani/mengirim/ubah limit/key.
3. Crate inti tidak berubah dependensinya; gate `--offline --locked` untuk crate inti tetap berlaku.
   Build UI memakai jaringan untuk resolve dependency (sekali), lalu lock disimpan.
4. Secret tetap referensi (`env:`/`keychain:`); UI menampilkan referensi, bukan nilai.

**Alasan**
- egui/eframe: native full-Rust, cepat, cocok dashboard real-time, distil tanpa web stack.
- Memisah crate UI: inti tetap ringan/offline; UI bisa di-development/di-build terpisah.

**Konsekuensi**
- `Cargo.lock` bertambah (eframe tree); `--locked` untuk seluruh workspace perlu lock baru.
- Disk C dipakai untuk compile GUI (cek free space).
- Konvensi "zero-dependency" berlaku untuk crate inti, bukan untuk `apps/ui` (dokumentasikan).

**Kontra/trade-off**
- Build UI lebih berat; tidak semua orang butuh GUI (CLI tetap ada).
- Versi eframe harus kompatibel dengan rustc 1.100; pin versi di `apps/ui/Cargo.toml`.

**Keputusan terhubung:** ADR-013 (live execution), ADR-014 (pilot scope) tetap terpisah;
live tetap NO-GO sampai ADR/approval/funding/signer. UI paper/dashboard only.

**Rollback:** hapus crate `apps/ui` + baris member + revert `Cargo.lock`; crate inti tidak terpengaruh.