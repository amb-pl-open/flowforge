fn main() {
    env_logger::init();
    let icon = egui::IconData {
        rgba: include_bytes!("../../../packaging/flowforge-64.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            .with_icon(std::sync::Arc::new(icon))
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
