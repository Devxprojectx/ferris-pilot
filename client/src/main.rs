#![allow(dead_code)]

mod config;
mod overlay;
mod protocol;
mod target_lock;
mod tools;
mod transport;
mod windows;

use eframe::egui;
use target_lock::TargetLock;

#[derive(Default)]
struct FerrisPilotApp {
    paired: bool,
    lock: TargetLock,
}

impl eframe::App for FerrisPilotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            overlay::draw_status(ui, self.paired, &self.lock);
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
