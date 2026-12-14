# UI Layout & Design — FLH Dashboard (Full Rust/egui)

Status: spesifikasi layout dari implementasi `apps/ui` yang ada
(workspace terpisah dari root; ADR-015). Dokumen ini mencatat yang
**sudah ada** dan yang **direncanakan** secara terpisah — jangan baca
bagian rencana sebagai fitur yang sudah jalan.

## Prinsip desain (mengikat)
1. Paper-only: tidak ada tombol sign/send/submit/approve di UI, selamanya.
2. Tanpa field secret: secret hanya boleh tampil sebagai referensi
   (`env:...`, `keychain:...`), tidak pernah sebagai nilai yang bisa diedit.
3. Banner mode paper selalu terlihat (panel bawah).
4. Fail-closed terbaca: kill switch tak terkonfigurasi selalu ditampilkan
   sebagai ENGAGED/not-configured, bukan sebagai hijau.
5. UI tidak mengubah limit executor secara diam-diam: satu-satunya jalur
   tulis adalah editor config paper + field settings terbatas di bawah,
   selalu lewat Validate/Save eksplisit.

## Layout yang sudah terimplementasi (`apps/ui/src/main.rs`)
- Header: judul, path config, status muat/refresh terakhir.
- Panel tengah (scroll vertikal), grup collapsible berurutan:
  `app` → `executor` → `bridge` → `risk` → `settings: risk drawdown (paper)`
  → `ui` → `ai` → `system (kill switch & ledger)` → `editor konfigurasi (paper)`.
- Panel bawah: banner `MODE: paper (dry-run)…`.
- Perilaku: auto-refresh 2 detik (config + tail ledger), repaint 1 detik,
  editor TOML multiline dengan Validate/Save/Reload, mode headless
  `--dump <config>` untuk smoke test tanpa GUI.
- Settings yang bisa diedit saat ini: `risk.max_drawdown_bps`
  (field angka + validasi 1..=10000 + Terapkan/Save). Field risk lain
  saat ini tampil read-only dan diedit lewat editor TOML.

## Rencana lanjutan (belum diimplementasikan)
- Field settings terikat untuk `max_slippage_bps` dan `freshness_limit_ms`
  (pola sama seperti drawdown: parse→validasi rentang→serialize→Save).
- Panel registry/venue read-only dari `docs/protocol-registry/` bila
  registry riil tersedia (saat ini belum ada data venue live).
- Tabel ledger paper dengan filter intent_id (saat ini tail teks mentah).
- Indikator preflight 16 cek sebagai ringkasan PASS/FAIL (saat ini hanya
  kill status + isi config yang ditampilkan).

## Verifikasi UI
- `cargo test --offline --manifest-path apps/ui/Cargo.toml` (3 test:
  contoh config paper valid, klasifikasi kill fail-closed,
  set_risk_drawdown insert/update).
- `cargo run --offline --manifest-path apps/ui/Cargo.toml -- --dump config/flh.example.toml`
  (headless; tidak butuh display).
- UI adalah workspace terpisah: kegagalan build UI tidak boleh menimpa
  klaim gate root, dan sebaliknya.
