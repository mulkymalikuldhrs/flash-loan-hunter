# flash-loan-hunter

A Rust workspace for a multi-chain flash-loan **candidate scanner**, with a policy-gated executor
that refuses to run by default. No key material lives in this repository, signing is not
implemented, and nothing here claims the project can trade or is profitable.

![The executor refusing to start, its 14-item preflight, and the test run](docs/images/executor.png)

<sub>
`./target/debug/flh-executor`, then `--preflight`, then `cargo test --offline`, captured
2026-11-26. The refusal is the default path, not a broken build: 13 of 14 preflight checks fail
because no operator config, approval, signer or RPC allowlist exists yet. The one check that passes
is the kill switch reading `disengaged`.
</sub>

## What is in the tree

- 20 crates under `crates/`, 2 binaries under `apps/` (`scanner`, `executor`).
- Zero external dependencies: `Cargo.lock` resolves only the workspace's own `flh-*` packages, so
  every command below works offline.
- A gated live path: `apps/executor --live` plus `crates/live` and `tools/flh-bridge`. It builds
  EIP-1559 transactions and delegates RPC and signing to a separate bridge process. Dry-run is the
  default.
- `docs/EVIDENCE.md` — the work plan, the 0.1.0 record and live-readiness decisions.
- `.gitlab-ci.yml` with a verify job: test, clippy, fmt, executor gate.

```
apps/executor/        the only binary that could ever act; refuses unless fully armed
apps/scanner/         candidate discovery, read-only
crates/live/          transaction building for the gated path
crates/risk-policy/   limits, allowlists, approval and kill-switch checks
crates/*              chain adapters, math, decoding, storage, telemetry
tools/flh-bridge/     out-of-process signer/RPC boundary
docs/                 evidence, blueprint, ADRs
docs/images/          screenshots captured from this build
```

## Build and test

Rust 1.100.0 (pinned in `rust-toolchain.toml`). No network needed.

```bash
cargo test --offline                                     # 270 passed, 0 failed
cargo clippy --offline --all-targets -- -D warnings      # clean
cargo fmt --all -- --check                               # clean
```

The test count above is from the run in the screenshot on 2026-11-26; the README previously said
232, which was the count on 2026-11-25 before the current test additions.

## The executor's default posture

```bash
cargo run --offline -p flh-executor                  # exit 2, refused
cargo run --offline -p flh-executor -- --preflight   # exit 2, 13 of 14 checks fail
```

Activation requires all three of:

| Variable | Meaning |
| --- | --- |
| `FLH_EXECUTOR_CONFIG` | operator file: limits, approval, signer, RPC allowlist |
| `FLH_EXECUTOR_ENABLE` | explicit flag (`1`/`true`/`yes`/`on`) |
| `FLH_KILL_SWITCH` | path to the control file |

Without `FLH_KILL_SWITCH` the executor refuses even when the config and flag are present.

```
engaged <reason>            # every decision rejected
disengaged <approver note>  # a note is mandatory
```

An empty, unreadable or unrecognised control file counts as **engaged**. `--preflight` prints the
14-item checklist and exits `0` only when every item passes.

The checklist covers the things that usually go wrong when a bot is armed: net-profit floor, gas
ceiling, daily loss limit, slippage cap, data freshness, an unexpired owner approval, an external
signer, an allowlisted RPC endpoint and the kill switch. It checks that they are *configured*, not
that they are good numbers — that is the operator's decision, recorded in the config.

## Status, plainly

| Claim | State |
| --- | --- |
| Builds, tests, clippy, fmt on Linux | yes, offline, 2026-11-26 |
| Scanner produces candidates | yes, against fixtures |
| Executor sends a transaction | **no** — signing and broadcasting are not implemented |
| `NoopSigner` | always refuses |
| Broadcaster | in-memory mock only |
| Any chain, RPC endpoint or contract contacted | never in this repository's checks |
| Deployment, audit, on-chain verification, profit | not claimed |
| Protocol adapters | `Unsupported` until an ADR and deployment verification exist |

The live path is deliberately a skeleton: it computes what it *would* send, hands the payload to a
bridge capable of signing, and stops. The bridge is where an operator would put a KMS or hardware
wallet; this repo ships no implementation of one.

## Configuration

Read from the environment and a plain `key = value` file. Values are never printed by the binaries.

```
FLH_EXECUTOR_CONFIG   path to the operator config
FLH_EXECUTOR_ENABLE   explicit activation flag
FLH_KILL_SWITCH       kill-switch control file
```

Two details worth knowing before reading the code:

- The preflight is fail-closed by construction: a missing key is a failed check, not a default.
- Some diagnostics are written in Indonesian (`PREFLIGHT RESULT`, `EXECUTOR REFUSED`), while check
  names are English. That mix is inherited, not a translation layer; the README does not pretend
  otherwise.

## Documentation

| Document | Contents |
| --- | --- |
| [docs/EVIDENCE.md](docs/EVIDENCE.md) | Work plan, 0.1.0 release record, live-readiness decisions |
| [docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md](docs/blueprint/FLASH-LOAN-HUNTER-BLUEPRINT.md) | Requirements, threat model, chain adapters |
| [docs/](docs/) | ADRs and per-crate notes |
| [CHANGELOG.md](CHANGELOG.md) | Release history |

Architecture diagrams under `docs/diagrams/` are generated from the file tree, not from runtime
behaviour; the screenshot above is the runtime evidence this README relies on.

## Licence and credit

No licence file is present in the tree. Do not assume a licence that is not stated.

© 2026 Mulky Malikul Dhaher · [mulkymalikuldhr@mail.com](mailto:mulkymalikuldhr@mail.com)

| Forge | URL |
| --- | --- |
| GitLab | <https://gitlab.com/mulkymalikuldhr/flash-loan-hunter> |
| Codeberg | mirror, pushed when a Codeberg key is available on the release machine |
| GitHub | not mirrored |
