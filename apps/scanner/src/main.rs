//! Entry point bin `flh-scanner` (§6.4: apps/scanner "mode read-only").
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa...`) §6.4, FR-10, §7.4 (tanpa signing/
//! submission), ENV-03 (tanpa jaringan). Tanpa argumen jaringan; output = banner + laporan
//! FR-10 ke stdout.
//!
//! Perbedaan dengan executor: scanner TIDAK PERNAH menandatangani atau mengirim apa pun.

#![forbid(unsafe_code)]

fn main() {
    // Banner wajib — dicetak eksplisit oleh main sebelum laporan (§6.4).
    println!("{}", flh_scanner::REPORT_BANNER);
    // Laporan FR-10 (baris APPROVED/REJECTED + ringkasan) dari pipeline fixture offline.
    println!("{}", flh_scanner::run_report());
}
