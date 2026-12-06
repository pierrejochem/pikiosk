//! The weather screen: one glass card with now, then five day cards.

use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use egui::{Align2, Id, Pos2, Rect, Ui, pos2, vec2};
use kiosk_kit::glass::{BackdropParams, Glass, GlassSystem, Optics, Theme};
use kiosk_kit::layout::Lay;
use kiosk_kit::widgets::{self as w, ACCENT, Icon, Sc, text};

use crate::data::{self, Place, Weather};

pub enum Msg {
    Fresh(Weather),
    Failed(String),
}

pub struct WeatherApp {
    pub glass: GlassSystem,
    place: Place,
    weather: Option<Weather>,
    /// when the data arrived, as wall-clock text
    updated: Option<String>,
    error: Option<String>,
    rx: Option<Receiver<Msg>>,
    refresh: Option<Sender<()>>,
    refreshing: bool,
    /// the backdrop clock, so a screenshot can pin it
    pub clock: Option<f64>,
}

impl WeatherApp {
    pub fn new(place: Place, rx: Receiver<Msg>, refresh: Sender<()>) -> Self {
        WeatherApp {
            glass: GlassSystem::default(),
            place,
            weather: None,
            updated: None,
            error: None,
            rx: Some(rx),
            refresh: Some(refresh),
            refreshing: true,
            clock: None,
        }
    }

    /// Fixed data and no network: for `--demo`, screenshots and the package icon.
    pub fn demo(place: Place) -> Self {
        WeatherApp {
            glass: GlassSystem::default(),
            place,
            weather: Some(data::demo()),
            updated: Some("14:02".into()),
            error: None,
            rx: None,
            refresh: None,
            refreshing: false,
            clock: None,
        }
    }

    /// Blocks until the first answer (or ten seconds): for live screenshots.
    pub fn wait_for_data(&mut self) {
        for _ in 0..100 {
            self.poll();
            if self.weather.is_some() || self.error.is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(m) = rx.try_recv() {
            self.refreshing = false;
            match m {
                Msg::Fresh(w) => {
                    self.weather = Some(w);
                    self.error = None;
                    self.updated = Some(chrono::Local::now().format("%H:%M").to_string());
                }
                Msg::Failed(e) => self.error = Some(e),
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.poll();
        let ctx = ui.ctx().clone();
        // the data thread cannot wake the UI, so look again every few seconds
        ctx.request_repaint_after(Duration::from_secs(if self.refreshing { 1 } else { 5 }));
        let screen = ctx.content_rect();
        let l = Lay::new(screen);
        let time = self.clock.unwrap_or_else(|| ctx.input(|i| i.time));
        self.glass.optics = Optics { frost: 1.6, refraction: 2.0 };
        let p = ui.painter().clone();
        self.glass.backdrop(&p, BackdropParams { time: time as f32, theme: self.theme(), animate: true });

        let glass = self.glass.clone();
        let sc = Sc { gs: &glass, u: l.wu, alpha: 1.0, enabled: true };
        let m = l.v(48.0, 28.0);
        let gap = l.v(18.0, 12.0);

        // header: place and status, left side only (the top-right corner is the Home gesture)
        text(&p, pos2(screen.left() + m, screen.top() + m + l.v(14.0, 10.0)), Align2::LEFT_CENTER, &self.place.name, l.v(38.0, 28.0), sc.white(1.0));
        let status = match (&self.error, &self.updated, self.refreshing) {
            (_, _, true) if self.weather.is_none() => "Loading…".to_owned(),
            (Some(_), Some(t), _) => format!("Offline · showing {t}"),
            (Some(e), None, _) => format!("Offline · {e}"),
            (None, Some(t), _) => format!("Updated {t}"),
            _ => String::new(),
        };
        let status_w = text(&p, pos2(screen.left() + m, screen.top() + m + l.v(52.0, 38.0)), Align2::LEFT_CENTER, &status, l.v(17.0, 13.0), sc.white(0.72));
        let _ = status_w;

        let top = screen.top() + m + l.v(78.0, 58.0);
        let bottom = screen.bottom() - m;
        let card = Rect::from_min_max(pos2(screen.left() + m, top), pos2(screen.right() - m, top + (bottom - top) * 0.58));
        let strip = Rect::from_min_max(pos2(card.left(), card.bottom() + gap), pos2(card.right(), bottom));

        let Some(wx) = self.weather.clone() else {
            sc.glass(&p, card, Glass::panel(l.v(30.0, 22.0)));
            text(&p, card.center(), Align2::CENTER_CENTER, "Fetching the weather…", l.v(26.0, 20.0), sc.white(0.8));
            return;
        };

        // the big card
        sc.glass(&p, card, Glass::panel(l.v(32.0, 24.0)));
        let pad = l.v(34.0, 22.0);
        let ch = card.height();
        text(&p, pos2(card.left() + pad, card.top() + ch * 0.40), Align2::LEFT_CENTER, &format!("{:.0}°", wx.temp), ch * 0.52, sc.white(1.0));
        text(&p, pos2(card.left() + pad, card.top() + ch * 0.76), Align2::LEFT_CENTER, data::describe(wx.code), l.v(26.0, 20.0), sc.white(0.95));
        let hi_lo = wx.days.first().map(|d| format!("H {:.0}°  L {:.0}°", d.hi, d.lo)).unwrap_or_default();
        text(&p, pos2(card.left() + pad, card.top() + ch * 0.89), Align2::LEFT_CENTER, &hi_lo, l.v(18.0, 14.0), sc.white(0.7));

        let icon_c = pos2(card.left() + card.width() * 0.43, card.center().y);
        w::icon(&p, condition_icon(wx.code, wx.is_day), icon_c, ch * 0.62, sc.white(1.0));

        // four facts, two by two
        let gx = card.left() + card.width() * 0.60;
        let gw = card.right() - pad - gx;
        let facts = [
            ("Feels like", format!("{:.0}°", wx.feels), Icon::Thermometer),
            ("Humidity", format!("{:.0}%", wx.humidity), Icon::Globe),
            ("Wind", format!("{:.0} km/h", wx.wind_kmh), Icon::Wind),
            ("Rain", format!("{:.1} mm", wx.precip_mm), Icon::Rain),
        ];
        for (i, (label, value, ic)) in facts.iter().enumerate() {
            let (cx, cy) = (i % 2, i / 2);
            let x = gx + gw * 0.5 * cx as f32;
            let y = card.top() + ch * (0.30 + 0.38 * cy as f32);
            w::icon(&p, *ic, pos2(x + l.v(14.0, 10.0), y), l.v(26.0, 20.0), sc.white(0.9));
            let tx = x + l.v(38.0, 28.0);
            text(&p, pos2(tx, y - l.v(11.0, 9.0)), Align2::LEFT_CENTER, value, l.v(23.0, 18.0), sc.white(1.0));
            text(&p, pos2(tx, y + l.v(14.0, 11.0)), Align2::LEFT_CENTER, label, l.v(15.0, 11.5), sc.white(0.68));
        }

        // refresh, bottom right of the card
        let rb = Rect::from_center_size(pos2(card.right() - pad - l.v(20.0, 16.0), card.bottom() - pad - l.v(6.0, 4.0)), vec2(l.v(44.0, 36.0), l.v(44.0, 36.0)));
        let resp = ui.interact(rb, Id::unique("refresh"), egui::Sense::click());
        let press = ctx.animate_bool_with_time(Id::unique("refresh-press"), resp.is_pointer_button_down_on(), 0.1);
        sc.glass(&p, rb, Glass::control(rb.height() * 0.5).highlight(1.0 + 0.6 * press));
        w::icon(&p, Icon::Refresh, rb.center(), rb.height() * 0.45, sc.white(1.0));
        if resp.clicked() {
            if let Some(tx) = &self.refresh {
                let _ = tx.send(());
                self.refreshing = true;
            }
        }

        // the days
        let n = wx.days.len().max(1);
        let dw = (strip.width() - gap * (n - 1) as f32) / n as f32;
        for (i, d) in wx.days.iter().enumerate() {
            let r = Rect::from_min_size(pos2(strip.left() + i as f32 * (dw + gap), strip.top()), vec2(dw, strip.height()));
            sc.glass(&p, r, Glass::panel(l.v(26.0, 18.0)));
            let c = r.center().x;
            let h = r.height();
            text(&p, pos2(c, r.top() + h * 0.17), Align2::CENTER_CENTER, &d.name, l.v(20.0, 15.0), sc.white(if i == 0 { 1.0 } else { 0.85 }));
            w::icon(&p, condition_icon(d.code, true), pos2(c, r.top() + h * 0.46), (h * 0.34).min(dw * 0.6), sc.white(1.0));
            text(&p, pos2(c, r.top() + h * 0.74), Align2::CENTER_CENTER, &format!("{:.0}°  {:.0}°", d.hi, d.lo), l.v(19.0, 15.0), sc.white(1.0));
            if let Some(pc) = d.rain_pct {
                text(&p, pos2(c, r.top() + h * 0.90), Align2::CENTER_CENTER, &format!("{pc:.0}% rain"), l.v(14.0, 11.0), sc.white(0.6));
            }
        }
        let _ = (ACCENT, Pos2::ZERO);
    }

    fn theme(&self) -> Theme {
        match &self.weather {
            None => Theme::Ocean,
            Some(w) if !w.is_day => Theme::Graphite,
            Some(w) => match w.code {
                0 | 1 => Theme::Ocean,
                51..=99 => Theme::Graphite,
                _ => Theme::Aurora,
            },
        }
    }
}

/// The glyph for a WMO weather code.
pub fn condition_icon(code: u8, is_day: bool) -> Icon {
    match code {
        0 | 1 if is_day => Icon::Sun,
        0 | 1 => Icon::Sparkle,
        2 | 3 | 45 | 48 => Icon::Cloud,
        51..=67 | 80..=82 => Icon::Rain,
        71..=77 | 85 | 86 => Icon::Snow,
        95..=99 => Icon::Bolt,
        _ => Icon::Cloud,
    }
}

/// Fetches in the background: once now, then every 15 minutes, 30 seconds after a failure,
/// and right away when the refresh button sends.
pub fn spawn_fetcher(place: Place) -> (Receiver<Msg>, Sender<()>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (rtx, rrx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        loop {
            let started = Instant::now();
            let wait = match data::fetch(&place) {
                Ok(w) => {
                    let _ = tx.send(Msg::Fresh(w));
                    Duration::from_secs(15 * 60)
                }
                Err(e) => {
                    log::warn!("{e:#}");
                    let _ = tx.send(Msg::Failed("no connection".into()));
                    Duration::from_secs(30)
                }
            };
            let _ = started;
            // a refresh tap cuts the wait short; a dropped UI ends the thread
            match rrx.recv_timeout(wait) {
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                _ => while rrx.try_recv().is_ok() {},
            }
        }
    });
    (rx, rtx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_map_to_glyphs() {
        assert!(condition_icon(0, true) == Icon::Sun);
        assert!(condition_icon(0, false) == Icon::Sparkle);
        assert!(condition_icon(63, true) == Icon::Rain);
        assert!(condition_icon(73, true) == Icon::Snow);
        assert!(condition_icon(95, true) == Icon::Bolt);
        assert!(condition_icon(3, true) == Icon::Cloud);
    }
}
