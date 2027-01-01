#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod agent_bridge;
mod editor;
pub use rynthv::{i18n,lformat};
mod ui;

use rynthv::{midi, model, storage, synthesis};

fn main() -> eframe::Result {
    let path = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let mut gpu = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    #[cfg(windows)]
    {
        gpu.instance_descriptor.backends = wgpu::Backends::DX12;
        gpu.instance_descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    }
    #[cfg(target_os = "linux")]
    {
        gpu.instance_descriptor.backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
    }
    let preferences=ui::settings::Preferences::load();
    let size=preferences.as_ref().ok().and_then(|p|p.window_size)
        .filter(|[w,h]|w.is_finite() && h.is_finite() && *w>=640. && *h>=400.)
        .unwrap_or([1080.,680.]);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!(
                    "../assets/branding/app-icon.png"
                ))
                .expect("embedded app icon must be a valid PNG"),
            )
            .with_inner_size(size)
            .with_maximized(!cfg!(windows) && preferences.as_ref().map_or(true, |p| p.maximized))
            .with_min_inner_size([820.0, 560.0]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(gpu),
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "RynthV",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, path, preferences)))),
    )
}
