# flh.ps1 — launcher all-in-one Flash Loan Hunter (Windows/PowerShell 5.1+)
# Pakai:  .\flh.ps1 <command> [args]
# Command: status | build | test | release | gate | clippy | fmt | bridge |
#          scanner | preflight [--preflight-intent <file>] | paper | ui | uidump
# Semua jalur di sini OFFLINE/paper kecuali yang kamu jalankan sendiri dengan
# signer+RPC milikmu. Launcher ini tidak membaca/memakai private key apa pun.
param(
    [Parameter(Position = 0)][string]$Command = "status",
    [string]$Intent = ""
)
$ErrorActionPreference = "Continue"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location $PSScriptRoot

function Invoke-Cargo {
    param([string[]]$CargoArgs)
    & cargo @CargoArgs
    exit $LASTEXITCODE
}

switch ($Command) {
    "status" {
        Write-Output "=== FLH status $(Get-Date -Format 'yyyy-MM-dd HH:mm') ==="
        $dirty = (git status --short | Measure-Object).Count
        Write-Output "worktree files berubah: $dirty (belum commit; review sebelum push)"
        rustc --version
        cargo --version
        node --version
        Write-Output "gate: .\flh.ps1 gate   |   paper demo: .\flh.ps1 paper"
    }
    "build"   { Invoke-Cargo @("build", "--offline", "--locked") }
    "test"    { Invoke-Cargo @("test", "--offline", "--locked") }
    "release" { Invoke-Cargo @("test", "--release", "--offline", "--locked") }
    "clippy"  { Invoke-Cargo @("clippy", "--offline", "--locked", "--all-targets", "--", "-D", "warnings") }
    "fmt"     { Invoke-Cargo @("fmt", "--all", "--", "--check") }
    "bridge"  {
        & node --test tools/flh-bridge/test/bridge.test.mjs
        exit $LASTEXITCODE
    }
    "gate" {
        & cargo test --offline --locked
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        & cargo test --release --offline --locked
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        & cargo clippy --offline --locked --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        & cargo fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        & node --test tools/flh-bridge/test/bridge.test.mjs
        exit $LASTEXITCODE
    }
    "scanner" { Invoke-Cargo @("run", "--offline", "--locked", "-q", "-p", "flh-scanner") }
    "preflight" {
        $a = @("run", "--offline", "--locked", "-q", "-p", "flh-executor", "--", "--preflight")
        if ($Intent) { $a += @("--preflight-intent", $Intent) }
        Invoke-Cargo $a
    }
    "ui" {
        Invoke-Cargo @("run", "--offline", "--manifest-path", "apps/ui/Cargo.toml")
    }
    "uidump" {
        Invoke-Cargo @("run", "--offline", "-q", "--manifest-path", "apps/ui/Cargo.toml", "--", "--dump", "config/flh.example.toml")
    }
    "paper" {
        # Demo paper lokal: fake bridge (tanpa network/signer), 2 kandidat dry-run.
        $dir = Join-Path $env:TEMP "flh-paper"
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $fake = @'
import readline from "node:readline";
const rl = readline.createInterface({ input: process.stdin });
rl.on("line", (line) => {
  let req;
  try { req = JSON.parse(line); } catch { return; }
  const id = req.id ?? null;
  const method = req.method ?? "";
  let out;
  if (method === "chain_id") out = { id, result: "0xaa36a7" };
  else if (method === "address") out = { id, result: "0x" + "1".repeat(40) };
  else if (method === "nonce") out = { id, result: "7" };
  else if (method === "ping") out = { id, result: { ok: true } };
  else out = { id, error: { message: "paper fake bridge: method disabled (no network/sign/send)" } };
  process.stdout.write(JSON.stringify(out) + "\n");
});
'@
        Set-Content -Path (Join-Path $dir "fake-bridge.mjs") -Value $fake -Encoding ascii
        $conf = @'
# SIMULATED PAPER ONLY - fixture values, NOT owner live policy.
policy.enabled = true
policy.min_net_profit = 1000000:6
policy.max_gas_or_compute = 2000000:6
policy.daily_loss_limit = 100000000:6
policy.max_slippage_bps = 50
policy.max_drawdown_bps = 1000
policy.freshness_limit_ms = 86400000
live.approval_id = PAPER-FIXTURE-001
live.approval_expires_ms = 4102444800000
live.signer_endpoint = paper-fake-no-network
live.rpc_endpoint_id = paper-fake-none
live.signer_address = 0x1111111111111111111111111111111111111111
'@
        Set-Content -Path (Join-Path $dir "live-paper.conf") -Value $conf -Encoding ascii
        Set-Content -Path (Join-Path $dir "kill.txt") -Value "disengaged paper-simulation-local-only" -Encoding ascii
        $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        $exp = $now + 3600000
        function MkIntent($id, $amt) {
            @{
                id = $id; chain_id = 11155111
                receiver = "0x1111111111111111111111111111111111111111"
                selector = "0xdeadbeef"
                token = "0x2222222222222222222222222222222222222222"
                amount_raw = $amt; asset_decimals = 6; native_decimals = 6
                est_net_profit_raw = "5000000"; est_net_profit_decimals = 6
                gas_limit = 21000; max_fee_per_gas = "10"; max_priority_fee_per_gas = "5"
                expiry_ms = $exp; snapshot_ms = $now
            } | ConvertTo-Json -Compress
        }
        Set-Content -Path (Join-Path $dir "intent.jsonl") -Encoding ascii -Value @(
            (MkIntent "paper-cand-1" "1000000000"), (MkIntent "paper-cand-2" "2000000000"))
        Remove-Item (Join-Path $dir "ledger.jsonl"), (Join-Path $dir "ledger.jsonl.loss"), (Join-Path $dir "ledger.jsonl.lock") -ErrorAction SilentlyContinue
        $env:FLH_EXECUTOR_CONFIG = Join-Path $dir "live-paper.conf"
        $env:FLH_EXECUTOR_ENABLE = "1"
        $env:FLH_KILL_SWITCH = Join-Path $dir "kill.txt"
        $env:FLH_BRIDGE_CMD = "node $(Join-Path $dir 'fake-bridge.mjs')"
        $env:FLH_INTENT_FILE = Join-Path $dir "intent.jsonl"
        $env:FLH_LEDGER_FILE = Join-Path $dir "ledger.jsonl"
        Remove-Item Env:FLH_DRY_RUN -ErrorAction SilentlyContinue
        $env:FLH_MAX_CYCLES = "1"
        $env:FLH_POLL_MS = "100"
        & cargo run --offline --locked -q -p flh-executor -- --live
        $code = $LASTEXITCODE
        Write-Output "--- ledger ($dir\ledger.jsonl) ---"
        Get-Content (Join-Path $dir "ledger.jsonl") -ErrorAction SilentlyContinue
        exit $code
    }
    default {
        Write-Output "Perintah: status|build|test|release|gate|clippy|fmt|bridge|scanner|preflight|paper|ui|uidump"
        exit 2
    }
}
