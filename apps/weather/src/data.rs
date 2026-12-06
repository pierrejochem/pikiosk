//! Where the weather comes from: configuration, the Open-Meteo request and its answer.

use anyhow::{Context as _, Result};
use chrono::Datelike as _;
use serde::Deserialize;

/// Where to show the weather for.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

impl Default for Place {
    fn default() -> Self {
        Place { name: "Amsterdam".into(), lat: 52.37, lon: 4.89 }
    }
}

impl Place {
    /// `place=`, `lat=` and `lon=` lines from `weather.conf` (in the app's data directory),
    /// then `WEATHER_PLACE`, `WEATHER_LAT` and `WEATHER_LON` from the environment on top.
    pub fn load(conf: &str, env: impl Fn(&str) -> Option<String>) -> Place {
        let mut p = Place::default();
        let mut set = |key: &str, val: &str| match key {
            "place" if !val.is_empty() => p.name = val.to_owned(),
            "lat" => p.lat = val.parse().ok().filter(|v| (-90.0..=90.0).contains(v)).unwrap_or(p.lat),
            "lon" => p.lon = val.parse().ok().filter(|v| (-180.0..=180.0).contains(v)).unwrap_or(p.lon),
            _ => {}
        };
        for line in conf.lines() {
            if let Some((k, v)) = line.split_once('=') {
                set(k.trim(), v.trim().trim_matches('"'));
            }
        }
        for (key, var) in [("place", "WEATHER_PLACE"), ("lat", "WEATHER_LAT"), ("lon", "WEATHER_LON")] {
            if let Some(v) = env(var) {
                set(key, v.trim());
            }
        }
        p
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub name: String,
    pub code: u8,
    pub hi: f32,
    pub lo: f32,
    pub rain_pct: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub humidity: f32,
    pub wind_kmh: f32,
    pub precip_mm: f32,
    pub code: u8,
    pub is_day: bool,
    pub days: Vec<Day>,
}

#[derive(Deserialize)]
struct Reply {
    current: Current,
    daily: Daily,
}

#[derive(Deserialize)]
struct Current {
    temperature_2m: f32,
    apparent_temperature: f32,
    relative_humidity_2m: f32,
    weather_code: u8,
    wind_speed_10m: f32,
    precipitation: f32,
    is_day: u8,
}

#[derive(Deserialize)]
struct Daily {
    time: Vec<String>,
    weather_code: Vec<u8>,
    temperature_2m_max: Vec<f32>,
    temperature_2m_min: Vec<f32>,
    precipitation_probability_max: Vec<Option<f32>>,
}

pub fn url(p: &Place) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,precipitation,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
         &timezone=auto&forecast_days=5",
        p.lat, p.lon
    )
}

pub fn parse(json: &str) -> Result<Weather> {
    let r: Reply = serde_json::from_str(json).context("unexpected weather reply")?;
    let d = r.daily;
    let n = d.time.len().min(d.weather_code.len()).min(d.temperature_2m_max.len()).min(d.temperature_2m_min.len());
    let days = (0..n)
        .map(|i| Day {
            name: day_name(&d.time[i], i),
            code: d.weather_code[i],
            hi: d.temperature_2m_max[i],
            lo: d.temperature_2m_min[i],
            rain_pct: d.precipitation_probability_max.get(i).copied().flatten(),
        })
        .collect();
    let c = r.current;
    Ok(Weather {
        temp: c.temperature_2m,
        feels: c.apparent_temperature,
        humidity: c.relative_humidity_2m,
        wind_kmh: c.wind_speed_10m,
        precip_mm: c.precipitation,
        code: c.weather_code,
        is_day: c.is_day != 0,
        days,
    })
}

fn day_name(date: &str, index: usize) -> String {
    if index == 0 {
        return "Today".into();
    }
    match chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") {
        Ok(d) => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d.weekday().num_days_from_monday() as usize].into(),
        Err(_) => date.to_owned(),
    }
}

pub fn fetch(p: &Place) -> Result<Weather> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).build().into();
    let body = agent.get(url(p)).call().context("weather request failed")?.body_mut().read_to_string().context("reading weather reply")?;
    parse(&body)
}

/// What a WMO weather code means, in words.
pub fn describe(code: u8) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71..=75 | 77 => "Snow",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm, hail",
        _ => "Unknown",
    }
}

/// Sample data for `--demo`, screenshots and tests.
pub fn demo() -> Weather {
    let day = |name: &str, code, hi, lo, rain| Day { name: name.into(), code, hi, lo, rain_pct: rain };
    Weather {
        temp: 14.0,
        feels: 12.0,
        humidity: 72.0,
        wind_kmh: 17.0,
        precip_mm: 0.2,
        code: 2,
        is_day: true,
        days: vec![
            day("Today", 2, 15.0, 8.0, Some(10.0)),
            day("Mon", 61, 13.0, 9.0, Some(70.0)),
            day("Tue", 80, 12.0, 7.0, Some(55.0)),
            day("Wed", 3, 11.0, 6.0, Some(20.0)),
            day("Thu", 0, 14.0, 5.0, Some(0.0)),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"current":{"temperature_2m":5.4,"apparent_temperature":2.1,"relative_humidity_2m":88,"weather_code":61,"wind_speed_10m":19.5,"precipitation":0.4,"is_day":0},
        "daily":{"time":["2026-12-06","2026-12-07"],"weather_code":[61,3],"temperature_2m_max":[7.0,8.5],"temperature_2m_min":[3.0,4.0],"precipitation_probability_max":[80,null]}}"#;

    #[test]
    fn parses_an_open_meteo_reply() {
        let w = parse(SAMPLE).unwrap();
        assert_eq!(w.code, 61);
        assert!(!w.is_day);
        assert_eq!(w.days.len(), 2);
        assert_eq!(w.days[0].name, "Today");
        assert_eq!(w.days[1].name, "Mon");
        assert_eq!(w.days[1].rain_pct, None);
        assert!(parse("{}").is_err());
    }

    #[test]
    fn config_file_then_environment() {
        let env = |k: &str| (k == "WEATHER_LAT").then(|| "10.5".to_owned());
        let p = Place::load("place = \"Utrecht\"\nlat=52.09\nlon=5.12\n", env);
        assert_eq!(p, Place { name: "Utrecht".into(), lat: 10.5, lon: 5.12 });
        let bad = Place::load("lat=999\n", |_| None);
        assert_eq!(bad.lat, Place::default().lat, "an out-of-range latitude is ignored");
    }

    #[test]
    fn url_has_the_coordinates() {
        assert!(url(&Place::default()).contains("latitude=52.370&longitude=4.890"));
    }
}
