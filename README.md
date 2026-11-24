<p align="center">
  <img src="docs/diagrams/01-repository-map.png" width="880" alt="flash-loan-hunter: top-level repository map">
</p>

<h1 align="center">flash-loan-hunter</h1>

<p align="center"><em>A Rust workspace for a multi-chain flash-loan candidate scanner, kept as a blueprint and skeleton.</em></p>

<p align="center">
  <img alt="status: static inspection only" src="https://img.shields.io/badge/status-static%20inspection%20only-fbbf24">
  <img alt="build: not run" src="https://img.shields.io/badge/build-not%20run-f87171">
  <img alt="licence" src="https://img.shields.io/badge/licence-not%20declared-lightgrey">
</p>

**Kind:** Rust workspace  
**Default branch:** `main` · **Branches:** 1 · **Files:** 70 · **Inspected:** 2026-11-24

---

This README describes what is in the repository. It was written from a read-only inspection of the code on 2026-11-24. No build, test suite or deployment was run, and nothing here is a claim that the project works in production.

The same file is committed on every branch of this repository. Code differences between branches are not described here.

## What this repository is

The tree contains a Cargo workspace with 28 Rust source files, a small documentation set and scripts. The project describes itself as a skeleton and explicitly not live.

What is actually in the tree:

- Rust crates under `crates/` and binaries under `apps/`.
- Cargo workspace manifest, toolchain pin and clippy/rustfmt configuration at the root.
- Documentation under `docs/`, including an evidence note for release 0.1.0.
- No deployment, key material or live transaction code is part of this README's scope.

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

Each diagram is generated from the repository itself, so it shows what exists rather than what was planned.

### 1. Repository map

![Repository map](docs/diagrams/01-repository-map.png)

The top-level entries of the default branch, split into directories and files.

### 2. Code and file mix

![Code and file mix](docs/diagrams/02-file-mix.png)

Counts by file extension. This shows which languages dominate the tree; it says nothing about code quality.

### 3. Entry points and commands

![Entry points and commands](docs/diagrams/03-entry-points.png)

Commands declared in `package.json` (if any) and the build or runtime files found at the repository root. These commands were read, not executed.

### 4. Declared dependencies

![Declared dependencies](docs/diagrams/04-dependencies.png)

Package dependencies listed in the manifest. Only the manifest was read; no service was contacted.

### 5. Configuration surface

![Configuration surface](docs/diagrams/05-configuration.png)

Variable names found in `.env.example`, if the repository has one. Values are never shown or copied.

### 6. What was checked

![What was checked](docs/diagrams/06-verification.png)

The exact inspection performed for this README.

## Quick start

There is no npm manifest in this repository. The commands below come from the files in the tree:

```bash
cargo build
cargo test
```

These commands were not run while writing this README. If a step fails, the failure is real and not documented here.

## Configuration

The repository documents its configuration in `docs/`. No default RPC keys are committed.

No `.env.example` file is present, so no variable names are listed.

## What was checked

| Check | How | Result |
| --- | --- | --- |
| Repository tree | Shallow clone of `main`, file walk | 70 files |
| Manifest | `package.json` parsed | no npm manifest |
| Tests | Files matching test paths or `.test`/`.spec` | 0 files, not executed |
| CI | Workflow files at the root | none |
| Docker | Dockerfile or Compose at the root | absent |
| Python | `pyproject.toml` or `requirements.txt` | absent |
| Rust | `Cargo.toml` | present |
| Build | Any build command | **not run** |
| Tests | Any test command | **not run** |
| Deploy | Any deployment | **not checked** |

## Not verified

- The project's own status line says skeleton / not live; this README does not upgrade that.
- No audit, deployment or profitable transaction is claimed here.
- Tests were not executed while writing this README.
- The number of branches is 1; every branch receives this same README, so branch-specific behaviour is out of scope.
- No diagram in this repository is a measurement of runtime behaviour.

## Licence and credit

No licence file is present in the tree. Do not assume a licence that is not stated.

© 2026 Mulky Malikul Dhaher · [mulkymalikuldh@mail.com](mailto:mulkymalikuldh@mail.com)
