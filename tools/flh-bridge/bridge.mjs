#!/usr/bin/env node
/**
 * flh-bridge — satu-satunya bagian yang menyentuh jaringan dan signer.
 *
 * Kontrak: satu baris JSON di stdin → satu baris JSON di stdout.
 *   {"id":1,"method":"nonce","params":{"address":"0x.."}}
 *   {"id":1,"result":...} | {"id":1,"error":{"message":"..."}}
 *
 * Aturan yang tidak boleh dilanggar:
 *  - Tidak pernah mencetak URL RPC, isi pesan RPC mentah, atau materi key.
 *  - Hanya metode JSON-RPC di whitelist yang diteruskan.
 *  - RPC harus https, kecuali FLH_ALLOW_INSECURE_RPC=1 (hanya untuk uji lokal).
 *  - Signer adalah proses terpisah (FLH_SIGNER_CMD); bridge tidak menyimpan key.
 */

import readline from "node:readline";
import { spawn } from "node:child_process";

const RPC_URL = process.env.FLH_RPC_URL || "";
const ALLOW_INSECURE = process.env.FLH_ALLOW_INSECURE_RPC === "1";
const SIGNER_CMD = process.env.FLH_SIGNER_CMD || "";
const SIGNER_ADDRESS = process.env.FLH_SIGNER_ADDRESS || "";
const TIMEOUT_MS = Number(process.env.FLH_BRIDGE_TIMEOUT_MS || 20000);

const RPC_METHODS = new Set([
  "eth_chainId",
  "eth_blockNumber",
  "eth_getTransactionCount",
  "eth_call",
  "eth_estimateGas",
  "eth_gasPrice",
  "eth_maxPriorityFeePerGas",
  "eth_getTransactionReceipt",
  "eth_sendRawTransaction",
]);

function fail(message) {
  // Pesan statis saja: jangan pernah echo URL/body.
  return { error: { message } };
}

function checkRpcUrl() {
  if (!RPC_URL) return "FLH_RPC_URL belum diset";
  let url;
  try {
    url = new URL(RPC_URL);
  } catch {
    return "FLH_RPC_URL tidak valid";
  }
  if (url.protocol !== "https:" && !(ALLOW_INSECURE && url.protocol === "http:")) {
    return "RPC harus https (atau FLH_ALLOW_INSECURE_RPC=1 untuk uji lokal)";
  }
  return null;
}

async function rpc(method, params) {
  if (!RPC_METHODS.has(method)) return fail(`metode tidak di-whitelist: ${method}`);
  const problem = checkRpcUrl();
  if (problem) return fail(problem);
  let response;
  try {
    response = await fetch(RPC_URL, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch (err) {
    return fail(`RPC tidak terjangkau (${err?.name || "error"})`);
  }
  if (!response.ok) return fail(`RPC HTTP ${response.status}`);
  let payload;
  try {
    payload = await response.json();
  } catch {
    return fail("RPC mengembalikan non-JSON");
  }
  if (payload?.error) return fail(`RPC error ${payload.error.code ?? ""}`.trim());
  return { result: payload?.result ?? null };
}

function splitCommand(command) {
  const tokens = [];
  let current = "";
  let quoted = false;
  let tokenStarted = false;
  for (const ch of command) {
    if (ch === '"') {
      quoted = !quoted;
      tokenStarted = true;
      continue;
    }
    if (ch === " " && !quoted) {
      if (tokenStarted) {
        tokens.push(current);
        current = "";
        tokenStarted = false;
      }
      continue;
    }
    current += ch;
    tokenStarted = true;
  }
  if (tokenStarted) tokens.push(current);
  return quoted ? null : tokens;
}

function signWithExternal(hash, chainId) {
  return new Promise((resolve) => {
    if (!SIGNER_CMD) return resolve(fail("FLH_SIGNER_CMD belum diset; tidak ada signer"));
    const parts = splitCommand(SIGNER_CMD);
    if (!parts || parts.length === 0) return resolve(fail("FLH_SIGNER_CMD tidak valid"));
    const [program, ...args] = parts;
    let child;
    try {
      child = spawn(program, args, { stdio: ["pipe", "pipe", "pipe"] });
    } catch {
      return resolve(fail("signer tidak bisa dijalankan"));
    }
    let out = "";
    const timer = setTimeout(() => {
      child.kill();
      resolve(fail("signer timeout"));
    }, TIMEOUT_MS);
    child.stdout.on("data", (chunk) => {
      out += chunk.toString("utf8").slice(0, 4096);
    });
    child.on("error", () => {
      clearTimeout(timer);
      resolve(fail("signer error"));
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      if (code !== 0) return resolve(fail("signer keluar tidak nol"));
      let parsed;
      try {
        parsed = JSON.parse(out);
      } catch {
        return resolve(fail("signer mengembalikan non-JSON"));
      }
      const { r, s, yParity } = parsed || {};
      if (typeof r !== "string" || typeof s !== "string" || ![0, 1].includes(yParity)) {
        return resolve(fail("bentuk signature signer tidak valid"));
      }
      resolve({ result: { r, s, yParity } });
    });
    child.stdin.end(JSON.stringify({ hash, chainId }));
  });
}

async function handle(request) {
  const { method, params = {} } = request || {};
  switch (method) {
    case "ping":
      return { result: { ok: true, rpc: Boolean(RPC_URL), signer: Boolean(SIGNER_CMD) } };
    case "address": {
      if (!SIGNER_ADDRESS) return fail("FLH_SIGNER_ADDRESS belum diset");
      return { result: SIGNER_ADDRESS };
    }
    case "chain_id":
      return rpc("eth_chainId", []);
    case "nonce": {
      if (!params.address) return fail("address wajib");
      const res = await rpc("eth_getTransactionCount", [params.address, "pending"]);
      if (res.error) return res;
      return { result: BigInt(res.result).toString() };
    }
    case "send_raw": {
      if (typeof params.raw !== "string" || !params.raw.startsWith("0x")) return fail("raw wajib hex");
      return rpc("eth_sendRawTransaction", [params.raw]);
    }
    case "nonce_tx": {
      if (!Number.isInteger(params.nonce) || params.nonce < 0) {
        return fail("nonce wajib integer >= 0");
      }
      for (const tag of ["pending", "latest"]) {
        const block = await rpc("eth_getBlockByNumber", [tag, true]);
        if (block.error) return block;
        const tx = (block.result?.transactions ?? []).find(
          (t) => BigInt(t.nonce) === BigInt(params.nonce),
        );
        if (tx) return { result: tx.hash };
      }
      return { result: null };
    }
    case "receipt": {
      if (typeof params.hash !== "string") return fail("hash wajib");
      const res = await rpc("eth_getTransactionReceipt", [params.hash]);
      if (res.error) return res;
      if (!res.result) return { result: null };
      return {
        result: {
          status: res.result.status,
          gasUsed: res.result.gasUsed,
          effectiveGasPrice: res.result.effectiveGasPrice ?? res.result.gasPrice ?? "0x0",
          blockNumber: res.result.blockNumber ?? null,
        },
      };
    }
    case "sign_hash": {
      if (typeof params.hash !== "string" || !params.hash.startsWith("0x")) return fail("hash wajib");
      if (!Number.isInteger(params.chainId) || params.chainId <= 0) return fail("chainId wajib");
      return signWithExternal(params.hash, params.chainId);
    }
    default:
      return fail(`metode tidak dikenal: ${String(method)}`);
  }
}

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on("line", async (line) => {
  const text = line.trim();
  if (!text) return;
  let request;
  try {
    request = JSON.parse(text);
  } catch {
    process.stdout.write(JSON.stringify({ id: null, error: { message: "request bukan JSON" } }) + "\n");
    return;
  }
  let response;
  try {
    response = await handle(request);
  } catch {
    response = fail("bridge gagal memproses request");
  }
  process.stdout.write(JSON.stringify({ id: request?.id ?? null, ...response }) + "\n");
});
