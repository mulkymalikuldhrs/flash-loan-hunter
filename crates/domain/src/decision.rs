//! [`PolicyDecision`] — hasil evaluasi risk gate (FR-10: setiap keputusan wajib beralasan).
//!
//! Provenance: Blueprint v0.4 (sha256 993903aa5b2d235c1be30bfd0e10910573fec0e5e4703fe3fd18ebda65b932d3)
//! FR-10 (alasan wajib untuk kandidat diterima MAUPUN ditolak), §16.2.3 (fail-closed);
//! kontrak SPEC-CONTRACT.md (`PolicyDecision`).

use crate::amount::Amount;

/// Keputusan policy gate. Kedua varian WAJIB membawa `reasons` non-empty (FR-10);
/// penegakan non-empty ada di pembuat keputusan (flh-risk-policy), tipe ini menyimpannya
/// apa adanya agar alasan tetap direkam untuk audit (P-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDecision {
    /// Lolos gate. `net_profit` adalah hasil rumus konservatif §4.1.
    Approved {
        net_profit: Amount,
        reasons: Vec<String>,
    },
    /// Ditolak/ditahan — bentuk default fail-closed ketika data/limit tidak cukup.
    Rejected { reasons: Vec<String> },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decisions_carry_reasons_fr10() {
        let approved = PolicyDecision::Approved {
            net_profit: Amount::new(85, 6),
            reasons: vec![
                "net_profit >= min_net_profit (fixture)".to_string(),
                "data fresh".to_string(),
            ],
        };
        let rejected = PolicyDecision::Rejected {
            reasons: vec!["gas_or_compute unknown (fail-closed, FR-06)".to_string()],
        };
        match &approved {
            PolicyDecision::Approved {
                net_profit,
                reasons,
            } => {
                assert_eq!(net_profit.raw(), 85);
                assert!(!reasons.is_empty());
            }
            _ => unreachable!(),
        }
        match &rejected {
            PolicyDecision::Rejected { reasons } => assert!(!reasons.is_empty()),
            _ => unreachable!(),
        }
        assert_ne!(approved, rejected);
    }
}
