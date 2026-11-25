<p align="center">
  <img src="docs/diagrams/01-repository-map.png" width="880" alt="flash-loan-hunter: top-level repository map">
</p>

<h1 align="center">flash-loan-hunter</h1>

<p align="center"><em>A Rust workspace for a multi-chain flash-loan candidate scanner, with a policy-gated executor that is disabled by default.</em></p>

<p align="center">
  <img alt="status: offline verified" src="https://img.shields.io/badge/status-offline%20verified-22c55e">
  <img alt="tests: 232 passed" src="https://img.shields.io/badge/tests-232%20passed-22c55e">
  <img alt="live path: gated, dry-run by default" src="https://img.shields.io/badge/live%20path-gated%2C%20dry--run%20default-fbbf24">
</p>

**Kind:** Rust workspace  
**Default branch:** `main` · **Branches:** 1 · **Files:** 77 · **Verified:** 2026-11-25

---

This README describes what is in the repository. The build, tests, clippy and rustfmt were run
offline on 2026-11-25 with `cargo`/`rustc` 1.100.0; the exact results are listed under
[What was checked](#what-was-checked). Nothing here claims that the project can trade, is audited,
or is profitable.

The same file is committed on every branch of this repository. Code differences between branches
are not described here.

## What this repository is

The tree contains a Cargo workspace with 30 Rust source files, a documentation set and scripts.
The project describes itself as a skeleton and explicitly not live.

What is actually in the tree:

- Rust crates under `crates/` and binaries under `apps/`.
- Cargo workspace manifest, toolchain pin and clippy/rustfmt configuration at the root.
- Documentation under `docs/`, with one consolidated evidence document
  ([`docs/EVIDENCE.md`](docs/EVIDENCE.md)) covering the work plan, the 0.1.0 release record and live
  readiness.
- A gated live path (`apps/executor --live` + `crates/live` + `tools/flh-bridge`)
  that builds EIP-1559 transactions and delegates RPC and signing to a separate
  bridge process; dry-run is the default and no key material lives here.

## Repository map

![Top-level repository map](docs/diagrams/01-repository-map.png)

```
.cargo
.gitignore
AGENTS.md
CHANGELOG.md
Cargo.lock
Cargo.toml
README.md
apps
clippy.toml
crates
docs
rust-toolchain.toml
rustfmt.toml
scripts
```

## How to read the diagrams

Each diagram is generated from the repository itself, so it shows what exists rather than what was
planned.

### 1. Repository map

![Repository map](docs/diagrams/01-repository-map.png)

The top-level entries of the default branch, split into directories and files.

### 2. Code and file mix

![Code and file mix](docs/diagrams/02-file-mix.png)

Counts by file extension. This shows which languages dominate the tree; it says nothing about code
quality.

### 3. Entry points and commands

![Entry points and commands](docs/diagrams/03-entry-points.png)

Commands declared in `package.json` (if any) and the build or runtime files found at the repository
root.

### 4. Declared dependencies

![Declared dependencies](docs/diagrams/04-dependencies.png)

Package dependencies listed in the manifest. Only the manifest was read; no service was contacted.

### 5. Configuration surface

![Configuration surface](docs/diagrams/05-configuration.png)

Variable names found in `.env.example`, if the repository has one. Values are never shown or copied.

### 6. What was checked

![What was checked](docs/diagrams/06-verification.png)

The inspection performed for this README.

## Quick start

There is no npm manifest in this repository. The commands below were run for this README:

```bash
cargo test --offline          # 232 passed, 0 failed
cargo clippy --offline --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run --offline -p flh-executor              # exits 2 (refused by default)
cargo run --offline -p flh-executor -- --preflight   # live activation checklist
```

The workspace has **zero external dependencies**, so every command works without network access.

## Configuration

Configuration is read from the environment and from a plain `key = value` file. Values are never
printed by the binaries.

| Variable | Meaning |
| --- | --- |
| `FLH_EXECUTOR_CONFIG` | Path to the operator config file (limits, approval, signer, RPC allowlist) |
| `FLH_EXECUTOR_ENABLE` | Explicit activation flag (`1`/`true`/`yes`/`on`) |
| `FLH_KILL_SWITCH` | Path to the kill-switch control file (FR-13) |

The executor starts only when all three are satisfied. Without `FLH_KILL_SWITCH` it refuses even if
the config and flag are present. Kill-switch file states:

```
engaged <reason>                  # all decisions rejected
disengaged <approver note>        # note required (FR-10)
```

An empty, unreadable or unrecognised control file counts as **engaged**. `--preflight` prints a
14-item checklist and exits `0` only when every item passes; otherwise it exits `2`.

Running the project is described in [`docs/EVIDENCE.md`](docs/EVIDENCE.md), which also lists the
decisions the owner must supply before any live operation.

## What was checked

| Check | How | Result |
| --- | --- | --- |
| Repository tree | File walk of `main` | 77 files |
| Manifest | `Cargo.toml` parsed | Rust workspace, 19 crates + 2 apps |
| External dependencies | `Cargo.lock` inspected | 0 (21 `flh-*` packages only) |
| Build + tests | `cargo test --offline` | **232 passed, 0 failed** |
| Lint | `cargo clippy --offline --all-targets -- -D warnings` | clean |
| Formatting | `cargo fmt --all -- --check` | clean |
| Executor default | run without environment | `EXECUTOR REFUSED: disabled-by-default`, exit 2 |
| Executor preflight | `--preflight` without config | `NOT READY — 14 checks failed`, exit 2 |
| Executor preflight | `--preflight` with complete config | `READY`, exit 0 |
| Kill switch | `engaged` / `disengaged` control file | refused / permitted as specified |
| CI | Pipeline definition at the root | `.gitlab-ci.yml` (verify job: test, clippy, fmt, executor gate) |
| Docker | Dockerfile or Compose at the root | absent |
| Python | `pyproject.toml` or `requirements.txt` | absent |
| Deploy | Any deployment | **not run** |

## Not verified

- No chain, RPC endpoint, signer or transaction was contacted; no key material exists in the tree.
- Signing and broadcasting are **not implemented**. `NoopSigner` always refuses and the only
  broadcaster is an in-memory mock.
- No audit, deployment, on-chain verification or profitable transaction is claimed.
- Adapter status for every protocol remains `Unsupported` until an ADR and deployment verification
  exist.
- No diagram in this repository is a measurement of runtime behaviour.

## Licence and credit

No licence file is present in the tree. Do not assume a licence that is not stated.

© 2026 Mulky Malikul Dhaher · [mulkymalikuldh@mail.com](mailto:mulkymalikuldh@mail.com)
