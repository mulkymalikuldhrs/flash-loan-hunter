# flh-bridge

Proses kecil (Node.js 20+) yang menjadi **satu-satunya** bagian flh yang menyentuh
jaringan dan signer. `flh-executor --live` berbicara dengannya lewat JSON per baris
di stdin/stdout, sehingga workspace Rust tetap zero-dependency dan tidak pernah
memegang key.

```
executor --live  ──stdin/stdout JSON──►  bridge.mjs  ──https──►  RPC
                                             └───────►  $FLH_SIGNER_CMD (proses terpisah)
```

## Variabel lingkungan

| Variabel | Wajib | Arti |
| --- | --- | --- |
| `FLH_RPC_URL` | ya (salah satu) | Endpoint JSON-RPC. Harus `https:` kecuali `FLH_ALLOW_INSECURE_RPC=1` (uji lokal saja). |
| `FLH_RPC_URLS` | tidak | Daftar endpoint koma (multi-RPC failover, didahulukan atas `FLH_RPC_URL`). Semua URL divalidasi di muka (https/userinfo/allowlist); failover hanya pada gagal transport — error level-RPC tidak di-failover. |
| `FLH_SIGNER_CMD` | untuk tanda tangan | Perintah proses signer. Argumen yang mengandung spasi harus diapit tanda kutip; bridge mem-parse tanda kutip tanpa shell. Menerima JSON `{"hash","chainId"}` di stdin, mengembalikan `{"r","s","yParity"}`. |
| `FLH_SIGNER_ADDRESS` | ya | Alamat publik signer (bukan secret). |
| `FLH_BRIDGE_TIMEOUT_MS` | tidak | Timeout per panggilan (default 20000). |
| `FLH_RPC_ALLOWLIST_HOSTS` | **ya (untuk panggilan RPC)** | Daftar hostname RPC yang diizinkan (koma). Kosong/tidak diset → semua panggilan RPC ditolak (fail-closed). URL dengan userinfo (`user:pass@`) selalu ditolak. |

Bridge tidak menyimpan key, tidak mencetak URL, dan hanya meneruskan metode
JSON-RPC yang ada di whitelist (`eth_call`, `eth_getTransactionCount`,
`eth_sendRawTransaction`, `eth_getTransactionReceipt`, `eth_chainId`,
`eth_blockNumber`, `eth_getBlockByNumber` (read-only, untuk `nonce_tx`),
`eth_estimateGas`, `eth_gasPrice`, `eth_maxPriorityFeePerGas`).
Metode lain ditolak.

## Menjalankan executor

```bash
export FLH_EXECUTOR_CONFIG=live.conf
export FLH_EXECUTOR_ENABLE=1
export FLH_KILL_SWITCH=/run/flh-kill.txt          # isi: "disengaged <catatan approver>"
export FLH_BRIDGE_CMD="node tools/flh-bridge/bridge.mjs"
export FLH_INTENT_FILE=./candidates.jsonl
export FLH_LEDGER_FILE=./flh-ledger.jsonl
export FLH_DRY_RUN=1                              # default; 0 hanya setelah owner menyetujui

node --version >/dev/null
cargo run --offline -p flh-executor -- --live
```

Format satu baris intent:

```json
{"id":"cand-1","chain_id":11155111,"receiver":"0x…20 byte…","selector":"0xdeadbeef",
 "token":"0x…20 byte…","amount_raw":"1000000000","asset_decimals":6,"native_decimals":18,
 "est_net_profit_raw":"5000000","est_net_profit_decimals":6,
 "gas_limit":250000,"max_fee_per_gas":"2000000000","max_priority_fee_per_gas":"1000000000",
 "expiry_ms":1764000000000,"snapshot_ms":1763999998000}
```

Setiap siklus membaca berkas itu, menjalankan gate (kill switch, limit, freshness,
expiry), membentuk transaksi EIP-1559, meminta tanda tangan, mengirim, menunggu
receipt, lalu menulis satu baris ke ledger. `FLH_DRY_RUN=1` berhenti sebelum
tanda tangan.

## Uji

```bash
node --test tools/flh-bridge/test/
```
