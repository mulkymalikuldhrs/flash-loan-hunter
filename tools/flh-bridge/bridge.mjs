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

// Multi-RPC: FLH_RPC_URLS (koma) didahulukan; kosong → FLH_RPC_URL tunggal.
// Failover hanya untuk kegagalan transport (fetch throw/timeout/HTTP non-OK/
// JSON rusak); error level-RPC dikembalikan apa adanya tanpa failover.
const RPC_URLS = (process.env.FLH_RPC_URLS || process.env.FLH_RPC_URL || "")
  .split(",")
  .map((u) => u.trim())
  .filter(Boolean);
const ALLOW_INSECURE = process.env.FLH_ALLOW_INSECURE_RPC === "1";
const SIGNER_CMD = process.env.FLH_SIGNER_CMD || "";
const SIGNER_ADDRESS = process.env.FLH_SIGNER_ADDRESS || "";
const TIMEOUT_MS = Number(process.env.FLH_BRIDGE_TIMEOUT_MS || 20000);

const RPC_METHODS = new Set([
  "eth_chainId",
  "eth_blockNumber",
  "eth_getTransactionCount",
  "eth_getBlockByNumber",
  "eth_call",
  "eth_estimateGas",
  "eth_gasPrice",
  "eth_maxPriorityFeePerGas",
  "eth_getTransactionReceipt",
  "eth_sendRawTransaction",
]);

// Host allowlist opsional (koma, case-insensitive). Bila diset, hostname RPC
// wajib ada di daftar; bila tidak diset hanya https (atau insecure lokal) yang berlaku.
const RPC_ALLOWLIST_HOSTS = (process.env.FLH_RPC_ALLOWLIST_HOSTS || "")
  .split(",")
  .map((h) => h.trim().toLowerCase())
  .filter(Boolean);

function fail(message) {
  // Pesan statis saja: jangan pernah echo URL/body.
  return { error: { message } };
}

function checkRpcUrls() {
  if (RPC_URLS.length === 0) return "FLH_RPC_URLS/FLH_RPC_URL belum diset";
  if (RPC_ALLOWLIST_HOSTS.length === 0) {
    return "FLH_RPC_ALLOWLIST_HOSTS belum diset; RPC ditolak (fail-closed)";
  }
  for (const raw of RPC_URLS) {
    let url;
    try {
      url = new URL(raw);
    } catch {
      return "FLH_RPC_URLS tidak valid";
    }
    if (url.protocol !== "https:" && !(ALLOW_INSECURE && url.protocol === "http:")) {
      return "RPC harus https (atau FLH_ALLOW_INSECURE_RPC=1 untuk uji lokal)";
    }
    if (url.username || url.password) {
      return "RPC tidak boleh mengandung kredensial URL";
    }
    if (!RPC_ALLOWLIST_HOSTS.includes(url.hostname.toLowerCase())) {
      return "host RPC tidak di allowlist";
    }
  }
  return null;
}

async function rpc(method, params) {
  if (!RPC_METHODS.has(method)) return fail(`metode tidak di-whitelist: ${method}`);
  const problem = checkRpcUrls();
  if (problem) return fail(problem);
  let lastTransport = "error";
  for (const url of RPC_URLS) {
    let response;
    try {
      response = await fetch(url, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
    } catch (err) {
      lastTransport = err?.name || "error";
      continue;
    }
    if (!response.ok) {
      lastTransport = `HTTP ${response.status}`;
      continue;
    }
    let payload;
    try {
      payload = await response.json();
    } catch {
      lastTransport = "non-JSON";
      continue;
    }
    return finishRpcPayload(payload);
  }
  return fail(`RPC tidak terjangkau (${lastTransport})`);
}

function finishRpcPayload(payload) {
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
      if (out.length < 8192) out += chunk.toString("utf8").slice(0, 8192 - out.length);
    });
    // Buang stderr signer (drain agar pipe tidak penuh/stall; tidak pernah di-log).
    child.stderr.on("data", () => {});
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
      return { result: { ok: true, rpc: RPC_URLS.length > 0, signer: Boolean(SIGNER_CMD) } };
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
