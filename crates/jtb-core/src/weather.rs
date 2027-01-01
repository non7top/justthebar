//! The weather widget's data: what is asked of ipinfo, GeoJS and Open-Meteo, when, and what is shown.
use serde::Deserialize;
use serde_json::Value;

use crate::widget::WidgetState;
use crate::widgeticon::{Sky, WidgetIcon};

pub const IPINFO_HOST: &str = "ipinfo.io";
/// Asked when ipinfo gives no location.
pub const GEOJS_HOST: &str = "get.geojs.io";
pub const GEOJS_PATH: &str = "/v1/ip/geo.json";
/// Farther than this from the typed place, the IP address is somewhere else.
const ELSEWHERE_KM: f64 = 100.0;
const ELSEWHERE_TINT: [u8; 3] = [0xFF, 0x6B, 0x6B];
pub const GEOCODE_HOST: &str = "geocoding-api.open-meteo.com";
pub const FORECAST_HOST: &str = "api.open-meteo.com";

/// Seconds between fetches when nothing else changes.
const REFRESH: u64 = 900;
/// Hours asked for, so that an old reading still has the ones ahead.
const FETCHED_HOURS: usize = 12;
const PANEL_HOURS: usize = 5;
/// A reading older than this is shown faded.
const STALE: u64 = 3 * REFRESH;
/// Open-Meteo asks for this wherever its data is shown.
const CREDIT: &str = "Weather data by Open-Meteo.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    #[default]
    Celsius,
    Fahrenheit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub temperature: f64,
    pub feels_like: f64,
    /// In km/h with Celsius, in mph with Fahrenheit.
    pub wind: f64,
    pub high: f64,
    pub low: f64,
    /// WMO weather code.
    pub code: u64,
    pub day: bool,
    /// The place's local time minus UTC, in seconds.
    pub utc_offset: i64,
    pub hours: Vec<Hour>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hour {
    /// Seconds since 1970.
    pub at: u64,
    pub temperature: f64,
    pub code: u64,
    pub day: bool,
}

/// What the widget shows on itself when its cell is large enough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    /// The temperature and the town.
    pub title: String,
    /// The hours ahead, the soonest first.
    pub hours: Vec<PanelHour>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelHour {
    /// The place's local time, such as `15:00`.
    pub time: String,
    pub icon: WidgetIcon,
    pub temperature: String,
}

fn place(name: &Value, country: &Value, latitude: f64, longitude: f64) -> Option<Place> {
    let valid = latitude.abs() <= 90.0 && longitude.abs() <= 180.0;
    let parts: Vec<&str> = [name, country]
        .iter()
        .filter_map(|part| part.as_str().filter(|text| !text.is_empty()))
        .collect();
    valid.then(|| Place {
        name: if parts.is_empty() {
            "unnamed place".to_string()
        } else {
            parts.join(", ")
        },
        latitude,
        longitude,
    })
}

pub fn ipinfo_path(token: &str) -> String {
    match token {
        "" => "/json".to_string(),
        _ => format!("/json?token={}", encode(token)),
    }
}

/// Reads ipinfo's answer, which has both coordinates in one string.
pub fn parse_ipinfo(text: &str) -> Option<Place> {
    let root: Value = serde_json::from_str(text).ok()?;
    let (latitude, longitude) = root.get("loc")?.as_str()?.split_once(',')?;
    let name = if root["city"].as_str().is_some_and(|city| !city.is_empty()) {
        &root["city"]
    } else {
        &root["region"]
    };
    place(
        name,
        &root["country"],
        latitude.parse().ok()?,
        longitude.parse().ok()?,
    )
}

/// Great circle distance in kilometers.
fn distance(a: &Place, b: &Place) -> f64 {
    let (from, to) = (a.latitude.to_radians(), b.latitude.to_radians());
    let north = ((to - from) / 2.0).sin().powi(2);
    let east = ((b.longitude - a.longitude).to_radians() / 2.0)
        .sin()
        .powi(2);
    let half = north + from.cos() * to.cos() * east;
    2.0 * 6371.0 * half.sqrt().min(1.0).asin()
}

/// Reads GeoJS's answer, which has the coordinates as strings.
pub fn parse_geojs(text: &str) -> Option<Place> {
    let root: Value = serde_json::from_str(text).ok()?;
    let number = |key: &str| root.get(key)?.as_str()?.parse::<f64>().ok();
    let name = if root["city"].as_str().is_some_and(|city| !city.is_empty()) {
        &root["city"]
    } else {
        &root["region"]
    };
    place(
        name,
        &root["country"],
        number("latitude")?,
        number("longitude")?,
    )
}

/// The request path that looks `name` up, such as `Paris` or `Paris, France`.
pub fn geocode_path(name: &str) -> String {
    format!("/v1/search?name={}&count=1&format=json", encode(name))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The first match; `Some(None)` when there is none, `None` when the answer cannot be read.
pub fn parse_geocoding(text: &str) -> Option<Option<Place>> {
    let root: Value = serde_json::from_str(text).ok()?;
    if root.get("error").is_some() || !root.is_object() {
        return None;
    }
    let Some(first) = root.get("results").and_then(|list| list.get(0)) else {
        return Some(None);
    };
    Some(place(
        &first["name"],
        &first["country"],
        first["latitude"].as_f64()?,
        first["longitude"].as_f64()?,
    ))
}

/// The coordinates are sent to two decimals, about a kilometer.
pub fn forecast_path(place: &Place, units: Units) -> String {
    let (temperature, wind) = match units {
        Units::Celsius => ("celsius", "kmh"),
        Units::Fahrenheit => ("fahrenheit", "mph"),
    };
    format!(
        "/v1/forecast?latitude={:.2}&longitude={:.2}\
         &current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m,is_day\
         &daily=temperature_2m_max,temperature_2m_min&forecast_days=1&timezone=auto\
         &hourly=temperature_2m,weather_code,is_day&forecast_hours={FETCHED_HOURS}\
         &timeformat=unixtime\
         &temperature_unit={temperature}&wind_speed_unit={wind}",
        place.latitude, place.longitude
    )
}

pub fn parse_forecast(text: &str) -> Option<Reading> {
    let root: Value = serde_json::from_str(text).ok()?;
    let current = root.get("current")?;
    let now = |key: &str| current.get(key)?.as_f64();
    let today = |key: &str| root.get("daily")?.get(key)?.get(0)?.as_f64();
    let hourly = root.get("hourly")?;
    let series = |key: &str| hourly.get(key)?.as_array();
    let (temperatures, codes, days) = (
        series("temperature_2m")?,
        series("weather_code")?,
        series("is_day")?,
    );
    let hours = series("time")?
        .iter()
        .enumerate()
        .filter_map(|(i, at)| {
            Some(Hour {
                at: at.as_u64()?,
                temperature: temperatures.get(i)?.as_f64()?,
                code: codes.get(i)?.as_u64()?,
                day: days.get(i)?.as_u64()? != 0,
            })
        })
        .collect();
    Some(Reading {
        utc_offset: root.get("utc_offset_seconds")?.as_i64()?,
        hours,
        temperature: now("temperature_2m")?,
        feels_like: now("apparent_temperature")?,
        wind: now("wind_speed_10m")?,
        high: today("temperature_2m_max")?,
        low: today("temperature_2m_min")?,
        code: current.get("weather_code")?.as_u64()?,
        day: current.get("is_day")?.as_u64()? != 0,
    })
}

/// What a WMO weather code is called and drawn as.
fn condition(code: u64) -> (&'static str, Sky) {
    match code {
        0 => ("Clear sky", Sky::Clear),
        1 => ("Mainly clear", Sky::Clear),
        2 => ("Partly cloudy", Sky::PartlyCloudy),
        3 => ("Overcast", Sky::Cloudy),
        45 => ("Fog", Sky::Fog),
        48 => ("Rime fog", Sky::Fog),
        51 | 53 | 55 => ("Drizzle", Sky::Rain),
        56 | 57 => ("Freezing drizzle", Sky::Rain),
        61 => ("Light rain", Sky::Rain),
        63 => ("Rain", Sky::Rain),
        65 => ("Heavy rain", Sky::Rain),
        66 | 67 => ("Freezing rain", Sky::Rain),
        71 => ("Light snow", Sky::Snow),
        73 => ("Snow", Sky::Snow),
        75 => ("Heavy snow", Sky::Snow),
        77 => ("Snow grains", Sky::Snow),
        80..=82 => ("Rain showers", Sky::Rain),
        85 | 86 => ("Snow showers", Sky::Snow),
        95 | 97 => ("Thunderstorm", Sky::Thunder),
        96 | 99 => ("Thunderstorm with hail", Sky::Thunder),
        _ => ("Unknown weather", Sky::Cloudy),
    }
}

/// The widget's settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wanted {
    /// A place typed by the user; empty locates by the IP address.
    pub place: String,
    pub units: Units,
    /// ipinfo's token; may be empty.
    pub token: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Locate,
    /// Where the IP address is, to compare with the typed place.
    Check,
    Geocode(String),
    Forecast(Place, Units),
}

/// What is on the widget.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub place: Option<String>,
    /// The last reading, the units it is in and when it was made, in seconds since 1970.
    pub reading: Option<(Reading, Units, u64)>,
    /// Why the last request gave nothing.
    pub problem: Option<&'static str>,
    /// Who gave the last location by IP address.
    pub source: Option<&'static str>,
    /// Where the IP address is and how many km from the typed place, when that is far.
    pub elsewhere: Option<(String, u32)>,
}

#[derive(Debug)]
struct Tried {
    at: u64,
    exit: Option<String>,
    route: String,
}

/// Decides what to ask next and keeps the answers. Times are in seconds since 1970.
#[derive(Debug, Default)]
pub struct Tracker {
    wanted: Wanted,
    place: Option<Place>,
    /// The exit address the place was located for.
    located_for: Option<String>,
    tried: Option<Tried>,
    /// The exit address and time of the last `Check`.
    checked: Option<(String, u64)>,
    /// Where the IP address is, while a place is typed.
    ip: Option<Place>,
    view: View,
}

impl Tracker {
    pub fn view(&self) -> &View {
        &self.view
    }

    /// The request to make now, if any. `exit` is the address the internet sees and `route`
    /// changes with the network.
    pub fn next(
        &mut self,
        wanted: &Wanted,
        exit: Option<&str>,
        route: &str,
        now: u64,
    ) -> Option<Request> {
        if self.wanted.place != wanted.place {
            *self = Tracker::default();
        } else if self.wanted.units != wanted.units {
            self.tried = None;
        }
        if self.wanted.token != wanted.token {
            self.checked = None;
            if wanted.place.is_empty() {
                (self.place, self.tried) = (None, None);
            }
        }
        self.wanted = wanted.clone();
        let auto = wanted.place.is_empty();
        if let Some(exit) = exit.filter(|_| !auto) {
            let due = self.checked.as_ref().is_none_or(|(last, at)| {
                last != exit || (self.ip.is_none() && now.saturating_sub(*at) >= REFRESH)
            });
            if due {
                self.checked = Some((exit.to_string(), now));
                self.ip = None;
                self.compare();
                return Some(Request::Check);
            }
        }
        let exit = exit.filter(|_| auto);
        let due = self.tried.as_ref().is_none_or(|tried| {
            now.saturating_sub(tried.at) >= REFRESH
                || exit.is_some_and(|exit| tried.exit.as_deref() != Some(exit))
                || (self.view.problem.is_some() && tried.route != route)
        });
        if !due {
            return None;
        }
        let moved = exit.is_some() && self.located_for.as_deref() != exit;
        let request = match &self.place {
            Some(place) if !moved => Request::Forecast(place.clone(), wanted.units),
            _ if !auto => Request::Geocode(wanted.place.clone()),
            _ => {
                exit?;
                Request::Locate
            }
        };
        self.tried = Some(Tried {
            at: now,
            exit: exit.map(str::to_string),
            route: route.to_string(),
        });
        Some(request)
    }

    /// The answer to `Check`, and who gave it.
    pub fn checked(&mut self, answer: Option<(Place, &'static str)>) {
        if let Some((ip, source)) = answer {
            self.ip = Some(ip);
            self.view.source = Some(source);
        }
        self.compare();
    }

    /// Who answered `Locate`.
    pub fn located_by(&mut self, source: &'static str) {
        self.view.source = Some(source);
    }

    fn compare(&mut self) {
        self.view.elsewhere = self
            .ip
            .as_ref()
            .zip(self.place.as_ref())
            .map(|(ip, typed)| (ip, distance(ip, typed)))
            .filter(|(_, km)| *km > ELSEWHERE_KM)
            .map(|(ip, km)| (ip.name.clone(), km.round() as u32));
    }

    /// The answer to `Locate` or `Geocode`: none when it failed, `Some(None)` for no such place.
    pub fn located(&mut self, answer: Option<Option<Place>>, now: u64) {
        let Some(Some(place)) = answer else {
            self.view.problem = Some(match answer {
                Some(None) => "no place of that name",
                _ => "the location lookup failed",
            });
            return;
        };
        self.located_for = self.tried.as_ref().and_then(|t| t.exit.clone());
        self.view.problem = None;
        let same = self.place.as_ref() == Some(&place);
        if !same {
            self.view.reading = None;
        }
        self.view.place = Some(place.name.clone());
        self.place = Some(place);
        self.compare();
        let fresh = |(_, _, at): &(Reading, Units, u64)| now.saturating_sub(*at) < REFRESH;
        if !self.view.reading.as_ref().is_some_and(fresh) {
            self.tried = None;
        }
    }

    /// The answer to `Forecast`; a failure keeps the last reading.
    pub fn forecast(&mut self, answer: Option<Reading>, now: u64) {
        match answer {
            Some(reading) => {
                self.view.reading = Some((reading, self.wanted.units, now));
                self.view.problem = None;
            }
            None => self.view.problem = Some("the weather fetch failed"),
        }
    }
}

/// `12m` or `3h 5m`.
fn age(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, minutes) => format!("{minutes}m"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

// Adding zero turns a rounded -0 into 0.
fn whole(value: f64) -> f64 {
    value.round() + 0.0
}

fn short_degrees(value: f64) -> String {
    format!("{:.0}\u{B0}", whole(value))
}

fn town(place: &str) -> &str {
    place.split(", ").next().unwrap_or_default()
}

fn panel(place: &str, reading: &Reading, stale: bool, now: u64) -> Panel {
    let town = town(place);
    let hours = reading
        .hours
        .iter()
        .filter(|hour| hour.at > now)
        .take(PANEL_HOURS)
        .map(|hour| {
            let local = (hour.at as i64 + reading.utc_offset).rem_euclid(86400);
            PanelHour {
                time: format!("{:02}:{:02}", local / 3600, local / 60 % 60),
                icon: WidgetIcon::Weather {
                    sky: condition(hour.code).1,
                    night: !hour.day,
                    stale,
                },
                temperature: short_degrees(hour.temperature),
            }
        })
        .collect();
    Panel {
        title: format!("{} {town}", short_degrees(reading.feels_like)),
        hours,
    }
}

/// The widget at `now`, in seconds since 1970.
pub fn weather_state(view: &View, now: u64) -> WidgetState {
    let (sky, night, stale, label, mut lines, panel) = match &view.reading {
        Some((reading, units, at)) => {
            let (scale, speed) = match units {
                Units::Celsius => ("C", "km/h"),
                Units::Fahrenheit => ("F", "mph"),
            };
            let degrees = |value: f64| format!("{:.0}\u{B0}{scale}", whole(value));
            let (name, sky) = condition(reading.code);
            let place = view.place.as_deref().unwrap_or_default();
            let mut lines = vec![
                format!("{place}: {name}"),
                format!(
                    "{}, feels like {}",
                    degrees(reading.temperature),
                    degrees(reading.feels_like)
                ),
                format!("Wind: {:.0} {speed}", reading.wind),
                format!(
                    "Today: high {}, low {}",
                    degrees(reading.high),
                    degrees(reading.low)
                ),
            ];
            let old = now.saturating_sub(*at);
            let stale = old > STALE;
            if stale {
                lines.push(format!("Stale: read {} ago", age(old)));
            }
            let label = short_degrees(reading.feels_like);
            let panel = panel(place, reading, stale, now);
            (
                sky,
                !reading.day,
                stale,
                label,
                lines,
                Some(crate::widget::Panel::Weather(panel)),
            )
        }
        None => {
            let what = match (view.problem, &view.place) {
                (Some(problem), _) => problem.to_string(),
                (None, Some(place)) => format!("{place}: waiting for the reading"),
                (None, None) => "looking for the location".to_string(),
            };
            let line = format!("Weather: {what}");
            (Sky::Cloudy, false, true, "?".to_string(), vec![line], None)
        }
    };
    if let Some((name, km)) = &view.elsewhere {
        lines.push(format!("Your IP address is in {name}, {km} km away"));
    }
    if let Some(source) = view.source {
        lines.push(format!("Location by {source}"));
    }
    lines.push(CREDIT.to_string());
    WidgetState {
        icon: Some(WidgetIcon::Weather { sky, night, stale }),
        symbol: String::new(),
        label,
        // Shown under the temperature where there is no panel.
        detail: view
            .reading
            .as_ref()
            .and(view.place.as_deref())
            .map(town)
            .unwrap_or_default()
            .to_string(),
        tooltip: lines.join("\n"),
        // The bar colors the town's name with it.
        tint: view.elsewhere.as_ref().map(|_| ELSEWHERE_TINT),
        clock: None,
        panel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(state: WidgetState) -> Panel {
        match state.panel {
            Some(crate::widget::Panel::Weather(panel)) => panel,
            other => panic!("{other:?}"),
        }
    }

    const FORECAST: &str = r#"{"utc_offset_seconds":10800,
        "hourly":{"time":[0,3600,7200,10800,14400,18000,21600,25200],
        "temperature_2m":[1,2,-0.4,4,5,6,7,8],"weather_code":[0,0,0,3,61,71,95,0],
        "is_day":[1,1,1,1,1,0,0,0]},
        "current":{"temperature_2m":-0.3,"apparent_temperature":-4.6,
        "weather_code":71,"wind_speed_10m":12.4,"is_day":0},
        "daily":{"temperature_2m_max":[1.6],"temperature_2m_min":[-5.0]}}"#;

    fn somewhere(name: &str) -> Place {
        Place {
            name: name.to_string(),
            latitude: 10.0,
            longitude: 20.0,
        }
    }

    fn auto() -> Wanted {
        Wanted::default()
    }

    #[test]
    fn a_location_has_coordinates_as_strings() {
        let text = r#"{"city":"Sampletown","region":"North","country":"Nowhere",
            "latitude":"10.0","longitude":"20.0"}"#;
        assert_eq!(parse_geojs(text), Some(somewhere("Sampletown, Nowhere")));
        let bare = r#"{"country":"Nowhere","latitude":"10","longitude":"20"}"#;
        assert_eq!(parse_geojs(bare).unwrap().name, "Nowhere");
        assert_eq!(parse_geojs(r#"{"latitude":"nil","longitude":"20"}"#), None);
        assert_eq!(parse_geojs("<html>"), None);
    }

    #[test]
    fn a_typed_place_is_encoded_and_may_not_exist() {
        assert_eq!(
            geocode_path("A b&c, D"),
            "/v1/search?name=A%20b%26c%2C%20D&count=1&format=json"
        );
        let found = r#"{"results":[{"name":"Sampletown","country":"Nowhere",
            "latitude":10.0,"longitude":20.0}]}"#;
        assert_eq!(
            parse_geocoding(found),
            Some(Some(somewhere("Sampletown, Nowhere")))
        );
        assert_eq!(parse_geocoding(r#"{"generationtime_ms":1}"#), Some(None));
        assert_eq!(parse_geocoding(r#"{"error":true}"#), None);
    }

    #[test]
    fn a_forecast_is_asked_for_in_the_chosen_units() {
        let path = forecast_path(&somewhere("x"), Units::Fahrenheit);
        assert!(path.starts_with("/v1/forecast?latitude=10.00&longitude=20.00&current="));
        assert!(path.ends_with("&temperature_unit=fahrenheit&wind_speed_unit=mph"));
        assert!(path.contains("&hourly=temperature_2m,weather_code,is_day&forecast_hours=12&"));
        assert!(path.contains("&timeformat=unixtime&"));
        assert_eq!(parse_forecast(FORECAST).unwrap().code, 71);
        assert_eq!(parse_forecast(FORECAST).unwrap().hours.len(), 8);
        let gap = FORECAST.replace("[1,2,-0.4,", "[1,2,null,");
        assert_eq!(parse_forecast(&gap).unwrap().hours.len(), 7);
        let bare = FORECAST.replace("\"hourly\"", "\"other\"");
        assert_eq!(parse_forecast(&bare), None);
        assert_eq!(parse_forecast(r#"{"error":true,"reason":"x"}"#), None);
    }

    #[test]
    fn the_widget_tells_the_reading_and_fades_an_old_one() {
        let view = View {
            place: Some("Sampletown".to_string()),
            reading: Some((parse_forecast(FORECAST).unwrap(), Units::Celsius, 1000)),
            problem: None,
            ..View::default()
        };
        let state = weather_state(&view, 1060);
        assert_eq!(state.label, "-5\u{B0}");
        assert_eq!(
            state.tooltip,
            "Sampletown: Light snow\n0\u{B0}C, feels like -5\u{B0}C\nWind: 12 km/h\n\
             Today: high 2\u{B0}C, low -5\u{B0}C\nWeather data by Open-Meteo.com"
        );
        let icon = |stale| {
            Some(WidgetIcon::Weather {
                sky: Sky::Snow,
                night: true,
                stale,
            })
        };
        assert_eq!(state.icon, icon(false));
        let old = weather_state(&view, 1000 + 3900);
        assert_eq!(old.icon, icon(true));
        assert!(old.tooltip.contains("Stale: read 1h 5m ago"));
        assert_eq!(weather_state(&View::default(), 0).label, "?");
    }

    #[test]
    fn the_panel_has_the_town_and_the_next_five_local_hours() {
        let view = View {
            place: Some("Sampletown, Nowhere".to_string()),
            reading: Some((parse_forecast(FORECAST).unwrap(), Units::Celsius, 3600)),
            problem: None,
            ..View::default()
        };
        let panel = face(weather_state(&view, 3660));
        assert_eq!(panel.title, "-5\u{B0} Sampletown");
        assert_eq!(weather_state(&view, 3660).detail, "Sampletown");
        let times: Vec<&str> = panel.hours.iter().map(|h| h.time.as_str()).collect();
        assert_eq!(times, ["05:00", "06:00", "07:00", "08:00", "09:00"]);
        assert_eq!(panel.hours[0].temperature, "0\u{B0}");
        let fourth = WidgetIcon::Weather {
            sky: Sky::Snow,
            night: true,
            stale: false,
        };
        assert_eq!(panel.hours[3].icon, fourth);
        let late = face(weather_state(&view, 21600));
        assert_eq!(late.hours.len(), 1);
        assert_eq!(weather_state(&View::default(), 0).panel, None);
    }

    #[test]
    fn the_place_is_located_then_read_every_quarter_hour() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.next(&auto(), None, "r", 0), None);
        let ip = Some("192.0.2.1");
        assert_eq!(tracker.next(&auto(), ip, "r", 1), Some(Request::Locate));
        tracker.located(Some(Some(somewhere("A"))), 1);
        let read = Request::Forecast(somewhere("A"), Units::Celsius);
        assert_eq!(tracker.next(&auto(), ip, "r", 2), Some(read.clone()));
        tracker.forecast(parse_forecast(FORECAST), 2);
        assert_eq!(tracker.next(&auto(), ip, "other", 901), None);
        assert_eq!(tracker.next(&auto(), ip, "r", 902), Some(read));
    }

    #[test]
    fn a_new_exit_address_locates_again_and_drops_the_other_places_reading() {
        let mut tracker = Tracker::default();
        let (first, second) = (Some("192.0.2.1"), Some("192.0.2.2"));
        tracker.next(&auto(), first, "r", 0);
        tracker.located(Some(Some(somewhere("A"))), 0);
        tracker.next(&auto(), first, "r", 1);
        tracker.forecast(parse_forecast(FORECAST), 1);
        assert_eq!(tracker.next(&auto(), second, "r", 5), Some(Request::Locate));
        tracker.located(Some(Some(somewhere("B"))), 5);
        assert_eq!(tracker.view().reading, None);
        assert_eq!(
            tracker.next(&auto(), second, "r", 6),
            Some(Request::Forecast(somewhere("B"), Units::Celsius))
        );
    }

    #[test]
    fn a_failure_keeps_the_reading_and_waits_for_time_or_the_network() {
        let mut tracker = Tracker::default();
        let typed = Wanted {
            place: "A".to_string(),
            units: Units::Celsius,
            ..Wanted::default()
        };
        let geocode = Some(Request::Geocode("A".to_string()));
        assert_eq!(tracker.next(&typed, None, "r", 0), geocode);
        tracker.located(None, 0);
        assert_eq!(tracker.next(&typed, None, "r", 10), None);
        assert_eq!(tracker.next(&typed, None, "s", 11), geocode);
        tracker.located(Some(Some(somewhere("A"))), 11);
        tracker.next(&typed, Some("192.0.2.1"), "s", 12);
        tracker.forecast(parse_forecast(FORECAST), 12);
        tracker.next(&typed, None, "s", 912);
        tracker.forecast(None, 912);
        assert_eq!(tracker.view().reading.as_ref().unwrap().2, 12);
        assert_eq!(tracker.view().problem, Some("the weather fetch failed"));
    }

    #[test]
    fn changed_settings_are_fetched_at_once() {
        let mut tracker = Tracker::default();
        let mut wanted = Wanted {
            place: "A".to_string(),
            units: Units::Celsius,
            ..Wanted::default()
        };
        tracker.next(&wanted, None, "r", 0);
        tracker.located(Some(Some(somewhere("A"))), 0);
        tracker.next(&wanted, None, "r", 1);
        wanted.units = Units::Fahrenheit;
        assert_eq!(
            tracker.next(&wanted, None, "r", 2),
            Some(Request::Forecast(somewhere("A"), Units::Fahrenheit))
        );
        wanted.place = "B".to_string();
        assert_eq!(
            tracker.next(&wanted, None, "r", 3),
            Some(Request::Geocode("B".to_string()))
        );
        assert_eq!(tracker.view(), &View::default());
    }

    #[test]
    fn ipinfo_is_read_and_its_token_is_sent() {
        let text = r#"{"city":"Sampletown","country":"NW","loc":"10,20"}"#;
        assert_eq!(parse_ipinfo(text), Some(somewhere("Sampletown, NW")));
        assert_eq!(parse_ipinfo(r#"{"error":{"title":"Unknown token"}}"#), None);
        assert_eq!(ipinfo_path(""), "/json");
        assert_eq!(ipinfo_path("a&b"), "/json?token=a%26b");
    }

    #[test]
    fn an_address_far_from_the_typed_place_is_told_and_marked() {
        let typed = Wanted {
            place: "A".to_string(),
            ..Wanted::default()
        };
        let mut tracker = Tracker::default();
        let ip = Some("192.0.2.1");
        assert_eq!(tracker.next(&typed, ip, "r", 0), Some(Request::Check));
        tracker.checked(Some((somewhere("Near"), "ipinfo.io")));
        let geocode = Some(Request::Geocode("A".to_string()));
        assert_eq!(tracker.next(&typed, ip, "r", 1), geocode);
        tracker.located(Some(Some(somewhere("A"))), 1);
        assert_eq!(tracker.view().elsewhere, None);
        let other = Some("192.0.2.2");
        assert_eq!(tracker.next(&typed, other, "r", 2), Some(Request::Check));
        let far = Place {
            latitude: 12.0,
            ..somewhere("Far")
        };
        tracker.checked(Some((far, "ipinfo.io")));
        let state = weather_state(tracker.view(), 2);
        assert_eq!(tracker.view().elsewhere, Some(("Far".to_string(), 222)));
        assert_eq!(state.tint, Some(ELSEWHERE_TINT));
        assert!(state
            .tooltip
            .contains("Your IP address is in Far, 222 km away"));
    }
}
