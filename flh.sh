#!/usr/bin/env bash
# flh.sh — launcher all-in-one Flash Loan Hunter (Git Bash/Linux/macOS).
# Pakai:  ./flh.sh <command> [args]
# Command: status | build | test | release | gate | clippy | fmt | bridge |
#          scanner | preflight [intent-file] | paper | ui | uidump
# Semua jalur di sini OFFLINE/paper kecuali yang kamu jalankan sendiri dengan
# signer+RPC milikmu. Launcher ini tidak membaca/memakai private key apa pun.
set -uo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
cmd="${1:-status}"

run() { "$@"; exit $?; }

case "$cmd" in
  status)
    echo "=== FLH status $(date '+%F %T') ==="
    echo "worktree files berubah: $(git status --short | wc -l) (belum commit; review sebelum push)"
    rustc --version; cargo --version; node --version
    echo "gate: ./flh.sh gate   |   paper demo: ./flh.sh paper"
    ;;
  build)   run cargo build --offline --locked ;;
  test)    run cargo test --offline --locked ;;
  release) run cargo test --release --offline --locked ;;
  clippy)  run cargo clippy --offline --locked --all-targets -- -D warnings ;;
  fmt)     run cargo fmt --all -- --check ;;
  bridge)  run node --test tools/flh-bridge/test/bridge.test.mjs ;;
  gate)
    cargo test --offline --locked || exit $?
    cargo test --release --offline --locked || exit $?
    cargo clippy --offline --locked --all-targets -- -D warnings || exit $?
    cargo fmt --all -- --check || exit $?
    node --test tools/flh-bridge/test/bridge.test.mjs
    ;;
  scanner) run cargo run --offline --locked -q -p flh-scanner ;;
  preflight)
    if [ "${2:-}" != "" ]; then
      run cargo run --offline --locked -q -p flh-executor -- --preflight --preflight-intent "$2"
    else
      run cargo run --offline --locked -q -p flh-executor -- --preflight
    fi
    ;;
  ui)     run cargo run --offline --manifest-path apps/ui/Cargo.toml ;;
  uidump) run cargo run --offline -q --manifest-path apps/ui/Cargo.toml -- --dump config/flh.example.toml ;;
  paper)
    dir="${TMPDIR:-/tmp}/flh-paper"
    mkdir -p "$dir"
    cat > "$dir/fake-bridge.mjs" <<'EOF'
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
EOF
    cat > "$dir/live-paper.conf" <<'EOF'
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
EOF
    printf 'disengaged paper-simulation-local-only\n' > "$dir/kill.txt"
    # Binary Rust/Node native di Windows tidak paham path MSYS (/tmp/...);
    # konversi ke path Windows untuk argumen dan env yang dibaca proses native.
    windir="$dir"
    if command -v cygpath >/dev/null 2>&1; then
      windir="$(cygpath -w "$dir")"
    fi
    node -e '
const now = Date.now(), exp = now + 3600000;
const mk = (id, amt) => JSON.stringify({id, chain_id:11155111,
 receiver:"0x1111111111111111111111111111111111111111", selector:"0xdeadbeef",
 token:"0x2222222222222222222222222222222222222222", amount_raw:amt,
 asset_decimals:6, native_decimals:6, est_net_profit_raw:"5000000",
 est_net_profit_decimals:6, gas_limit:21000, max_fee_per_gas:"10",
 max_priority_fee_per_gas:"5", expiry_ms:exp, snapshot_ms:now});
require("fs").writeFileSync(process.argv[1], mk("paper-cand-1","1000000000")+"\n"+mk("paper-cand-2","2000000000")+"\n");
' "$windir/intent.jsonl"
    rm -f "$dir/ledger.jsonl" "$dir/ledger.jsonl.loss" "$dir/ledger.jsonl.lock"
    export FLH_EXECUTOR_CONFIG="$windir/live-paper.conf"
    export FLH_EXECUTOR_ENABLE=1
    export FLH_KILL_SWITCH="$windir/kill.txt"
    export FLH_BRIDGE_CMD="node $windir/fake-bridge.mjs"
    export FLH_INTENT_FILE="$windir/intent.jsonl"
    export FLH_LEDGER_FILE="$windir/ledger.jsonl"
    unset FLH_DRY_RUN
    export FLH_MAX_CYCLES=1 FLH_POLL_MS=100
    cargo run --offline --locked -q -p flh-executor -- --live
    code=$?
    echo "--- ledger ($dir/ledger.jsonl) ---"
    cat "$dir/ledger.jsonl" 2>/dev/null || true
    exit $code
    ;;
  *)
    echo "Perintah: status|build|test|release|gate|clippy|fmt|bridge|scanner|preflight|paper|ui|uidump"
    exit 2
    ;;
esac
