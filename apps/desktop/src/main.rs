fn main() {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("FlowForge"),
        ..Default::default()
    };
    if let Err(err) = eframe::run_native(
        "FlowForge",
        options,
        Box::new(|cc| Ok(Box::new(flowforge_app::FlowForgeApp::new(cc)))),
    ) {
        eprintln!("flowforge: {err}");
        std::process::exit(1);
    }
}
