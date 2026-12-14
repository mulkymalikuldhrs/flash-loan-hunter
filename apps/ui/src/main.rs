//! Dashboard paper untuk FLH (egui/eframe).
//! Membaca `flh.toml`, menampilkan status, dan memuat ulang. Tidak menandatangani/mengirim/
//! mengubah limit/key. Secret ditampilkan sebagai referensi, bukan nilai.

#![forbid(unsafe_code)]

use eframe::egui;
use std::path::{Path, PathBuf};

fn get<'a>(v: &'a toml::Value, path: &str) -> Option<&'a toml::Value> {
    path.split('.').try_fold(v, |cur, k| cur.get(k))
}

fn s(v: Option<&toml::Value>) -> String {
    v.and_then(|x| x.as_str()).unwrap_or("-").to_string()
}
fn b(v: Option<&toml::Value>) -> String {
    v.and_then(|x| x.as_bool())
        .map(|x| x.to_string())
        .unwrap_or_else(|| "-".to_string())
}
fn i(v: Option<&toml::Value>) -> String {
    v.and_then(|x| x.as_integer())
        .map(|x| x.to_string())
        .unwrap_or_else(|| "-".to_string())
}

/// Kelasifikasi kill switch dari isi file kontrol (sumber: guard.rs / main.rs).
/// None = env FLH_KILL_SWITCH tidak diset -> fail-closed.
fn classify_kill(content: Option<&str>) -> String {
    match content {
        None => "not configured (fail-closed: executor refuses)".to_string(),
        Some(t) if t.trim().is_empty() => "ENGAGED (empty = fail-closed)".to_string(),
        Some(t) if t.trim_start().starts_with("disengaged") => {
            let note = t.trim_start()["disengaged".len()..].trim();
            if note.is_empty() {
                "ENGAGED (disengaged tanpa catatan = fail-closed)".to_string()
            } else {
                "DISENGAGED".to_string()
            }
        }
        Some(t) if t.trim_start().starts_with("engaged") => "ENGAGED".to_string(),
        Some(_) => "ENGAGED (unrecognized = fail-closed)".to_string(),
    }
}

fn kill_status() -> String {
    match std::env::var_os("FLH_KILL_SWITCH") {
        Some(p) => match std::fs::read_to_string(Path::new(&p)) {
            Ok(t) => classify_kill(Some(&t)),
            Err(e) => format!("read error: {e} (fail-closed)"),
        },
        None => classify_kill(None),
    }
}

/// Setel `risk.max_drawdown_bps` (bps) pada tabel config, buat bila belum ada.
/// Mengembalikan false bila bentuk tabel tidak sesuai (pemanggil menolak simpan).
fn set_risk_drawdown(value: &mut toml::Value, bps: i64) -> bool {
    let Some(table) = value.as_table_mut() else {
        return false;
    };
    let risk = table
        .entry("risk".to_string())
        .or_insert_with(|| toml::Value::Table(Default::default()));
    let Some(risk_table) = risk.as_table_mut() else {
        return false;
    };
    risk_table.insert("max_drawdown_bps".to_string(), toml::Value::Integer(bps));
    true
}

fn ledger_tail(config: &toml::Value, n: usize) -> String {
    let Some(p) = get(config, "executor.ledger_file").and_then(|v| v.as_str()) else {
        return "-".to_string();
    };
    if p.is_empty() || p == "-" {
        return "-".to_string();
    }
    match std::fs::read_to_string(p) {
        Ok(text) => {
            let lines: Vec<&str> = text.lines().collect();
            if lines.is_empty() {
                return "(kosong)".to_string();
            }
            let start = lines.len().saturating_sub(n);
            format!(
                "{} baris; terakhir:\n{}",
                lines.len(),
                lines[start..].join("\n")
            )
        }
        Err(e) => format!("read error: {e}"),
    }
}

struct UiApp {
    path: PathBuf,
    value: toml::Value,
    config_text: String,
    ledger: String,
    status: String,
    last_refresh: std::time::Instant,
    drawdown_input: String,
}

impl UiApp {
    fn load(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let value: toml::Value =
            toml::from_str(&text).unwrap_or_else(|_| toml::Value::Table(Default::default()));
        let ledger = ledger_tail(&value, 5);
        let status = if text.is_empty() {
            "kosong".to_string()
        } else {
            "loaded".to_string()
        };
        let drawdown_input = get(&value, "risk.max_drawdown_bps")
            .and_then(|v| v.as_integer())
            .map(|n| n.to_string())
            .unwrap_or_else(|| "1000".to_string());
        UiApp {
            path: path.to_path_buf(),
            value,
            config_text: text,
            ledger,
            status,
            last_refresh: std::time::Instant::now(),
            drawdown_input,
        }
    }

    fn refresh_dynamic(&mut self) {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => {
                if let Ok(v) = toml::from_str::<toml::Value>(&text) {
                    self.value = v;
                }
                self.ledger = ledger_tail(&self.value, 5);
                self.status = "re-read".to_string();
            }
            Err(e) => self.status = format!("read error: {e}"),
        }
    }

    fn validate(&self) -> Result<toml::Value, String> {
        toml::from_str::<toml::Value>(&self.config_text).map_err(|e| format!("parse error: {e}"))
    }

    fn save(&mut self) -> String {
        match self.validate() {
            Ok(v) => {
                self.value = v;
                match std::fs::write(&self.path, &self.config_text) {
                    Ok(_) => {
                        self.ledger = ledger_tail(&self.value, 5);
                        format!("saved: {}", self.path.display())
                    }
                    Err(e) => format!("write error: {e}"),
                }
            }
            Err(e) => e,
        }
    }
}

impl eframe::App for UiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= std::time::Duration::from_secs(2) {
            self.refresh_dynamic();
            self.last_refresh = std::time::Instant::now();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.heading("FLH — dashboard paper");
            ui.label(format!("config: {}", self.path.display()));
            ui.label(format!("status: {}", self.status));
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label("MODE: paper (dry-run). UI tidak menandatangani/mengirim/ubah limit/key.");
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::CollapsingHeader::new("app").show(ui, |ui| {
                    ui.label(format!("env: {}", s(get(&self.value, "app.env"))));
                    ui.label(format!("timezone: {}", s(get(&self.value, "app.timezone"))));
                });
                egui::CollapsingHeader::new("executor").show(ui, |ui| {
                    ui.label(format!(
                        "poll_ms: {}",
                        i(get(&self.value, "executor.poll_ms"))
                    ));
                    ui.label(format!(
                        "receipt_polls: {}",
                        i(get(&self.value, "executor.receipt_polls"))
                    ));
                    ui.label(format!(
                        "max_cycles: {}",
                        i(get(&self.value, "executor.max_cycles"))
                    ));
                    ui.label(format!(
                        "dry_run: {}",
                        b(get(&self.value, "executor.dry_run"))
                    ));
                    ui.label(format!(
                        "intent_file: {}",
                        s(get(&self.value, "executor.intent_file"))
                    ));
                    ui.label(format!(
                        "ledger_file: {}",
                        s(get(&self.value, "executor.ledger_file"))
                    ));
                });
                egui::CollapsingHeader::new("bridge").show(ui, |ui| {
                    ui.label(format!(
                        "chain_id: {}",
                        i(get(&self.value, "bridge.chain_id"))
                    ));
                    ui.label(format!(
                        "signer_endpoint: {}",
                        s(get(&self.value, "bridge.signer_endpoint"))
                    ));
                    ui.label(format!(
                        "signer_secret_ref: {}",
                        s(get(&self.value, "bridge.signer_secret_ref"))
                    ));
                });
                egui::CollapsingHeader::new("risk").show(ui, |ui| {
                    ui.label(format!(
                        "min_net_profit: {}",
                        s(get(&self.value, "risk.min_net_profit"))
                    ));
                    ui.label(format!(
                        "max_gas_or_compute: {}",
                        s(get(&self.value, "risk.max_gas_or_compute"))
                    ));
                    ui.label(format!(
                        "daily_loss_limit: {}",
                        s(get(&self.value, "risk.daily_loss_limit"))
                    ));
                    ui.label(format!(
                        "max_slippage_bps: {}",
                        i(get(&self.value, "risk.max_slippage_bps"))
                    ));
                    ui.label(format!(
                        "max_drawdown_bps: {}",
                        i(get(&self.value, "risk.max_drawdown_bps"))
                    ));
                    ui.label(format!(
                        "freshness_limit_ms: {}",
                        i(get(&self.value, "risk.freshness_limit_ms"))
                    ));
                });
                egui::CollapsingHeader::new("settings: risk drawdown (paper)").show(ui, |ui| {
                    ui.label("Batas drawdown dari puncak equity (bps; 1000 = 10%). Rentang sah 1..=10000. Ini hanya menulis config paper; executor live membaca kunci policy.max_drawdown_bps di live.conf-nya sendiri.");
                    ui.horizontal(|ui| {
                        ui.label("max_drawdown_bps:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.drawdown_input)
                                .desired_width(90.0),
                        );
                        if ui.button("Terapkan + Save").clicked() {
                            self.status = match self.drawdown_input.trim().parse::<i64>() {
                                Ok(bps) if (1..=10_000).contains(&bps) => {
                                    match toml::from_str::<toml::Value>(&self.config_text) {
                                        Ok(mut v) => {
                                            if set_risk_drawdown(&mut v, bps) {
                                                match toml::to_string(&v) {
                                                    Ok(text) => {
                                                        self.config_text = text;
                                                        self.save()
                                                    }
                                                    Err(e) => format!("serialisasi gagal: {e}"),
                                                }
                                            } else {
                                                "bentuk tabel [risk] tidak sesuai".to_string()
                                            }
                                        }
                                        Err(e) => format!("parse error: {e}"),
                                    }
                                }
                                _ => "max_drawdown_bps tidak valid (harus 1..=10000)".to_string(),
                            };
                        }
                    });
                });
                egui::CollapsingHeader::new("ui").show(ui, |ui| {
                    ui.label(format!("backend: {}", s(get(&self.value, "ui.backend"))));
                    ui.label(format!("bind: {}", s(get(&self.value, "ui.bind"))));
                });
                egui::CollapsingHeader::new("ai").show(ui, |ui| {
                    ui.label(format!("enabled: {}", b(get(&self.value, "ai.enabled"))));
                    ui.label(format!(
                        "advisory_only: {}",
                        b(get(&self.value, "ai.advisory_only"))
                    ));
                    ui.label(format!(
                        "max_proposals_per_cycle: {}",
                        i(get(&self.value, "ai.max_proposals_per_cycle"))
                    ));
                });

                egui::CollapsingHeader::new("system (kill switch & ledger)").show(ui, |ui| {
                    ui.label(format!("kill: {}", kill_status()));
                    ui.label(self.ledger.clone());
                });

                egui::CollapsingHeader::new("editor konfigurasi (paper)").show(ui, |ui| {
                    ui.label("Edit lalu Validate/Save. Jangan tempel secret di sini (pakai referensi/keychain).");
                    egui::TextEdit::multiline(&mut self.config_text)
                        .desired_width(f32::INFINITY)
                        .show(ui);
                    ui.horizontal(|ui| {
                        if ui.button("Validate").clicked() {
                            self.status = match self.validate() {
                                Ok(_) => "valid TOML".to_string(),
                                Err(e) => e,
                            };
                        }
                        if ui.button("Save").clicked() {
                            self.status = self.save();
                        }
                        if ui.button("Reload file").clicked() {
                            self.config_text = std::fs::read_to_string(&self.path).unwrap_or_default();
                            self.refresh_dynamic();
                        }
                    });
                });
            });
        });
    }
}

fn default_path() -> PathBuf {
    std::env::var("FLH_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("config/flh.example.toml"))
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 3 && args[1] == "--dump" {
        let app = UiApp::load(Path::new(&args[2]));
        println!("status: {}", app.status);
        println!("env={}", s(get(&app.value, "app.env")));
        println!("dry_run={}", b(get(&app.value, "executor.dry_run")));
        println!("advisory_only={}", b(get(&app.value, "ai.advisory_only")));
        println!(
            "signer_secret_ref={}",
            s(get(&app.value, "bridge.signer_secret_ref"))
        );
        println!("kill={}", kill_status());
        return Ok(());
    }

    let path = default_path();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "FLH dashboard (paper)",
        options,
        Box::new(move |_cc| Ok(Box::new(UiApp::load(&path)))),
    )
}

#[cfg(test)]
mod tests {
    use super::classify_kill;

    #[test]
    fn example_config_parses_and_is_paper() {
        let text = include_str!("../../../config/flh.example.toml");
        let value: toml::Value = toml::from_str(text).expect("example config parses");
        assert_eq!(value["app"]["env"].as_str().unwrap(), "paper");
        assert!(value["executor"]["dry_run"].as_bool().unwrap());
        assert!(value["ai"]["advisory_only"].as_bool().unwrap());
        assert_eq!(
            value["bridge"]["signer_secret_ref"].as_str().unwrap(),
            "env:FLH_SIGNER_KEY_REF"
        );
    }

    #[test]
    fn set_risk_drawdown_inserts_and_updates() {
        let mut v: toml::Value = toml::from_str("[risk]\nmax_slippage_bps = 50\n").expect("parse");
        assert!(super::set_risk_drawdown(&mut v, 500));
        assert_eq!(v["risk"]["max_drawdown_bps"].as_integer(), Some(500));
        assert!(super::set_risk_drawdown(&mut v, 1000));
        assert_eq!(v["risk"]["max_drawdown_bps"].as_integer(), Some(1000));
        let mut empty: toml::Value = toml::from_str("").expect("parse kosong");
        assert!(super::set_risk_drawdown(&mut empty, 250));
        assert_eq!(empty["risk"]["max_drawdown_bps"].as_integer(), Some(250));
    }

    #[test]
    fn kill_classification_is_fail_closed() {
        assert!(classify_kill(None).contains("not configured"));
        assert!(classify_kill(Some("")).contains("ENGAGED"));
        assert!(classify_kill(Some("engaged rpc incident")).contains("ENGAGED"));
        assert!(classify_kill(Some("disengaged")).contains("ENGAGED"));
        assert!(classify_kill(Some("disengaged owner checked")).contains("DISENGAGED"));
        assert!(classify_kill(Some("weird")).contains("ENGAGED"));
    }
}
