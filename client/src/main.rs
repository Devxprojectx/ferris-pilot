#![allow(dead_code)]

mod config;
mod overlay;
mod protocol;
mod target_lock;
mod tools;
mod transport;
mod windows;

use config::GithubConnection;
use eframe::egui;
use target_lock::TargetLock;

#[derive(Default)]
struct FerrisPilotApp {
    paired: bool,
    lock: TargetLock,
    github_url: String,
    pairing_code: String,
    connection_status: String,
}

impl eframe::App for FerrisPilotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            overlay::draw_status(ui, self.paired, &self.lock);
            ui.separator();
            ui.heading("GitHub Mode connection");
            ui.small("Paste the forwarded portal URL and pairing code, or paste the portal's copied connection string into the URL field.");
            ui.horizontal(|ui| {
                ui.label("Codespace URL / connection string");
                ui.text_edit_singleline(&mut self.github_url);
            });
            ui.horizontal(|ui| {
                ui.label("Pairing code");
                ui.text_edit_singleline(&mut self.pairing_code);
            });
            if ui.button("Connect to Codespace").clicked() {
                match GithubConnection::parse(&self.github_url, (!self.pairing_code.is_empty()).then_some(self.pairing_code.as_str())) {
                    Ok(connection) => {
                        self.connection_status = format!("Ready: {} · code {}", connection.endpoint, connection.pairing_code);
                        self.paired = true;
                    }
                    Err(error) => self.connection_status = error,
                }
            }
            if !self.connection_status.is_empty() {
                ui.label(&self.connection_status);
            }
            if ui.button("Acquire desktop target").clicked() {
                self.lock.acquire("desktop");
            }
            if ui.button("Release target").clicked() {
                self.lock.release();
            }
            ui.label(windows::native_status());
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "FerrisPilot",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::<FerrisPilotApp>::default())),
    )
}
