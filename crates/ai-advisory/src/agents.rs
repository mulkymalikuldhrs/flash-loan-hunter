//! Proposal-only agent plane (§8, §12 rule 7): agen BISA mengusulkan, TIDAK
//! menandatangani/mengirim/ubah limit/key. Crate ini tidak punya kemampuan eksekusi;
//! `ProposalAction` sengaja tidak punya variant sign/submit/execute (invarian terjaga
//! oleh tipe, bukan konvensi). Std-only, tanpa network, tanpa I/O.

/// Jenis aksi yang boleh diusulkan. Tidak ada variant yang mengeksekusi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalAction {
    Monitor,
    FlagAnomaly,
    ProposeIntent,
    /// Rekomendasi perubahan konfigurasi — wajib approval owner; bukan eksekusi.
    RecommendConfigChange,
}

impl ProposalAction {
    /// Invarian: tidak ada aksi yang mengeksekusi/transaksi.
    pub fn is_executing(self) -> bool {
        false
    }

    fn tag(self) -> &'static str {
        match self {
            ProposalAction::Monitor => "monitor",
            ProposalAction::FlagAnomaly => "anomaly",
            ProposalAction::ProposeIntent => "intent",
            ProposalAction::RecommendConfigChange => "config",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    pub id: String,
    pub action: ProposalAction,
    pub summary: String,
    pub rationale: String,
    /// 0..=100.
    pub confidence: u8,
}

/// Snapshot ringkas yang dibutuhkan proposer (data saja, tanpa I/O/network).
#[derive(Clone, Debug, Default)]
pub struct AgentSnapshot {
    pub ai_enabled: bool,
    pub advisory_only: bool,
    pub dry_run: bool,
    pub anomaly: bool,
    pub signal_present: bool,
}

/// Tambah satu proposisi kalau belum mencapai `max` (helper murni, tanpa closure borrow).
fn push_proposal(
    out: &mut Vec<Proposal>,
    max: usize,
    action: ProposalAction,
    summary: &str,
    rationale: &str,
    conf: u8,
) {
    if out.len() >= max {
        return;
    }
    out.push(Proposal {
        id: format!("prop-{}-{}", action.tag(), out.len() + 1),
        action,
        summary: summary.to_string(),
        rationale: rationale.to_string(),
        confidence: conf,
    });
}

/// Hasil proposisi. Kosong kalau bukan read-only advisory atau AI nonaktif (fail-closed).
pub fn propose(snapshot: &AgentSnapshot, max: usize) -> Vec<Proposal> {
    if !snapshot.ai_enabled || !snapshot.advisory_only || max == 0 {
        return Vec::new();
    }
    let mut out: Vec<Proposal> = Vec::new();
    if snapshot.anomaly {
        push_proposal(
            &mut out,
            max,
            ProposalAction::FlagAnomaly,
            "anomali terdeteksi",
            "snapshot memflag anomaly",
            80,
        );
    }
    if snapshot.signal_present {
        push_proposal(
            &mut out,
            max,
            ProposalAction::ProposeIntent,
            "sinyal terdeteksi",
            "snapshot memuat signal_present",
            60,
        );
    }
    if snapshot.dry_run {
        push_proposal(
            &mut out,
            max,
            ProposalAction::RecommendConfigChange,
            "pertahankan dry-run/paper",
            "mode paper/dry-run aktif",
            50,
        );
    }
    if out.is_empty() {
        push_proposal(
            &mut out,
            max,
            ProposalAction::Monitor,
            "pantau",
            "tidak ada aksi khusus",
            10,
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposals_are_disabled_without_advisory_only() {
        let s = AgentSnapshot {
            ai_enabled: true,
            advisory_only: false,
            dry_run: true,
            anomaly: true,
            signal_present: true,
        };
        assert!(propose(&s, 5).is_empty());
    }

    #[test]
    fn proposals_are_disabled_when_ai_disabled() {
        let s = AgentSnapshot {
            ai_enabled: false,
            advisory_only: true,
            ..Default::default()
        };
        assert!(propose(&s, 5).is_empty());
    }

    #[test]
    fn proposals_capped_and_never_execute() {
        let s = AgentSnapshot {
            ai_enabled: true,
            advisory_only: true,
            dry_run: true,
            anomaly: true,
            signal_present: true,
        };
        let ps = propose(&s, 2);
        assert!(!ps.is_empty() && ps.len() <= 2);
        assert!(ps.iter().all(|p| !p.action.is_executing()));
    }

    #[test]
    fn empty_snapshot_falls_back_to_monitor() {
        let s = AgentSnapshot {
            ai_enabled: true,
            advisory_only: true,
            ..Default::default()
        };
        let ps = propose(&s, 5);
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0].action, ProposalAction::Monitor);
    }
}
