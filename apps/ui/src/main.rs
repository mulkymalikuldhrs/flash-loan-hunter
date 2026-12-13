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

struct UiApp {
    path: PathBuf,
    value: toml::Value,
    status: String,
}

impl UiApp {
    fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<toml::Value>(&text) {
                Ok(value) => UiApp {
                    path: path.to_path_buf(),
                    value,
                    status: "loaded".to_string(),
                },
                Err(e) => UiApp {
                    path: path.to_path_buf(),
                    value: toml::Value::Table(Default::default()),
                    status: format!("parse error: {e}"),
                },
            },
            Err(e) => UiApp {
                path: path.to_path_buf(),
                value: toml::Value::Table(Default::default()),
                status: format!("read error: {e}"),
            },
        }
    }

    fn reload(&mut self) {
        let fresh = Self::load(&self.path);
        self.status = fresh.status;
        self.value = fresh.value;
    }
}

impl eframe::App for UiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
                        "daily_loss_limit: {}",
                        s(get(&self.value, "risk.daily_loss_limit"))
                    ));
                    ui.label(format!(
                        "max_slippage_bps: {}",
                        i(get(&self.value, "risk.max_slippage_bps"))
                    ));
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

                ui.add_space(8.0);
                if ui.button("Reload config").clicked() {
                    self.reload();
                }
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
}
