mod app;
mod astro;
mod catalog_mw;
mod catalog_ss;
mod galaxy;
mod pois_extra;
mod renderer;
mod spacecraft_meshes;
mod wiki_fetch;

use app::Space3DApp;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Space 3D RS // Unified f64 Milky Way & Solar System (Metal)")
            .with_inner_size([1360.0, 860.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "Space 3D RS",
        options,
        Box::new(|cc| Ok(Box::new(Space3DApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::spawn_local;
    console_error_panic_hook::set_once();

    let web_options = eframe::WebOptions {
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration::default(),
        ..Default::default()
    };

    spawn_local(async {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");
        if let Some(el) = document.get_element_by_id("loading") {
            el.set_attribute("style", "display:none;").ok();
        }
        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("No canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("Not a canvas");
        eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(Space3DApp::new(cc)))),
            )
            .await
            .expect("Failed to start eframe WebRunner");
    });
}
