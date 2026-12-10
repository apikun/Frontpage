//! KompoZer for Android — a Rust + egui rewrite of the KompoZer web authoring tool.

use crate::app::App;

pub mod app;
pub mod canvas;
pub mod dialogs;
pub mod html;
pub mod icons;
pub mod menu;
pub mod model;
pub mod publish;
pub mod source;
pub mod theme;
pub mod ui;

#[cfg(target_os = "android")]
pub use kompozer_android::*;

#[cfg(target_os = "android")]
mod kompozer_android {
    use crate::app::App;
    use eframe::NativeOptions;

    pub fn data_dir(app: &winit::platform::android::activity::AndroidApp) -> std::path::PathBuf {
        app.internal_data_path()
            .unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp"))
    }

    #[no_mangle]
    fn android_main(app: winit::platform::android::activity::AndroidApp) {
        use std::sync::OnceLock;
        static ONCE: OnceLock<()> = OnceLock::new();
        ONCE.get_or_init(|| {
            android_logger::init_once(
                android_logger::Config::default().with_max_level(log::LevelFilter::Info),
            );
        });
        let data_dir = data_dir(&app);
        std::panic::set_hook(Box::new(|info| {
            log::error!("panic: {}", info);
        }));
        let options = NativeOptions {
            android_app: Some(app),
            ..Default::default()
        };
        run_with(options, data_dir).unwrap_or_else(|e| log::error!("eframe exited: {e:?}"));
    }

    fn run_with(options: NativeOptions, data_dir: std::path::PathBuf) -> eframe::Result<()> {
        eframe::run_native(
            "KompoZer",
            options,
            Box::new(move |cc| {
                crate::theme::setup_style(&cc.egui_ctx);
                Ok(Box::new(KzApp::new(data_dir)))
            }),
        )
    }

    pub struct KzApp {
        pub app: App,
    }

    impl KzApp {
        pub fn new(data_dir: std::path::PathBuf) -> Self {
            KzApp {
                app: App::new(data_dir),
            }
        }
    }

    impl eframe::App for KzApp {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            crate::ui::draw(ctx, &mut self.app);
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([412.0, 892.0])
            .with_min_inner_size([320.0, 600.0])
            .with_title("KompoZer for Android (desktop preview)"),
        ..Default::default()
    };
    options.renderer = eframe::Renderer::Glow;
    let data_dir = std::path::PathBuf::from("kz_data");
    eframe::run_native(
        "KompoZer",
        options,
        Box::new(move |cc| {
            theme::setup_style(&cc.egui_ctx);
            Ok(Box::new(KzDesktop::new(data_dir)))
        }),
    )
}

#[cfg(not(target_os = "android"))]
pub struct KzDesktop {
    pub app: App,
}

#[cfg(not(target_os = "android"))]
impl KzDesktop {
    pub fn new(data_dir: std::path::PathBuf) -> Self {
        KzDesktop {
            app: App::new(data_dir),
        }
    }
}

#[cfg(not(target_os = "android"))]
impl eframe::App for KzDesktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::ui::draw(ctx, &mut self.app);
    }
}
