#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    console_error_panic_hook::set_once();
    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");
        let canvas = document
            .get_element_by_id("flowforge_canvas")
            .expect("missing <canvas id=\"flowforge_canvas\">")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("#flowforge_canvas is not a canvas");
        eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(flowforge_app::FlowForgeApp::new(cc)))),
            )
            .await
            .expect("failed to start FlowForge");
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("flowforge-web is built for wasm32; use the `flowforge` desktop binary.");
}
