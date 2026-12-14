# SKILLS.md — Flash Loan Hunter untuk AI Agent

Peta skill/CLI yang bisa dipanggil agent di repo ini. Skill yang benar-benar
terdaftar untuk OpenCode sesi ini ada di `.opencode/skills/`. File ini adalah
indeks manusia/agent bila skill loader tidak tersedia — jangan mengklaim skill
eksternal yang tidak terdaftar.

| Skill / permukaan | Lokasi | Untuk apa | Batas |
|---|---|---|---|
| `flh-operator` | `.opencode/skills/flh-operator/SKILL.md` | Operasi & verifikasi paper/offline (gate, paper demo, preflight, scanner, bridge, UI) | Tanpa key/live/push tanpa instruksi eksplisit sesi berjalan |
| Launcher CLI | `flh.ps1` (Windows), `flh.sh` (Git Bash) | Satu pintu: `status build test release gate clippy fmt bridge scanner preflight paper ui uidump` | Paper/offline; `paper` memakai fake bridge lokal di `%TEMP%` |
| Executor CLI | `apps/executor` (`flh-executor`) | `--preflight`, `--preflight-intent <file>`, `--live` (gated) | Default exit 2; dry-run bila `FLH_DRY_RUN` tidak diset ke `0/false` eksplisit |
| Scanner CLI | `apps/scanner` (`flh-scanner`) | Laporan kandidat fixture read-only | Tidak pernah sign/send |
| Bridge test | `tools/flh-bridge/test/bridge.test.mjs` | Uji bridge Node dengan fake RPC/signer lokal | Tidak ada network eksternal |
| UI dump | `apps/ui` (`flh-ui -- --dump <config>`) | Status config paper headless | Workspace terpisah; bukan gate root |

## Cara agent memanggil (contoh aman)
```powershell
.\flh.ps1 gate        # test dev+release, clippy, fmt, bridge
.\flh.ps1 paper       # demo dry-run 2 kandidat (fake bridge, tanpa network)
.\flh.ps1 preflight   # checklist 16 cek (tanpa config pemilik: NOT READY)
```
```bash
./flh.sh gate
./flh.sh paper
./flh.sh preflight path/to/intent.jsonl   # intent path sebagai argumen kedua
```

## Yang TIDAK disediakan sebagai skill
- Penandatanganan/pengiriman live, manajemen private key, pemilihan venue/RPC/oracle,
  dan perubahan angka risiko — semuanya keputusan pemilik di luar agent
  (lihat `AGENTS.md` batas keras dan `docs/plans/FLH-FINALIZATION-2026-12-14.md`).
