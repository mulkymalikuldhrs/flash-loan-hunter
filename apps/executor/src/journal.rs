//! Append-only intent/ledger journal untuk `flh-executor` (T1.1).
//!
//! Skema: setiap baris adalah `seq <sep> intent_id <sep> payload` dengan
//! `sep = 0x1F` (unit separator) dan escaping `\n`, `\\`, `\r`, dan 0x1F
//! pada `intent_id`/payload. Tidak memakai crate eksternal (zero external deps).
//!
//! Provenance: Blueprint v0.4 — FR-13 (kill switch), R1 (tidak ada transaksi
//! live), R9 (tidak ada secret di log).
//!
//! Modul ini TIDAK memegang key, TIDAK menandatangani, TIDAK mengirim.
//! Ia hanya menyimpan/memuat baris journal agar restart tidak kehilangan
//! pending/loss/intent (T1.1) dan sebagai dasar state-before-send (T1.2/T2.2).

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

const SEP: char = '\u{1f}';

/// Escape string agar aman dalam satu baris journal: `\\` → `\\\\`,
/// `\n` → `\\n`, `\r` → `\\r`, `SEP` → `\\u`.
fn escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    for c in input.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            SEP => out.push_str("\\u"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape(input: &str) -> Option<String> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            'u' => out.push(SEP),
            _ => return None,
        }
    }
    Some(out)
}

fn parse_line(line: &str) -> Option<(u64, String, String)> {
    let mut parts = line.splitn(3, SEP);
    let seq_s = parts.next()?;
    let intent_id_s = parts.next()?;
    let payload = parts.next()?.to_string();
    let seq: u64 = seq_s.parse().ok()?;
    let intent_id = unescape(intent_id_s)?;
    let payload = unescape(&payload)?;
    Some((seq, intent_id, payload))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalEntry {
    pub seq: u64,
    pub intent_id: String,
    pub payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalError {
    Io(String),
    CorruptLine {
        line_no: usize,
        reason: &'static str,
    },
}

impl std::fmt::Display for JournalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JournalError::Io(msg) => write!(f, "journal io: {msg}"),
            JournalError::CorruptLine { line_no, reason } => {
                write!(f, "journal baris corrupt {line_no}: {reason}")
            }
        }
    }
}

impl std::error::Error for JournalError {}

/// Journal append-only berbasis file. Tidak thread-safe antar proses;
/// satu proses/executor satu file.
#[derive(Clone, Debug)]
pub struct Journal {
    path: PathBuf,
    entries: Vec<JournalEntry>,
    next_seq: u64,
}

impl Journal {
    /// Buka/jurnal file. File tidak ada → dibuat. Baris terakhir tanpa newline
    /// (sisa crash) diabaikan; baris tengah corrupt → error (fail-closed).
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, JournalError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| JournalError::Io(e.to_string()))?;
            }
        }
        let mut entries: Vec<JournalEntry> = Vec::new();
        let mut next_seq: u64 = 0;

        if path.exists() {
            let total_len = fs::metadata(&path)
                .map_err(|e| JournalError::Io(e.to_string()))?
                .len();
            let file = File::open(&path).map_err(|e| JournalError::Io(e.to_string()))?;
            let mut reader = BufReader::new(file);
            let mut raw: Vec<u8> = Vec::new();
            let mut line_no: usize = 0;
            let mut valid_len: u64 = 0;

            loop {
                raw.clear();
                let n = reader
                    .read_until(b'\n', &mut raw)
                    .map_err(|e| JournalError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                line_no += 1;
                let has_newline = n > 0 && raw.last().copied() == Some(b'\n');
                let text = match std::str::from_utf8(&raw) {
                    Ok(s) => s.trim_end_matches(['\n', '\r']),
                    Err(_) => {
                        if has_newline {
                            return Err(JournalError::CorruptLine {
                                line_no,
                                reason: "baris bukan UTF-8 valid",
                            });
                        }
                        break;
                    }
                };
                if !has_newline {
                    // Baris terakhir tanpa newline → sisa crash, diabaikan.
                    break;
                }
                valid_len += n as u64;
                if text.is_empty() {
                    continue;
                }
                if let Some((seq, intent_id, payload)) = parse_line(text) {
                    let next = seq.checked_add(1).ok_or(JournalError::CorruptLine {
                        line_no,
                        reason: "seq overflow",
                    })?;
                    next_seq = next_seq.max(next);
                    entries.push(JournalEntry {
                        seq,
                        intent_id,
                        payload,
                    });
                } else {
                    return Err(JournalError::CorruptLine {
                        line_no,
                        reason: "baris tidak dapat diparse",
                    });
                }
            }
            // Potong sisa crash (baris terakhir tanpa newline) agar append
            // berikutnya tidak menempel pada fragmen korup.
            if total_len > valid_len {
                let f = OpenOptions::new()
                    .write(true)
                    .open(&path)
                    .map_err(|e| JournalError::Io(e.to_string()))?;
                f.set_len(valid_len)
                    .map_err(|e| JournalError::Io(e.to_string()))?;
            }
        }

        Ok(Self {
            path,
            entries,
            next_seq,
        })
    }

    /// Append record dengan fsync. Baris terakhir yang terpotong saat crash
    /// akan diabaikan saat recovery; baris tengah corrupt tetap error.
    pub fn append(&mut self, intent_id: &str, payload: &str) -> Result<JournalEntry, JournalError> {
        let seq = self.next_seq;
        let next_seq = seq.checked_add(1).ok_or(JournalError::CorruptLine {
            line_no: 0,
            reason: "seq overflow",
        })?;
        let entry = JournalEntry {
            seq,
            intent_id: intent_id.to_string(),
            payload: payload.to_string(),
        };
        let line = format!(
            "{seq}{SEP}{intent}{SEP}{payload}\n",
            seq = seq,
            intent = escape(intent_id),
            payload = escape(payload),
        );
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&self.path)
            .map_err(|e| JournalError::Io(e.to_string()))?;
        file.write_all(line.as_bytes())
            .map_err(|e| JournalError::Io(e.to_string()))?;
        file.flush().map_err(|e| JournalError::Io(e.to_string()))?;
        file.sync_all()
            .map_err(|e| JournalError::Io(e.to_string()))?;
        self.next_seq = next_seq;
        self.entries.push(entry.clone());
        Ok(entry)
    }

    pub fn get(&self, intent_id: &str) -> Vec<JournalEntry> {
        self.entries
            .iter()
            .filter(|e| e.intent_id == intent_id)
            .cloned()
            .collect()
    }

    pub fn contains(&self, intent_id: &str) -> bool {
        self.entries.iter().any(|e| e.intent_id == intent_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("flh-journal-test-{}-{}", name, std::process::id()))
    }

    #[test]
    fn append_get_contains_len() {
        let path = tmp("append");
        let _ = fs::remove_file(&path);
        let mut j = Journal::open(&path).expect("buka baru");
        assert!(j.is_empty());
        j.append("i1", "payload-1").expect("append");
        j.append("i1", "payload-2").expect("append");
        j.append("i2", "pay\nwith\nnewline").expect("append");
        assert_eq!(j.len(), 3);
        assert_eq!(j.get("i1").len(), 2);
        assert_eq!(j.get("i2").len(), 1);
        assert!(j.contains("i1"));
        assert!(!j.contains("i3"));
        assert_eq!(j.get("i2")[0].payload, "pay\nwith\nnewline");
    }

    #[test]
    fn reopen_preserves_entries() {
        let path = tmp("reopen");
        let _ = fs::remove_file(&path);
        let mut j = Journal::open(&path).expect("buka");
        j.append("i1", "p1").expect("append");
        j.append("i1", "p2").expect("append");
        j.append("i2", "dummy").expect("append");
        let j2 = Journal::open(&path).expect("buka");
        assert_eq!(j2.get("i1").len(), 2);
        assert_eq!(j2.get("i2").len(), 1);
        assert!(j2.contains("i1"));
        assert!(!j2.contains("i3"));
    }

    #[test]
    fn next_seq_continues_after_reopen() {
        let path = tmp("seq");
        let _ = fs::remove_file(&path);
        let mut j = Journal::open(&path).expect("buka");
        j.append("i1", "p1").expect("append");
        j.append("i1", "p2").expect("append");
        let mut j2 = Journal::open(&path).expect("reopen");
        let new = j2.append("i2", "p3").expect("append");
        assert_eq!(new.seq, 2);
        let j3 = Journal::open(&path).expect("reopen 2");
        assert_eq!(j3.get("i2")[0].seq, 2);
    }

    #[test]
    fn missing_file_is_empty() {
        let path = tmp("missing");
        let _ = fs::remove_file(&path);
        let j = Journal::open(&path).expect("buka");
        assert!(j.is_empty());
    }

    #[test]
    fn truncated_last_line_ignored() {
        let path = tmp("truncated");
        let _ = fs::remove_file(&path);
        let full = format!("0{SEP}i1{SEP}payload\n");
        let truncated = format!("1{SEP}i2{SEP}pay");
        fs::write(&path, format!("{full}{truncated}")).expect("write truncated");
        let j = Journal::open(&path).expect("buka trunc");
        assert_eq!(j.get("i1").len(), 1);
        assert_eq!(j.get("i2").len(), 0);
        assert!(j.contains("i1"));
        assert!(!j.contains("i2"));
    }

    #[test]
    fn corrupt_middle_line_rejected() {
        let path = tmp("corrupt");
        let _ = fs::remove_file(&path);
        let text = format!("0{SEP}i1{SEP}p1\nbaris-corrupt-tanpa-separator\n2{SEP}i3{SEP}p3\n");
        fs::write(&path, text).expect("tulis corrupt");
        let err = Journal::open(&path).expect_err("baris corrupt tengah harus ditolak");
        assert!(matches!(err, JournalError::CorruptLine { .. }));
    }

    #[test]
    fn torn_tail_truncated_then_append_reopens_clean() {
        let path = tmp("torn-truncate");
        let _ = fs::remove_file(&path);
        let full = format!("0{SEP}i1{SEP}payload\n");
        fs::write(&path, format!("{full}1{SEP}i2{SEP}pay")).expect("write torn");
        let mut j = Journal::open(&path).expect("buka torn");
        j.append("i3", "p3").expect("append setelah trunc");
        let j2 = Journal::open(&path).expect("reopen bersih");
        assert_eq!(j2.len(), 2);
        assert_eq!(j2.get("i3").len(), 1);
    }

    #[test]
    fn seq_max_is_corrupt_not_panic() {
        let path = tmp("seq-max");
        let _ = fs::remove_file(&path);
        let text = format!("{}{SEP}i1{SEP}p\n", u64::MAX);
        fs::write(&path, text).expect("write max");
        let err = Journal::open(&path).expect_err("seq MAX harus corrupt, bukan panic");
        assert!(matches!(err, JournalError::CorruptLine { .. }));
    }

    #[test]
    fn separator_in_payload_round_trips() {
        let path = tmp("sep");
        let _ = fs::remove_file(&path);
        let mut j = Journal::open(&path).expect("buka");
        j.append("i\\1", &format!("a{SEP}b\\c\nd")).expect("append");
        let j2 = Journal::open(&path).expect("reopen");
        assert_eq!(j2.len(), 1);
        assert_eq!(j2.get("i\\1")[0].payload, format!("a{SEP}b\\c\nd"));
    }
}
