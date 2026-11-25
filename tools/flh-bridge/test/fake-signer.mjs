// Signer uji: menerima {"hash","chainId"} dan mengembalikan signature bentuk tetap.
// TIDAK memegang key dan TIDAK menandatangani apa pun yang nyata.
process.stdin.on("data", (chunk) => {
  const request = JSON.parse(chunk.toString("utf8"));
  if (!request.hash) {
    process.stderr.write("hash wajib\n");
    process.exit(1);
  }
  process.stdout.write(
    JSON.stringify({
      r: "11".repeat(32),
      s: "22".repeat(32),
      yParity: request.chainId % 2,
    }),
  );
});
