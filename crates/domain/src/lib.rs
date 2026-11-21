//! # flh-domain — tipe domain inti Flash Loan Hunter
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! §4.1 (rumus net profit konservatif), §6.4 (struktur workspace), §12 (rules); kontrak API
//! antar-crate: docs/evidence/SPEC-CONTRACT.md (aturan keras 1–9). Blueprint adalah
//! satu-satunya source of truth (§12.13); crate ini tidak membuat kebijakan berbeda.
//!
//! Aturan keras crate ini:
//! - ZERO dependency eksternal (std only; ENV-04 — `cargo test --offline` wajib lulus).
//! - Tidak ada `unsafe` (§17.2); tidak ada panic di library code (expect/unwrap hanya di test).
//! - Uang = fixed-point [`Amount`] pada `u128` raw; TIDAK ADA f32/f64 di logika finansial.
//! - Pembulatan konservatif: biaya/fee dibulatkan KE ATAS (ceil), sisa output/profit KE BAWAH (floor).
//! - Fail-closed: biaya/limit yang tidak diketahui (`None`) → REJECT (§12.4, §16.2.3, FR-06).
//! - Tanpa I/O jaringan, tanpa alamat kontrak live, tanpa key/secret, tanpa fee hard-coded
//!   sebagai "fakta universal" (angka hanya ada di fixture uji yang diberi label).

#![forbid(unsafe_code)]

pub mod amount;
pub mod candidate;
pub mod costs;
pub mod decision;
pub mod ids;

pub use amount::Amount;
pub use candidate::{Candidate, ProtocolKind, RouteLeg, SnapshotRef, VenueRef};
pub use costs::{conservative_net_profit, CostBreakdown, NetProfitError};
pub use decision::PolicyDecision;
pub use ids::{AssetId, ChainId, ChainRef, Cluster, Network};
