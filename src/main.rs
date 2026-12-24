#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod engine;
mod ui;

use eframe::egui;
use ui::LoopstationApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        vsync: false,
        viewport: egui::ViewportBuilder::default()
            .with_title("Loopstation")
            .with_inner_size([1180.0, 700.0])
            .with_min_inner_size([920.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Loopstation",
        options,
        Box::new(|cc| Ok(Box::new(LoopstationApp::new(cc)))),
    )
}
