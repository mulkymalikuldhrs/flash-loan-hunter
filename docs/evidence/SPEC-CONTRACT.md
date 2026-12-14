# SPEC-CONTRACT — Kontrak API Antar-Crate (FLH-04 seed, I-1)

**Otoritas:** blueprint v0.4 (§6.4 struktur, §4.1 formula, §17.1 I-1, §19 AC). File ini mendefinisikan kontrak API agar crate bisa dibangun paralel. Pelanggaran kontrak = tidak diterima integrator.

## Aturan keras workspace

1. **ZERO dependency eksternal** — hanya `std` (ENV-04: crates.io tidak dapat diakses di sandbox; workspace WAJIB bisa `cargo test --offline`). Tidak ada serde/thiserror/rand/alloy/solana-sdk di Cargo.toml fase ini.
2. Package name: `flh-<nama>` (flh-domain, flh-registry, ...); lib name default snake_case `flh_<nama>`.
3. Edition 2021. `rust-version` = "1.75". Tidak ada `unsafe` (kebijakan §17.2: tanpa alasan terdokumentasi).
4. Error: enum manual + `impl Display` + `impl std::error::Error`. Tidak ada panic di library (`expect` hanya di test).
5. **Uang = fixed-point** `Amount { raw: u128, decimals: u8 }` — TIDAK ADA f32/f64 di logika finansial. Pembulatan konservatif: fee dibulatkan KE ATAS (ceil), output/profit dibulatkan KE BAWAH (floor).
6. **Fail-closed**: field biaya/limit yang tidak diketahui → `Option<T>` = `None` → REJECT. Tidak ada default optimistis (§12.4, §16.2.3).
7. Tidak ada I/O jaringan, tidak ada alamat kontrak live, tidak ada key/secret, tidak ada fee hard-coded sebagai "fakta universal" (angka hanya di fixture yang diberi label uji).
8. Tiap crate punya `#[cfg(test)]` minimal: happy path + fail-closed + edge (overflow, None → reject, duplicate, empty).
9. Doc comment header tiap `lib.rs`: provenance — "Blueprint v0.4 (sha256 993903aa...) §<rujukan>". 

## Kontrak `flh-domain` (semua crate lain `use flh_domain::...`)

```rust
pub struct ChainId(pub u64);                                   // EVM
pub enum Cluster { MainnetBeta, Devnet, Testnet, Localnet }    // Solana (§6.2)
pub enum ChainRef { Evm(ChainId), Solana(Cluster) }
pub struct AssetId { pub chain: ChainRef, pub address_or_mint: String, pub symbol: String, pub decimals: u8 }
pub struct Amount { raw: u128, decimals: u8 }                  // checked ops saja
impl Amount { pub fn new(raw: u128, decimals: u8) -> Self; pub fn raw(&self) -> u128; pub fn decimals(&self) -> u8;
  pub fn checked_add(&self, o: &Amount) -> Option<Amount>; pub fn checked_sub(&self, o: &Amount) -> Option<Amount>;
  pub fn ceil_div(&self, d: u128) -> Option<Amount>; pub fn floor_div(&self, d: u128) -> Option<Amount>; }
pub enum ProtocolKind { AaveV3, BalancerV2, UniswapV2, UniswapV3, Kamino, Solend, Unknown(String) }  // §5
pub struct VenueRef { pub protocol: ProtocolKind, pub address: String }
pub struct RouteLeg { pub venue: VenueRef, pub from: AssetId, pub to: AssetId, pub min_out: Amount }
pub struct SnapshotRef { pub chain: ChainRef, pub block_or_slot: u64, pub captured_at_ms: u64, pub provider: String }  // FR-02/P-07
pub struct Candidate { pub id: String, pub chain: ChainRef, pub route: Vec<RouteLeg>, pub principal: AssetId,
  pub principal_amount: Amount, pub est_repayment: Amount, pub est_net_profit: Amount, pub numeraire: AssetId,
  pub snapshot: SnapshotRef, pub created_at_ms: u64, pub expiry_ms: u64, pub source: String }             // FR-03
pub enum Network { Evm(ChainId), Solana(Cluster) }
// Formula §4.1 — semua Option; None = unknown = reject (FR-06)
pub struct CostBreakdown { pub final_value: Option<Amount>, pub principal: Option<Amount>,
  pub flash_premium: Option<Amount>, pub swap_fees: Option<Amount>, pub gas_or_compute: Option<Amount>,
  pub inclusion_costs: Option<Amount>, pub slippage_buffer: Option<Amount>, pub failure_cost_allowance: Option<Amount>,
  pub op_costs: Option<Amount>, pub risk_buffer: Option<Amount>, pub numeraire: AssetId }
pub enum NetProfitError { UnknownCost(&'static str), Arithmetic(String) }
pub fn conservative_net_profit(c: &CostBreakdown) -> Result<Amount, NetProfitError>;  // sum minus konservatif (ceil biaya, floor sisa)
pub enum PolicyDecision { Approved { net_profit: Amount, reasons: Vec<String> }, Rejected { reasons: Vec<String> } }  // FR-10: alasan wajib
```

## Kontrak crate lain (ringkas — signature wajib sama)

- `flh-registry`: `enum VerificationStatus { Unsupported, Documented, VerifiedOnchain, StagingTested, ProductionApproved }` (§17.1-I1); `struct VenueEntry { venue: VenueRef, market: String, token_allowlist: Vec<AssetId>, status: VerificationStatus, evidence_url: String, verified_at_ms: u64, abi_or_idl_hash: String, notes: String }` (field §18.1); `struct Registry` + `is_venue_allowed(&VenueRef)->bool` (hanya ≥ VerifiedOnchain), `is_token_allowed(&AssetId)->bool`, `set_status(entry_index, new_status, change_note)` (dengan catatan perubahan, §18.2), serializer `to_kv_lines()/from_kv_lines()` roundtrip (format KV std, tanpa serde). **Tidak ada fungsi yang menerima alamat arbitrer sebagai diizinkan** (tanpa auto-discovery, §6.3.2).
- `flh-ingestion`: `trait MarketDataProvider { fn latest_snapshot(&self, chain: &ChainRef) -> Result<Snapshot, IngestionError>; }`; `struct Snapshot { reference: SnapshotRef, captured_at_ms: u64, freshness_limit_ms: u64, paused: bool, liquidity: Vec<(AssetId, Amount)> }` + `is_fresh(&self, now_ms: u64) -> bool`; `struct FixtureProvider { snapshots: Vec<Snapshot> }` (satu-satunya impl; OFFLINE); `struct Checkpoint { chain: ChainRef, last_block_or_slot: u64 }`; dedup id snapshot.
- `flh-simulator`: `struct LegInput { amount_in: Amount, from: AssetId, to: AssetId, fixture_quote: Amount }`; `struct LegOutput { amount_out: Amount, fee: Amount }`; `trait LegModel { fn simulate(&self, i: &LegInput) -> Result<LegOutput, SimError>; }`; `struct FixedQuoteLegModel` (harga dari fixture uji — diberi label, BUKAN tarif protokol); `struct SimulationResult { legs_ok: bool, repayment_ok: bool, final_balance: Amount, costs: CostBreakdown, revert_reason: Option<String> }`; `fn simulate_full(candidate: &Candidate, model: &dyn LegModel, gas_or_compute: Option<Amount>, inclusion: Option<Amount>) -> Result<SimulationResult, SimError>` — konservasi saldo via checked math; fee None → Err (fail-closed). Property test: `final_balance == principal_amount - fees ± delta` konsisten.
- `flh-strategy`: `struct SearchLimits { max_legs: usize, max_candidates: usize, expiry_ms: u64 }`; `struct RouteSearch { registry: Registry }`; `fn discover(&self, snap: &Snapshot, limits: &SearchLimits) -> Vec<Candidate>` — hanya venue+token yang diizinkan registry, snapshot yang fresh; output terurut deterministik (sort by id); tiap kandidat membawa `snapshot: SnapshotRef` + expiry.
- `flh-risk-policy`: `struct PolicyConfig { enabled: bool, min_net_profit: Option<Amount>, max_slippage_bps: Option<u32>, max_gas_or_compute: Option<Amount>, daily_loss_limit: Option<Amount>, max_drawdown_bps: Option<u32>, freshness_limit_ms: Option<u64> }` — `Default::default()` = enabled:false (fail-closed, menolak SEMUA); `struct RiskGate; fn evaluate(&self, cand: &Candidate, sim: &SimulationResult, cfg: &PolicyConfig, now_ms: u64) -> PolicyDecision`; `struct KillSwitch { engaged: bool, reason: String }` + `engage(reason)` / `release(approver_note)`; gate WAJIB menolak bila kill switch engaged ATAU !enabled ATAU limit None ATAU data stale ATAU profit < min (FR-06/07/13).
- `flh-telemetry`: `struct CorrelationId(pub String)`; `struct Redactor; fn redact(input: &str) -> String` (pattern: api_key, secret, private key, seed, bearer, token= → `[REDACTED]`); `struct MetricsSink` counter in-memory dengan nama metrik §11.1 (freshness_gap, rejects, simulation_result, fee_est_vs_actual, submission_status, kill_switch_triggers, ...); test: nilai secret tidak pernah lolos.
- `flh-ai-advisory`: `enum ProviderProtocol { OpenAiCompatible, Custom }`; `enum DataClass { PublicDocs, RedactedSimulationMetadata }`; `struct AiProfile { id, protocol, base_url: String, api_key_secret_ref: String /* secret:// refs saja */, allowed_models: Vec<String>, allowed_data_classes: Vec<DataClass>, timeout_ms: u64, max_retries: u32, tools_enabled: bool, can_sign: bool, can_submit_transactions: bool, enabled: bool }` — `Default` = semua false/disabled (§7.2); `struct OriginGuard; fn validate(&self, base_url: &str, allowlist: &[String]) -> Result<(), GuardError>` — wajib https://, host harus di allowlist, tolak userinfo@, tolak IP loopback/private/link-local (127.0.0.0/8, 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, 0.0.0.0/8, ::1, fc00::/7, fe80::/10 — cek tekstual + test), tolak redirect (doc + tidak menyediakan follow). **Tidak ada panggilan jaringan di crate ini.**
- `flh-signing-interface`: `struct SignRequest { chain: ChainRef, target: VenueRef, selector_or_instruction: String, token: AssetId, amount_limit: Amount, max_fee: Amount, recipient: String, payload_hash: String }`; `trait TransactionSigner { fn sign(&self, r: &SignRequest) -> Result<Vec<u8>, SignError>; }`; `struct PolicyEnforcer; fn check(&self, r: &SignRequest, cfg: &PolicyConfig, kill: &KillSwitch) -> Result<(), SignError>`; `struct NoopSigner` yang SELALU Err(SignError::Disabled) (default produksi; §8.1: key TIDAK pernah di crate ini — doc comment tegas).
- `flh-broadcaster`: `struct SignedTx { payload: Vec<u8>, correlation_id: CorrelationId }`; `trait Submission { fn submit(&self, tx: &SignedTx) -> Result<String, SubError>; }`; `struct MockBroadcaster` (rekam + return id; satu-satunya impl); `struct CostLedger { entries: Vec<CostEntry> }` append-only; `CostEntry { ts_ms, kind: CostKind enum { GasOrCompute, Inclusion, Failure, Premium }, amount: Amount }` (P-03: biaya gagal dicatat).
- `flh-reconciliation`: `enum FinalStatus { Included, Reverted, Expired, Unknown }`; `struct ReceiptModel { submission_id: String, final_status: FinalStatus, realized_deltas: Vec<(AssetId, i128)>, fees_paid: Vec<(AssetId, u128)> }`; `fn reconcile(r: &ReceiptModel) -> Result<RealizedPnl, ReconError>`; `struct RealizedPnl { net: i128, numeraire_note: String }`; **aturan AC-ECON-02: `FinalStatus::Reverted|Expired|Unknown` TIDAK BOLEH menghasilkan realized profit positif** (fail-closed; Unknown → Err atau net ≤ 0).
- `flh-evm-engine` / `flh-solana-engine`: skeleton — `struct EvmEngineConfig { chain_id: ChainId, rpc_origin: Option<String> }` (None default; TIDAK ADA URL default), `struct SolanaEngineConfig { cluster: Cluster, compute_unit_limit: Option<u32>, blockhash_max_age_s: Option<u64> }`; trait lifecycle stub (`fn plan(...) -> Result<Plan, EngineError>` → `EngineError::NotImplemented`) + doc trust-boundary §6.2/§8. Kompilasi-only.
- `flh-adapter-*` (6 crate): `pub struct <Name>Adapter;` impl `info()` (nama, `ProtocolKind`, `status() -> VerificationStatus { Unsupported }`); trait `FlashLoanAdapter { fn encode_flash_borrow(&self, ...) -> Result<Vec<u8>, AdapterError>; fn validate_callback(&self, ctx: &CallbackContext) -> Result<(), AdapterError>; fn encode_repayment(&self, ...) -> Result<Vec<u8>, AdapterError>; }` — `encode_*` → `AdapterError::NotImplemented` (tanpa alloy; tidak ada alamat live); `validate_callback` implement cek nyata: caller harus = venue allowlisted, chain cocok, token cocok, amount cocok, snapshot fresh (uji spoof → tolak, AC-SEC-01). `CallbackContext { caller: VenueRef, chain: ChainRef, token: AssetId, amount: Amount, snapshot: SnapshotRef }`. Doc comment tiap adapter WAJIB memuat perbedaan §5: Aave (`flashLoanSimple` 1-aset vs `flashLoan` multi/utang variabel), Balancer (`receiveFlashLoan`, transfer balik eksplisit, `feeAmounts` aktual), UniV2 (fee efektif ≠ 0,3% universal), UniV3 (`uniswapV3FlashCallback`, fee tier + pembulatan ke atas), Kamino (fee dari reserve aktual; contoh 0,001% hanya contoh), Solend (**inactive** sampai deployment diverifikasi — §6.4).
- `flh-scanner` (apps): bin — embed 1 fixture snapshot → discover → simulate_full → RiskGate.evaluate → cetak laporan baris `APPROVED/REJECTED | id | reasons` (FR-10) ke stdout; tanpa argumen jaringan.
- `flh-executor` (apps): bin + lib — `pub fn should_start(cfg_present: bool, enable_flag: bool, kill_engaged: bool) -> Result<StartReason, RefuseReason>`; default (tanpa cfg/flag) → `RefuseReason::DisabledByDefault` (§6.4); `main` memanggil dan keluar exit code 2 saat menolak + cetak alasan.

## Integrasi

- Cargo.toml workspace (dibuat FLH-02a) memuat `[workspace.dependencies]` path untuk SEMUA crate di atas; member crates merujuk `flh-domain = { workspace = true }` dst. Sesuai kebutuhan (minimum).
- Integrator (session utama) berwenang menyesuaikan kecil agar kompilasi; perubahan kontrak besar harus dicatat di file ini dengan change note (§18.2 pola).

## Change notes (pola §18.2 — append-only)

| TS | Perubahan | Alasan | Dampak |
|---|---|---|---|
| 2026-11-22 | `RiskGate::evaluate(cand, sim, cfg, kill: &KillSwitch, now_ms)` — param `kill` ditambahkan (FLH-02b) | FR-13: gate WAJIB menolak saat kill switch engaged; mencegah gate dan kill switch terpisah state | Signature beda dari draf awal; semua caller wajib menyediakan kill switch |
| 2026-11-22 | Dep path tambahan: risk-policy→flh-simulator (pemilik tipe SimulationResult), signing-interface→flh-risk-policy (PolicyConfig/KillSwitch), strategy→flh-ingestion (tipe Snapshot), scanner/executor→kombinasi di atas | Kontrak menugaskan tipe milik crate lain; ownership tipe lebih jelas daripada duplikasi | Tetap zero external dependency; graph dep DAG, tanpa siklus |
| 2026-11-22 | Adapter memakai enum lokal `AdapterStatus::Unsupported` per crate (bukan flh_registry::VerificationStatus) | Skeleton crate adapter berdiri sendiri sebelum registry wiring | Setara semantik (semua Unsupported); penyatuan ke registry enum dijadwalkan saat wiring FLH-18 |
| 2026-11-22 | `SearchLimits` menambah field `now_ms` (determinisme discover; freshness dievaluasi per panggilan) | FR-02/P-07 freshness; hindari jam dinding nondeterministik di discovery | Caller menyediakan now_ms eksplisit |
| 2026-11-22 | Simulator: `est_repayment` fixture = principal (premium 0 di fixture) — gate WAJIB menolak tanpa premium aktual | Fixture skeleton tanpa tarif protokol (§12.4: fee tidak di-hard-code) | Tidak ada path profit palsu; fail-closed teruji |
| 2026-12-14 | `PolicyConfig` + `max_drawdown_bps: Option<u32>`; modul `drawdown` port QNA; config executor `policy.max_drawdown_bps` (1..=10000) + preflight wajib set | Owner ratifikasi 1000 bps (10%) 2026-12-14, bisa diedit di config; default `None` fail-closed | `RiskGate::evaluate` tidak berubah (field di luar signature gate seperti daily/slippage); penegakan vs equity menunggu sumber equity H-02 |
