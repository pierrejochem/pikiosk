//! Weather for pikiosk.
//!
//!   weather                          run on the kiosk display
//!   weather --window                 run in a desktop window (build with --features desktop)
//!   weather --demo                   fixed sample data, no network
//!   weather --screenshot f.png [--size 800x480]   render one frame (implies --demo unless --live)
//!   weather --icon f.png             write the 128x128 package icon
//!
//! The place comes from `weather.conf` in the app's data directory (`place=`, `lat=`, `lon=`)
//! or from `WEATHER_PLACE`, `WEATHER_LAT` and `WEATHER_LON`.

mod data;
mod ui;

use std::path::PathBuf;

use anyhow::Result;

use data::Place;
use ui::WeatherApp;

fn usage() -> ! {
    eprintln!("usage: weather [--window] [--demo] | --screenshot FILE.png [--size WxH] [--live] | --icon FILE.png");
    std::process::exit(2);
}

fn place() -> Place {
    let dir = std::env::var("KIOSK_DATA").unwrap_or_else(|_| "/data/app".into());
    let conf = std::fs::read_to_string(PathBuf::from(dir).join("weather.conf")).unwrap_or_default();
    Place::load(&conf, |k| std::env::var(k).ok())
}

fn parse_size(s: &str) -> Option<[u32; 2]> {
    let (w, h) = s.split_once('x')?;
    Some([w.parse().ok()?, h.parse().ok()?])
}

impl kiosk_kit::App for WeatherApp {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.show(ui);
    }
}

fn main() -> Result<()> {
    env_logger::init();
    let (mut window, mut demo, mut live) = (false, false, false);
    let (mut shot, mut icon, mut size) = (None, None, [800u32, 480]);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--window" => window = true,
            "--demo" => demo = true,
            "--live" => live = true,
            "--screenshot" => shot = Some(PathBuf::from(args.next().unwrap_or_else(|| usage()))),
            "--icon" => icon = Some(PathBuf::from(args.next().unwrap_or_else(|| usage()))),
            "--size" => size = args.next().as_deref().and_then(parse_size).unwrap_or_else(|| usage()),
            _ => usage(),
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(path) = icon {
            return render::icon(&path);
        }
        if let Some(path) = shot {
            let mut app = if live {
                let p = place();
                let (rx, tx) = ui::spawn_fetcher(p.clone());
                let mut a = WeatherApp::new(p, rx, tx);
                a.wait_for_data();
                a
            } else {
                WeatherApp::demo(place())
            };
            app.clock = Some(12.0);
            return render::screenshot(app, &path, size);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (icon, shot, size, live);

    let app = if demo { WeatherApp::demo(place()) } else { live_app() };
    if window || !cfg!(target_os = "linux") {
        #[cfg(feature = "desktop")]
        return desktop::run(app);
        #[cfg(not(feature = "desktop"))]
        anyhow::bail!("built without the desktop window; rebuild with: cargo run --features desktop -- --window");
    }
    #[cfg(target_os = "linux")]
    return kiosk_kit::run(app);
    #[cfg(not(target_os = "linux"))]
    unreachable!()
}

fn live_app() -> WeatherApp {
    let p = place();
    let (rx, tx) = ui::spawn_fetcher(p.clone());
    WeatherApp::new(p, rx, tx)
}

#[cfg(target_os = "linux")]
mod render {
    use std::path::Path;

    use anyhow::Context as _;
    use kiosk_kit::gfx::pixels_per_point;
    use kiosk_kit::offscreen::Offscreen;
    use kiosk_kit::widgets::{Sc, app_tile};

    use crate::ui::WeatherApp;

    pub fn screenshot(mut app: WeatherApp, out: &Path, size: [u32; 2]) -> anyhow::Result<()> {
        let mut off = Offscreen::new(size)?;
        let ppp = pixels_per_point(size[1]);
        let mut t = 12.0;
        for _ in 0..40 {
            off.gfx.frame(&mut app, size, ppp, vec![], t);
            t += 1.0 / 30.0;
        }
        let img = off.read();
        image::save_buffer(out, &img, size[0], size[1], image::ColorType::Rgba8).with_context(|| format!("writing {}", out.display()))?;
        println!("{}", out.display());
        Ok(())
    }

    /// The package icon: the glossy generated tile, full bleed at 128x128.
    pub fn icon(out: &Path) -> anyhow::Result<()> {
        struct Tile;
        impl kiosk_kit::App for Tile {
            fn ui(&mut self, ui: &mut egui::Ui) {
                let gs = kiosk_kit::glass::GlassSystem::default();
                let sc = Sc { gs: &gs, u: 1.0, alpha: 1.0, enabled: true };
                // full bleed: the launcher rounds the corners itself, so push ours outside the 128x128
                let r = egui::Rect::from_center_size(egui::pos2(64.0, 64.0), egui::vec2(160.0, 160.0));
                app_tile(ui.painter(), sc, r, "de.jochem.weather", "Weather");
            }
        }
        let mut off = Offscreen::new([128, 128])?;
        for i in 0..3 {
            off.gfx.frame(&mut Tile, [128, 128], 1.0, vec![], 1.0 + i as f64 * 0.03);
        }
        let img = off.read();
        image::save_buffer(out, &img, 128, 128, image::ColorType::Rgba8).with_context(|| format!("writing {}", out.display()))?;
        println!("{}", out.display());
        Ok(())
    }
}

#[cfg(feature = "desktop")]
mod desktop {
    use crate::ui::WeatherApp;

    struct Desktop(WeatherApp);

    impl eframe::App for Desktop {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            self.0.show(ui);
        }
    }

    pub fn run(app: WeatherApp) -> anyhow::Result<()> {
        let size = std::env::var("KIOSK_WINDOW")
            .ok()
            .and_then(|s| crate::parse_size(&s))
            .map(|[w, h]| [w as f32, h as f32])
            .unwrap_or([800.0, 480.0]);
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size(size).with_title("weather"),
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        };
        eframe::run_native("weather", options, Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            Ok(Box::new(Desktop(app)))
        }))
        .map_err(|e| anyhow::anyhow!("{e}"))
    }
}
