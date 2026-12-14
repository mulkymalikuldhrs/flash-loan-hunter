---
name: flh-operator
description: Operate and verify Flash Loan Hunter in paper/offline mode via the flh launcher and cargo gates. Use for FLH build/test/paper/preflight/scanner/bridge work. Never for live trading, keys, or autonomous execution.
tags: [flash-loan-hunter, flh, paper, offline, rust, bridge]
---

# FLH Operator (paper/offline only)

## Trigger
- User asks to run, test, verify, or demo Flash Loan Hunter locally.
- Work on `crates/*`, `apps/executor`, `apps/scanner`, `tools/flh-bridge`, or `apps/ui` in this repo.

## Hard boundaries (non-negotiable)
- Never read/use/print private keys, seeds, credentials, or `.env` values. Signer material stays outside the agent in a separate process the owner operates.
- Never sign, send, or broadcast live/testnet transactions. Default executor must exit 2; `FLH_DRY_RUN` unset means dry-run.
- Never invent owner values: venue/token addresses, RPC/oracle providers, risk limits (bps/amounts), approval ids. Missing = fail-closed.
- Never claim profit/live/shipping readiness. Paper numbers are simulated fixtures.
- Git commit/push only when the owner explicitly instructs it in the current request; review `git diff` first, no force-push.

## Entry points (prefer launcher)
- Windows: `.\flh.ps1 status|gate|test|release|clippy|fmt|bridge|scanner|preflight|paper|ui|uidump`
- Git Bash: `./flh.sh status|gate|test|release|clippy|fmt|bridge|scanner|preflight|paper|ui|uidump`
- Direct cargo (add `~/.cargo/bin` to PATH first if `cargo` is not found):
  `cargo test --offline --locked`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo fmt --all -- --check`

## Workflows
### Verify (minimum before any "done" claim)
1. `.\flh.ps1 gate` (dev+release test, clippy, fmt, bridge) — or the cargo equivalents above plus `node --test tools/flh-bridge/test/bridge.test.mjs`.
2. `.\flh.ps1 paper` — expect `LIVE PLAN ... (tidak ditandatangani)`, exit 0, ledger with `planned`+`planned_result`.
3. Clean-env default: unset `FLH_*` env, run executor without flags — expect exit 2.
4. Preflight without config: expect NOT READY (fail-closed). With paper fixture: `--preflight-intent <file>` parity check.

### Paper demo details
- Launcher generates fixtures under `%TEMP%\flh-paper` (`flh.ps1`) — fake bridge answers only chain_id/address/nonce, no network.
- Two candidates (`paper-cand-1/2`) exercise the loop; ledger lock (`<ledger>.lock`) blocks a second concurrent instance.

### UI (separate workspace)
- `apps/ui` is its own Cargo workspace (egui), excluded from root gates. Verify with `cargo test --offline --manifest-path apps/ui/Cargo.toml` and headless `--dump config/flh.example.toml`.
- UI is paper-only: no sign/send controls, secret references only (never values).

## Completion criteria
Report exact commands run + exits, files changed, and explicitly what was NOT run/verified. If a gate cannot run, say UNVERIFIED — never upgrade a subagent/self-report to "ready".
