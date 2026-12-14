# Rencana OpenCode Proxy (model OpenCode CLI untuk semua agent)

Status: **MVP terimplementasi** di `tools/opencode-proxy/` (crate Rust
terpisah, std-only). Pivot dari rencana awal: backend proxy adalah
**OpenCode CLI itu sendiri** (`opencode run`), bukan upstream HTTP langsung.
Proxy `tools/model-proxy` yang sudah ada tetap dipertahankan sebagai jalur
langsung-ke-upstream; keduanya bisa hidup berdampingan di port berbeda.

## Arsitektur MVP
- Endpoint OpenAI-compatible di `127.0.0.1:20130`:
  `GET /v1/models`, `POST /v1/chat/completions` (+`/v1/completions`), `GET /health`, `GET /` status teks.
- **Auto-catalog**: gabungan (1) provider+model terkonfigurasi di
  `~/.config/opencode/opencode.json`, (2) cache katalog lokal OpenCode
  (`~/.cache/opencode/models.json`) terbatas pada provider yang sama —
  tanpa menjalankan `opencode models` (perintah itu teramati hang >300s
  di mesin ini saat refresh jaringan; timeout-probe CLI adalah fase lanjut).
  Cache katalog 60 detik.
- **Delegasi**: request chat diterjemahkan menjadi satu prompt
  (`role: content` per pesan, maks 24000 char) lalu dijalankan sebagai
  `opencode run --pure --format json --dir <tmp kosong> -m <provider/model> <prompt>`
  tanpa `--auto` (izin tool ditolak, perubahan file terkurung di dir tmp).
  Output JSON events diparse (`type:text` → teks jawaban; `step_finish`
  → usage token). Timeout per percobaan via thread + cancel flag + `kill`.
- **Auto-fallback**: bila model yang diminta gagal (error event 429/timeout/
  exit bukan-nol), proxy mencoba model `:free` berikutnya dari katalog
  secara round-robin (maks 3 percobaan total) sebelum menyerah.
- **Auth**: opsional `OPENCODE_PROXY_TOKEN` (Bearer) untuk `/v1/*`.
- **Daemon + Windows startup**: `tools/opencode-proxy/run.ps1` (launcher,
  dipakai shortcut Desktop) dan `install-startup.ps1` (Scheduled Task ONLOGON
  hidden, `-WhatIf` terverifikasi — registrasi manual oleh pemilik).
- **UI Rust minimal**: halaman status teks `GET /` (MVP). Panel egui di
  `apps/ui` membaca `/health` adalah fase lanjutan dengan skema JSON yang sama.

## Batasan MVP (tercatat jujur)
- Bukan streaming: jawaban utuh dikembalikan sekaligus (`stream:true`
  diabaikan secara konten — tetap satu respons lengkap).
- Tool-calling dari agent pemanggil tidak diteruskan; delegasi
  `opencode run` berjalan tanpa persetujuan tool, jadi jawabannya murni teks.
- Claude Code (Anthropic Messages) belum bisa memakai proxy ini langsung
  tanpa lapisan terjemahan protokol (fase lanjutan).
- Model `combo`/`MIXTURE` pada 9Router bisa meneruskan ke upstream berbayar;
  hanya id beralias `:free` yang gratisnya terkonfirmasi dari katalog.

## Integrasi agent
| Agent | Status |
|---|---|
| DevEco Code | Provider `opencode-proxy` ditambahkan bersama provider langsungnya; model default tidak diubah |
| OpenCode | Backend-nya sendiri — tidak perlu proxy |
| Codex / Continue / Cursor | Tinggal arahkan OpenAI-compatible base URL ke `http://127.0.0.1:20130/v1` (konfigurasi per agent oleh pemilik) |
| Claude Code | Menunggu terjemahan Anthropic (fase lanjutan) |
