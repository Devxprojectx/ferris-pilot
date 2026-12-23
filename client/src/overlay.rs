use crate::target_lock::TargetLock;
use egui::{Color32, Ui};

pub fn draw_status(ui: &mut Ui, paired: bool, lock: &TargetLock) {
    ui.heading("FerrisPilot");
    ui.colored_label(
        if paired {
            Color32::GREEN
        } else {
            Color32::YELLOW
        },
        if paired { "Paired" } else { "Pairing required" },
    );
    ui.label(if lock.owns("desktop") {
        "Target: desktop"
    } else {
        "Target: none"
    });
    ui.small("Local-safe mode · no provider network calls");
}
