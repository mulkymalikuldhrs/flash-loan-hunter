# Rencana Model Proxy ala-OpenCode (untuk semua coding agent)

Status: MVP terimplementasi di `tools/model-proxy/` (crate Rust terpisah,
std-only, HTTP). Dokumen ini adalah rencana + batas MVP yang jujur.

## Tujuan
Satu endpoint lokal OpenAI-compatible (`http://127.0.0.1:20129/v1`) yang
bisa dipanggil semua coding agent, dengan:
- **Auto-detect**: saat start dan berkala, proxy mem-probe katalog
  (`GET /models`) semua upstream terkonfigurasi.
- **Auto-catalog**: `GET /v1/models` menggabungkan katalog semua upstream
  (dedupe per model id).
- **Auto-fallback saat lag/gagal**: timeout/HTTP 5xx/429/JSON rusak pada
  satu upstream → coba upstream berikutnya (error level-RPC dikembalikan
  apa adanya, tidak di-failover).
- **Round-robin**: urutan percobaan berotasi per request.
- **Daemon + Windows startup hidden**: tugas terjadwal ONLOGON menjalankan
  daemon tanpa jendela (`tools/model-proxy/install-startup.ps1`).
- **UI Rust minimal**: halaman status teks di `GET /` proxy (MVP ini);
  panel egui di `apps/ui` membaca `/health` adalah fase lanjutan.

## Arsitektur MVP (`tools/model-proxy`)
- Rust std-only (tanpa dependensi eksternal, sejalan kebijakan workspace):
  `TcpListener` + thread per koneksi + HTTP client manual via `TcpStream`.
- Konfigurasi: file JSON `model-proxy.json` (path via env
  `MODEL_PROXY_CONFIG`), atau default bawaan:
  listen `127.0.0.1:20129`, timeout 20000ms, satu upstream
  `9router` di `http://127.0.0.1:20128/v1` (kunci dari env
  `NINE_ROUTER_API_KEY` bila ada — nilai tidak pernah dicetak).
- Katalog di-cache 60 detik; kegagalan probe menaikkan fail-streak dan
  upstream dengan streak >= 3 dilewati sampai ada yang berhasil lagi.
- Auth proxy opsional: env `MODEL_PROXY_TOKEN` — bila diset, `/v1/*`
  wajib `Authorization: Bearer <token>`.
- **Batasan MVP (disengaja, tercatat):**
  - Hanya upstream `http://` (std-only tidak bisa TLS). Upstream https
    (mis. Unorouter/OpenRouter langsung) butuh keputusan dependensi TLS
    atau tetap lewat router lokal http (9Router) — jalur yang dipakai
    semua agent di mesin ini sekarang.
  - Respons di-buffer utuh (bukan streaming SSE frame-per-frame);
    klien streaming akan menerima payload utuh di akhir. Fase 2:
    forwarding chunked/SSE apa adanya.
  - Jalur Anthropic (`/v1/messages`, Claude Code native) belum diterjemahkan;
    proxy MVP melayani bentuk OpenAI (`/v1/chat/completions`, `/v1/models`).

## Integrasi per agent (setelah daemon jalan)
| Agent | Cara pakai proxy |
|---|---|
| OpenCode / DevEco | Tambah provider `baseURL=http://127.0.0.1:20129/v1`; model id dari katalog proxy. DevEco sudah berisi provider 9router+uno langsung (sesi sebelumnya) dan bisa ditambah provider proxy ini tanpa menghapusnya. |
| Codex | `[model_providers.proxy]` dengan `base_url` proxy + `env_key` token proxy bila diset. |
| Continue / Cursor dsb. | OpenAI-compatible custom base URL ke proxy. |
| Claude Code | Belum: butuh terjemahan Anthropic↔OpenAI (fase lanjutan, perlu keputusan cakupan). |

## Windows startup hidden
`tools/model-proxy/install-startup.ps1` mendaftarkan Scheduled Task
ONLOGON (tindakan PowerShell `-WindowStyle Hidden` menjalankan
`run.ps1`), restart-on-failure 3x. `-WhatIf` untuk pratinjau;
`-Uninstall` untuk melepas. Registrasi tidak dilakukan otomatis oleh
dokumen ini — jalankan skripnya secara sadar.

## Urutan fase lanjutan
1. SSE streaming passthrough + upstream HTTPS (keputusan dependensi TLS).
2. Terjemahan Anthropic Messages untuk Claude Code.
3. Panel status proxy di `apps/ui` (egui) membaca `/health`.
4. Persistensi kesehatan upstream antar-restart (saat ini in-memory).
