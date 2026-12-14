# Security pointer (paper scope)

Threat model lengkap (S1–S33) berada di luar repo ini (keputusan owner,
dirujuk master plan T0.3). Folder ini hanya pointer + peta cakupan yang
bisa diverifikasi dari kode saat ini — bukan pengganti threat model/audit.

## Kontrol yang terverifikasi di kode
| Kontrol | Lokasi | Bukti |
|---|---|---|
| Tanpa key di Rust; signer proses terpisah | `crates/live`, `crates/signing-interface` | `NoopSigner` selalu `Disabled`; bridge JSON-lines |
| Bridge: whitelist metode, https/host allowlist wajib, userinfo ditolak, multi-RPC failover allowlist | `tools/flh-bridge/bridge.mjs` | 11 test `bridge.test.mjs` |
| Dry-run default aman | `apps/executor/src/runner.rs` `parse_dry_run` | unset/invalid → dry-run/tolak |
| Kill switch re-read per siklus | `apps/executor/src/runner.rs` `fresh_kill_switch` | uji file kontrol di `guard.rs` |
| Fail-closed limits (None → reject) | `flh-risk-policy`, `flh-live::decide` | uji missing-limit per field |
| Redaksi log | `flh-telemetry::Redactor` (dipakai runner untuk error/ID) | uji redactor |
| Tanpa float di logika uang; tanpa unsafe | `flh-domain::Amount`, `#![forbid(unsafe_code)]` | grep + clippy `-D warnings` |

## Yang belum (butuh owner / audit independen)
- Nilai allowlist host, alamat venue/token terverifikasi, oracle. (H-04)
- Sumber data delta/PnL aset + kebijakan numeraire. (H-02)
- Audit eksternal, load/fuzzing sinyal, rotasi secret & on-call named owner.
  Field bernama owner/on-call sengaja dibiarkan placeholder di runbook —
  jangan diisi karangan.
