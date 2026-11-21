//! Entry point bin `flh-executor` — disabled by default (§6.4, FR-13, §8.1).
//!
//! Provenance: Blueprint v0.4 (sha256 `993903aa...`) §6.4, FR-13, §8.1, R1 (tidak ada
//! transaksi live), R9 (tidak ada secret di log).
//!
//! Perilaku:
//! - Baca presence `FLH_EXECUTOR_CONFIG` dan flag `FLH_EXECUTOR_ENABLE` — **nilai path/config
//!   tidak pernah dicetak** (R9/§7.2: tidak ada secret di repo/log/artefak).
//! - Panggil `should_start(cfg_present, enable_flag, kill_engaged)`.
//! - Saat menolak: cetak `EXECUTOR REFUSED: <alasan> (blueprint §6.4 disabled-by-default)`
//!   lalu keluar dengan exit code 2.
//! - Saat diizinkan: skeleton tetap TIDAK melakukan apa pun — tidak ada signing/submission
//!   yang diimplementasikan (§8.1); keluar 0 dengan catatan eksplisit.
//!
//! Catatan integrasi: sumber kill switch runtime (FR-13) belum disambungkan pada bin ini —
//! butuh keputusan owner (control plane). Executor tetap fail-closed karena
//! disabled-by-default; integrator WAJIB menyambungkan kontrol kill sebelum aktivasi apa pun.

use flh_executor::{should_start, StartReason};

fn main() {
    // Presence saja — path config bisa sensitif; nilainya tidak pernah dicetak (R9).
    let cfg_present = std::env::var_os("FLH_EXECUTOR_CONFIG").is_some();
    // Flag enable: nilai boolean eksplisit; bukan secret, tapi tetap tidak dicetak nilainya.
    let enable_flag = match std::env::var("FLH_EXECUTOR_ENABLE") {
        Ok(value) => matches!(
            value.as_str(),
            "1" | "true" | "TRUE" | "True" | "yes" | "YES" | "on" | "ON"
        ),
        Err(_) => false,
    };
    // kill_engaged: kontrol kill switch runtime FR-13 di control plane; bin ini belum
    // menyambungkan sumbernya (butuh keputusan owner). Default false di sini HANYA karena
    // gate start tetap fail-closed (disabled-by-default) tanpa config+enable eksplisit.
    let kill_engaged = false;

    match should_start(cfg_present, enable_flag, kill_engaged) {
        Ok(StartReason::Enabled) => {
            println!(
                "EXECUTOR START PERMITTED (skeleton): tidak ada signing/submission yang diimplementasikan — keluar tanpa aksi (blueprint §6.4, §8.1)."
            );
        }
        Err(reason) => {
            println!("EXECUTOR REFUSED: {reason} (blueprint §6.4 disabled-by-default)");
            // Satu-satunya penggunaan process::exit yang diizinkan pada workspace (kontrak).
            std::process::exit(2);
        }
    }
}
