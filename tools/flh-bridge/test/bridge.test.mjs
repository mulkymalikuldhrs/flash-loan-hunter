import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import { spawn } from "node:child_process";
import http from "node:http";
import path from "node:path";
import readline from "node:readline";
import test from "node:test";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const bridgePath = path.join(here, "..", "bridge.mjs");
const signerPath = path.join(here, "fake-signer.mjs");

function quoteArg(value) {
  return /\s/.test(value) ? `"${value}"` : value;
}

function fakeRpc() {
  const calls = [];
  const server = http.createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      const request = JSON.parse(body);
      calls.push(request.method);
      const replies = {
        eth_chainId: "0xaa36a7",
        eth_getBlockByNumber: { transactions: [{ nonce: "0x7", hash: "0x" + "cd".repeat(32) }] },
        eth_getTransactionCount: "0x7",
        eth_sendRawTransaction: "0x" + "ab".repeat(32),
        eth_getTransactionReceipt: {
          status: "0x1",
          gasUsed: "0x5208",
          effectiveGasPrice: "0x77359400",
          blockNumber: "0x10",
        },
        eth_call: "0x" + "00".repeat(32),
      };
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ jsonrpc: "2.0", id: request.id, result: replies[request.method] ?? null }));
    });
  });
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => resolve({ server, calls, port: server.address().port }));
  });
}

function startBridge(env) {
  const child = spawn(process.execPath, [bridgePath], {
    env: { ...process.env, FLH_RPC_ALLOWLIST_HOSTS: "127.0.0.1", ...env },
    stdio: ["pipe", "pipe", "pipe"],
  });
  const lines = readline.createInterface({ input: child.stdout });
  const queue = [];
  const waiters = [];
  lines.on("line", (line) => {
    const parsed = JSON.parse(line);
    const waiter = waiters.shift();
    if (waiter) waiter(parsed);
    else queue.push(parsed);
  });
  const next = () =>
    queue.length ? Promise.resolve(queue.shift()) : new Promise((resolve) => waiters.push(resolve));
  return {
    request: (payload) => {
      child.stdin.write(JSON.stringify(payload) + "\n");
      return next();
    },
    close: () => {
      child.stdin.end();
      child.kill();
    },
  };
}

test("meneruskan nonce, kirim raw, dan membaca receipt", async () => {
  const { server, calls, port } = await fakeRpc();
  const bridge = startBridge({
    FLH_RPC_URL: `http://127.0.0.1:${port}`,
    FLH_ALLOW_INSECURE_RPC: "1",
    FLH_SIGNER_CMD: `${process.execPath} ${signerPath}`,
    FLH_SIGNER_ADDRESS: "0x" + "11".repeat(20),
  });
  try {
    const ping = await bridge.request({ id: 1, method: "ping" });
    assert.equal(ping.result.ok, true);

    const chain = await bridge.request({ id: 2, method: "chain_id" });
    assert.equal(chain.result, "0xaa36a7");

    const nonce = await bridge.request({ id: 3, method: "nonce", params: { address: "0xabc" } });
    assert.equal(nonce.result, "7");

    const sent = await bridge.request({ id: 4, method: "send_raw", params: { raw: "0x02f8" } });
    assert.equal(sent.result, "0x" + "ab".repeat(32));

    const receipt = await bridge.request({ id: 5, method: "receipt", params: { hash: "0x" + "ab".repeat(32) } });
    assert.equal(receipt.result.status, "0x1");
    assert.equal(receipt.result.gasUsed, "0x5208");

    assert.ok(calls.includes("eth_getTransactionCount"));
  } finally {
    bridge.close();
    server.close();
  }
});

test("signer eksternal menghasilkan r/s/yParity", async (t) => {
  const tmp = await fs.promises.mkdtemp(path.join(os.tmpdir(), "flh-bridge-"));
  const spacedSigner = path.join(tmp, "fake signer.mjs");
  await fs.promises.copyFile(signerPath, spacedSigner);
  t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
  // Force a spaced path so the quoted-command parser runs on every platform.
  const bridge = startBridge({
    FLH_RPC_URL: "http://127.0.0.1:1",
    FLH_ALLOW_INSECURE_RPC: "1",
    FLH_SIGNER_CMD: `${quoteArg(process.execPath)} ${quoteArg(spacedSigner)}`,
  });
  try {
    const signed = await bridge.request({
      id: 1,
      method: "sign_hash",
      params: { hash: "0x" + "cd".repeat(32), chainId: 11155111 },
    });
    assert.equal(signed.result.r, "11".repeat(32));
    assert.equal(signed.result.yParity, 1);
  } finally {
    bridge.close();
  }
});

test("command signer dengan kutip tidak konsisten ditolak", async () => {
  const bridge = startBridge({
    FLH_RPC_URL: "https://example.invalid",
    FLH_SIGNER_CMD: '"unterminated',
  });
  try {
    const res = await bridge.request({
      id: 1,
      method: "sign_hash",
      params: { hash: "0x" + "cd".repeat(32), chainId: 1 },
    });
    assert.match(res.error.message, /tidak valid/);
  } finally {
    bridge.close();
  }
});

test("menolak metode di luar whitelist dan RPC non-https", async () => {
  const bridge = startBridge({ FLH_RPC_URL: "http://example.invalid" });
  try {
    const denied = await bridge.request({ id: 1, method: "chain_id" });
    assert.match(denied.error.message, /https/);

    const unknown = await bridge.request({ id: 2, method: "debug_traceCall" });
    assert.match(unknown.error.message, /tidak dikenal/);
  } finally {
    bridge.close();
  }
});

test("URL RPC dengan kredensial (userinfo) ditolak", async () => {
  const bridge = startBridge({ FLH_RPC_URL: "https://user:pass@example.invalid" });
  try {
    const res = await bridge.request({ id: 1, method: "chain_id" });
    assert.match(res.error.message, /kredensial/);
  } finally {
    bridge.close();
  }
});

test("host allowlist: mismatch ditolak, match lolos", async () => {
  const { server, port } = await fakeRpc();
  const url = `http://127.0.0.1:${port}`;
  let bridge = startBridge({
    FLH_RPC_URL: url,
    FLH_ALLOW_INSECURE_RPC: "1",
    FLH_RPC_ALLOWLIST_HOSTS: "good.example",
  });
  try {
    const denied = await bridge.request({ id: 1, method: "chain_id" });
    assert.match(denied.error.message, /allowlist/);
  } finally {
    bridge.close();
  }
  bridge = startBridge({
    FLH_RPC_URL: url,
    FLH_ALLOW_INSECURE_RPC: "1",
    FLH_RPC_ALLOWLIST_HOSTS: "127.0.0.1",
  });
  try {
    const ok = await bridge.request({ id: 2, method: "chain_id" });
    assert.equal(ok.result, "0xaa36a7");
  } finally {
    bridge.close();
    server.close();
  }
});

test("nonce_tx menemukan hash dari blok dan null bila tak ada", async () => {
  const { server, port } = await fakeRpc();
  const bridge = startBridge({
    FLH_RPC_URL: `http://127.0.0.1:${port}`,
    FLH_ALLOW_INSECURE_RPC: "1",
  });
  try {
    const found = await bridge.request({ id: 1, method: "nonce_tx", params: { nonce: 7 } });
    assert.equal(found.result, "0x" + "cd".repeat(32));
    const missing = await bridge.request({ id: 2, method: "nonce_tx", params: { nonce: 9 } });
    assert.equal(missing.result, null);
  } finally {
    bridge.close();
    server.close();
  }
});

test("allowlist kosong -> RPC ditolak fail-closed", async () => {
  const { server, port } = await fakeRpc();
  const bridge = startBridge({
    FLH_RPC_URL: `http://127.0.0.1:${port}`,
    FLH_ALLOW_INSECURE_RPC: "1",
    FLH_RPC_ALLOWLIST_HOSTS: "",
  });
  try {
    const res = await bridge.request({ id: 1, method: "chain_id" });
    assert.match(res.error.message, /allowlist/i);
  } finally {
    bridge.close();
    server.close();
  }
});

async function deadPort() {
  const { server, port } = await fakeRpc();
  server.close();
  return port;
}

test("multi-RPC failover ke endpoint hidup berikutnya", async () => {
  const dead = await deadPort();
  const { server, port } = await fakeRpc();
  const bridge = startBridge({
    FLH_RPC_URLS: `http://127.0.0.1:${dead},http://127.0.0.1:${port}`,
    FLH_ALLOW_INSECURE_RPC: "1",
  });
  try {
    const res = await bridge.request({ id: 1, method: "chain_id" });
    assert.equal(res.result, "0xaa36a7");
  } finally {
    bridge.close();
    server.close();
  }
});

test("multi-RPC semua mati -> tidak terjangkau; satu URL kotor menolak semua", async () => {
  const d1 = await deadPort();
  const d2 = await deadPort();
  let bridge = startBridge({
    FLH_RPC_URLS: `http://127.0.0.1:${d1},http://127.0.0.1:${d2}`,
    FLH_ALLOW_INSECURE_RPC: "1",
  });
  try {
    const res = await bridge.request({ id: 1, method: "chain_id" });
    assert.match(res.error.message, /tidak terjangkau/);
  } finally {
    bridge.close();
  }
  bridge = startBridge({
    FLH_RPC_URLS: `http://127.0.0.1:${d2},https://user:pass@example.invalid`,
    FLH_ALLOW_INSECURE_RPC: "1",
  });
  try {
    const res = await bridge.request({ id: 2, method: "chain_id" });
    assert.match(res.error.message, /kredensial/);
  } finally {
    bridge.close();
  }
});

test("tanpa signer, sign_hash gagal tertutup", async () => {
  const bridge = startBridge({ FLH_RPC_URL: "https://example.invalid" });
  try {
    const res = await bridge.request({
      id: 1,
      method: "sign_hash",
      params: { hash: "0x" + "cd".repeat(32), chainId: 1 },
    });
    assert.match(res.error.message, /signer/i);
  } finally {
    bridge.close();
  }
});
