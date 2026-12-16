mod engine;
mod ui;

use eframe::egui;
use ui::LoopstationApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        vsync: false,
        viewport: egui::ViewportBuilder::default()
            .with_title("Loopstation")
            .with_inner_size([1120.0, 660.0])
            .with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Loopstation",
        options,
        Box::new(|cc| Ok(Box::new(LoopstationApp::new(cc)))),
    )
}
