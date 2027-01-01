//! What the built-in bar widgets show, as plain data. Reading the system is up to the app.
use crate::clock;
use crate::config::{WidgetConfig, WidgetPlace};
use crate::exitip::Exit;
use crate::throne;
use crate::weather;
use crate::widgeticon::WidgetIcon;
use serde_json::Value;

/// One widget's current look: an icon (drawn by the bar, or a glyph of the symbol font) and/or a
/// short label, plus its tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetState {
    /// An icon the bar draws itself; takes the place of `symbol`.
    pub icon: Option<WidgetIcon>,
    /// A glyph of the symbol font; empty for a text-only widget or one with a drawn icon.
    pub symbol: String,
    /// Short text next to the icon, such as `87%` or `EN`; may be empty.
    pub label: String,
    /// A second line under the label; when set, the widget takes a row of its own.
    pub detail: String,
    pub tooltip: String,
    /// Color of the glyph (red, green, blue); none draws it in the bar's text color.
    pub tint: Option<[u8; 3]>,
    /// Set on the clock widget, which shows these lines instead of an icon and label.
    pub clock: Option<ClockFace>,
    /// What the widget shows instead where its cell is large enough, or in a flag.
    pub panel: Option<Panel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panel {
    Weather(weather::Panel),
    Meters(Vec<Meter>),
}

/// One named bar of a panel, with its figure and an optional line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meter {
    pub name: String,
    pub value: String,
    pub note: String,
    /// Percent of the bar that is filled.
    pub fill: u8,
    /// Percent of the window gone by; a bar filled past it is over pace.
    pub mark: Option<u8>,
    pub stale: bool,
}

impl Panel {
    /// Its height on a side bar, in pixels at 100% scale.
    pub fn thick(&self) -> f32 {
        match self {
            Panel::Weather(_) => PANEL_THICK,
            Panel::Meters(meters) => {
                let notes = meters.iter().filter(|m| !m.note.is_empty()).count();
                2.0 * PAD + meters.len() as f32 * METER_ROW + notes as f32 * HOUR_LINE
            }
        }
    }
}

/// A meter's line of text and its bar.
pub const METER_ROW: f32 = HOUR_LINE + 8.0;

/// The clock as a widget: its lines and, in pixels at 100% scale, its length on a top or bottom
/// bar and its height on a side bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockFace {
    pub lines: Vec<clock::Line>,
    pub long: u32,
    pub tall: u32,
}

/// The clock widget at `time`, in the `clock.format` of the config.
pub fn clock_state(format: &str, time: &clock::Time) -> WidgetState {
    let date = clock::render("%A, %d %B %Y", time);
    WidgetState {
        icon: None,
        symbol: String::new(),
        label: String::new(),
        detail: String::new(),
        tooltip: date.into_iter().map(|line| line.text).collect(),
        tint: None,
        clock: Some(ClockFace {
            lines: clock::render(format, time),
            long: clock::extent(format, true) as u32,
            tall: clock::extent(format, false) as u32,
        }),
        panel: None,
    }
}

impl WidgetState {
    /// Whether it is laid out as an icon before its name, with anything else listed under it.
    pub fn listed(&self) -> bool {
        !self.detail.is_empty()
            || self.symbol == glyph(VPN_GLYPH)
            || self.symbol == glyph(MEDIA_GLYPH)
    }

    /// Whether there is an icon or glyph, as opposed to text alone.
    pub fn has_art(&self) -> bool {
        self.icon.is_some() || !self.symbol.is_empty()
    }

    /// Height of the icon on the bar in pixels at 100% scale. The battery is as tall as the ink of
    /// the signal glyph beside it; the volume bars are drawn larger than the glyphs.
    pub fn icon_size(&self) -> f32 {
        match self.icon {
            Some(WidgetIcon::Battery { .. }) => BATTERY_ICON,
            Some(WidgetIcon::Volume { .. }) => VOLUME_ICON,
            Some(WidgetIcon::Memory { .. }) => ICON,
            Some(WidgetIcon::Usage { .. }) => VOLUME_ICON,
            Some(WidgetIcon::Flag { .. }) => FLAG_ICON,
            Some(WidgetIcon::Weather { .. }) => VOLUME_ICON,
            Some(WidgetIcon::Gauge { .. }) => VOLUME_ICON,
            // One line of text for each of the two.
            Some(WidgetIcon::Chips { .. }) => 2.0 * LABEL_LINE,
            None => ICON,
        }
    }

    /// Width over height of the icon.
    pub fn icon_aspect(&self) -> f32 {
        self.icon.map_or(1.0, |icon| icon.aspect())
    }

    /// Whether the label is drawn on the icon, taking no room of its own.
    pub fn label_on_icon(&self) -> bool {
        matches!(self.icon, Some(WidgetIcon::Battery { .. }))
    }
}

const VPN_GLYPH: u32 = 0xE705;
/// Starts a second line; the scene draws it under the icon.
pub const BESIDE_ARROW: char = '\u{21B3}';
const TUN_TINT: [u8; 3] = [0x4C, 0xC2, 0xFF];
/// A music note, shown while the player gives no cover.
const MEDIA_GLYPH: u32 = 0xE8D6;
/// A long title does not make its cell longer than this.
const LISTED_LABEL: f32 = 180.0;

/// Size of an icon on the bar, in pixels at 100% scale.
pub const ICON: f32 = 20.0;
/// A cover beside two lines of text.
pub const COVER: f32 = 36.0;
const VOLUME_ICON: f32 = 26.0;
const BATTERY_ICON: f32 = 18.0;
const FLAG_ICON: f32 = 15.0;
/// Space around a widget's content, and between its icon and label.
pub const PAD: f32 = 2.0;
/// Space kept at the sides of a side bar's rows, and between their cells.
pub const PANEL_PAD: f32 = 4.0;
pub const CELL_GAP: f32 = 2.0;
pub const GAP: f32 = 3.0;
/// Height of a label line under the icon in the stacked layout.
pub const LABEL_LINE: f32 = 19.0;
/// Extra width on a measured label so rounding never trims it.
const SLACK: f32 = 2.0;
/// Thickness of a widget cell on a side bar: icon and label side by side, or stacked.
pub const SIDE_THICK: f32 = 28.0;
pub const STACKED_THICK: f32 = PAD + ICON + 1.0 + LABEL_LINE + PAD;
/// Thickness of the row of a widget with two lines of text.
pub const LINE_THICK: f32 = 2.0 * LABEL_LINE + 2.0 * PAD;
/// The narrowest cell a listed widget's text is shown in; longer lines are cut short.
pub const MIN_LINES_WIDTH: f32 = 70.0;
/// The narrowest and, with its two parts, the height of the weather panel on a side bar.
pub const MIN_PANEL_WIDTH: f32 = 105.0;
/// The narrowest column of an hour; a narrow panel shows fewer of them.
pub const MIN_HOUR_WIDTH: f32 = 24.0;
pub const PANEL_THICK: f32 = 2.0 * PAD + 2.0 * LABEL_LINE + GAP + 2.0 * HOUR_LINE + HOUR_ICON;
/// A line of small text and the icon in an hour's column.
pub const HOUR_LINE: f32 = 16.0;
pub const HOUR_ICON: f32 = 24.0;

/// How long a widget is along the bar in each layout: icon and label side by side, the label under
/// the icon, and the icon alone (a text-only widget keeps its text).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidgetSizes {
    pub side: f32,
    pub stacked: f32,
    pub compact: f32,
}

impl WidgetSizes {
    pub fn array(self) -> [f32; 3] {
        [self.side, self.stacked, self.compact]
    }
}

/// The Start button as a widget. It has no icon or label: the bar draws its art.
pub fn start_state() -> WidgetState {
    WidgetState {
        icon: None,
        symbol: String::new(),
        label: String::new(),
        detail: String::new(),
        tooltip: String::new(),
        tint: None,
        clock: None,
        panel: None,
    }
}

/// The lengths (pixels at 100% scale) of a widget whose label measures `label_width` pixels.
pub fn sizes(state: &WidgetState, label_width: f32) -> WidgetSizes {
    if let Some(face) = &state.clock {
        // `compact` is the text itself, which a narrow cell shrinks to.
        let long = face.long as f32;
        return WidgetSizes {
            side: long,
            stacked: long,
            compact: label_width + 2.0 * PAD,
        };
    }
    if state.listed() {
        let label_width = label_width.min(LISTED_LABEL);
        // `label_width` is that of the longer line.
        let own = ICON + GAP + label_width + SLACK + 2.0 * PAD;
        return WidgetSizes {
            side: own,
            stacked: (label_width + SLACK).max(ICON) + 2.0 * PAD,
            compact: own,
        };
    }
    let text = if state.label.is_empty() || state.label_on_icon() {
        0.0
    } else {
        label_width + SLACK
    };
    let icon = state.icon_size() * state.icon_aspect();
    let floor = ICON + 2.0 * PAD;
    if !state.has_art() {
        let own = (text + 2.0 * PAD).max(floor);
        return WidgetSizes {
            side: own,
            stacked: own,
            compact: own,
        };
    }
    let side = if text > 0.0 { icon + GAP + text } else { icon };
    WidgetSizes {
        side: side + 2.0 * PAD,
        stacked: icon.max(text) + 2.0 * PAD,
        compact: (icon + 2.0 * PAD).max(floor),
    }
}

/// The memory bars; `ram` and `vram` are bytes in use and in all.
pub fn memory_state(ram: (u64, u64), vram: Option<(u64, u64)>) -> WidgetState {
    const GB: f64 = (1u64 << 30) as f64;
    let percent = |(used, total): (u64, u64)| (used.min(total) * 100 / total.max(1)) as u8;
    let line = |name: &str, (used, total): (u64, u64)| {
        format!(
            "{name}: {:.1} of {:.1} GB ({}%)",
            used as f64 / GB,
            total as f64 / GB,
            percent((used, total))
        )
    };
    let mut tooltip = line("RAM", ram);
    if let Some(vram) = vram {
        tooltip = format!("{tooltip}\n{}", line("VRAM", vram));
    }
    let meter = |name: &str, bytes: (u64, u64)| Meter {
        name: name.to_string(),
        value: format!("{:.1}/{:.1} GB", bytes.0 as f64 / GB, bytes.1 as f64 / GB),
        note: String::new(),
        fill: percent(bytes),
        mark: None,
        stale: false,
    };
    let mut meters = vec![meter("RAM", ram)];
    meters.extend(vram.map(|vram| meter("VRAM", vram)));
    WidgetState {
        icon: Some(WidgetIcon::Memory {
            ram: percent(ram),
            vram: vram.map(percent),
        }),
        symbol: String::new(),
        label: String::new(),
        detail: String::new(),
        tooltip,
        tint: None,
        clock: None,
        panel: Some(Panel::Meters(meters)),
    }
}

fn glyph(code: u32) -> String {
    char::from_u32(code).map(String::from).unwrap_or_default()
}

/// Moves widget `from` to the place of widget `to` in the config document `root`, taking over
/// that one's `place` (bar or tray). `shown` is the list in effect when the document has none.
/// False when nothing moved.
pub fn move_widget(root: &mut Value, shown: &[WidgetConfig], from: &str, to: &str) -> bool {
    let Some(root) = root.as_object_mut() else {
        return false;
    };
    let list = root
        .entry("widgets")
        .or_insert_with(|| Value::Array(shown.iter().map(|w| entry(&w.name, w.place)).collect()));
    let Some(list) = list.as_array_mut() else {
        return false;
    };
    let name = |item: &Value| {
        item.as_str()
            .or_else(|| item.get("name")?.as_str())
            .map(str::to_string)
    };
    let at = |wanted: &str| list.iter().position(|i| name(i).as_deref() == Some(wanted));
    let (Some(source), Some(target)) = (at(from), at(to)) else {
        return false;
    };
    if source == target {
        return false;
    }
    let place = match list[target].get("place").and_then(Value::as_str) {
        Some("tray") => WidgetPlace::Tray,
        _ => WidgetPlace::Bar,
    };
    list.remove(source);
    list.insert(target, entry(from, place));
    true
}

fn entry(name: &str, place: WidgetPlace) -> Value {
    match place {
        WidgetPlace::Bar => Value::from(name),
        WidgetPlace::Tray => serde_json::json!({ "name": name, "place": "tray" }),
    }
}

/// Where the machine gets its power from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    Battery,
    /// The power cable is connected and the battery is charging.
    Charging,
    /// The power cable is connected and the battery is not charging, as when it is full.
    Plugged,
}

/// The battery icon for `percent` (0 to 100) and the power source. The number is drawn on the
/// icon; the percent sign is left for the tooltip.
pub fn battery_state(percent: u8, power: Power) -> WidgetState {
    let note = match power {
        Power::Battery => "",
        Power::Charging => ", charging",
        Power::Plugged => ", plugged in",
    };
    WidgetState {
        icon: Some(WidgetIcon::Battery { percent, power }),
        symbol: String::new(),
        label: percent.to_string(),
        detail: String::new(),
        tooltip: format!("Battery: {percent}%{note}"),
        tint: None,
        clock: None,
        panel: None,
    }
}

/// The speaker for `percent` (0 to 100), or the muted one; the tooltip has the percentage.
pub fn volume_state(percent: u8, muted: bool) -> WidgetState {
    let silent = muted || percent == 0;
    let level = if silent {
        0
    } else if percent < 34 {
        1
    } else if percent < 67 {
        2
    } else {
        3
    };
    let tooltip = if muted {
        "Speakers: muted".to_string()
    } else {
        format!("Speakers: {percent}%")
    };
    WidgetState {
        icon: Some(WidgetIcon::Volume {
            level,
            muted: silent,
        }),
        symbol: String::new(),
        label: String::new(),
        detail: String::new(),
        tooltip,
        tint: None,
        clock: None,
        panel: None,
    }
}

/// How the machine is connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Network {
    /// Wi-Fi: the network name and the signal quality in percent.
    Wifi {
        name: String,
        quality: u8,
    },
    Ethernet,
    Offline,
}

/// Signal quality in percent from an RSSI in dBm, linear from -100 dBm (0%) to -50 dBm (100%) as
/// Windows defines its own quality value.
pub fn quality_from_rssi(dbm: i32) -> u8 {
    ((dbm + 100) * 2).clamp(0, 100) as u8
}

/// The Wi-Fi tooltip; the network name is left out when it is not known.
pub fn wifi_tooltip(name: Option<&str>, quality: u8) -> String {
    match name.filter(|n| !n.is_empty()) {
        Some(name) => format!("Wi-Fi: {name}, signal {quality}%"),
        None => format!("Wi-Fi: signal {quality}%"),
    }
}

/// The network glyph: signal bars for Wi-Fi, a plug for a cable, a red crossed globe when offline.
pub fn network_state(network: &Network) -> WidgetState {
    let mut tint = None;
    let (code, tooltip) = match network {
        Network::Wifi { name, quality } => {
            let code = match quality {
                0..=24 => 0xE872,
                25..=49 => 0xE873,
                50..=74 => 0xE874,
                _ => 0xE701,
            };
            (code, wifi_tooltip(Some(name), *quality))
        }
        Network::Ethernet => (0xE839, "Network: wired".to_string()),
        Network::Offline => {
            tint = Some([0xFF, 0x99, 0xA4]);
            (0xF384, "Network: not connected".to_string())
        }
    };
    WidgetState {
        icon: None,
        symbol: glyph(code),
        label: String::new(),
        detail: String::new(),
        tooltip,
        tint,
        clock: None,
        panel: None,
    }
}

/// Whether an adapter of this interface type and driver description carries a VPN while it is up.
pub fn is_vpn_adapter(if_type: u32, description: &str) -> bool {
    // PPP is what the VPN client built into Windows creates.
    const PPP: u32 = 23;
    const DRIVERS: [&str; 8] = [
        "tap-windows",
        "openvpn",
        "wintun",
        "wireguard",
        "tailscale",
        "anyconnect",
        "fortinet",
        "vpn",
    ];
    let description = description.to_lowercase();
    if_type == PPP || DRIVERS.iter().any(|driver| description.contains(driver))
}

/// Whether the adapter is one OpenVPN uses, so that the profile of its client applies to it.
pub fn is_openvpn_adapter(description: &str) -> bool {
    let description = description.to_lowercase();
    description.contains("openvpn") || description.contains("tap-windows")
}

/// The name of the connected profile in the text of OpenVPN Connect's `config.json`, which holds
/// JSON documents as strings inside JSON.
pub fn openvpn_profile(config: &str) -> Option<String> {
    let nested = |value: &Value, key: &str| -> Option<Value> {
        serde_json::from_str(value.get(key)?.as_str()?).ok()
    };
    let config: Value = serde_json::from_str(config).ok()?;
    let status = nested(&nested(&config, "persist:root")?, "status")?;
    let profile = status.get("connectedProfile")?;
    ["profileDisplayName", "profileName"]
        .iter()
        .find_map(|key| profile.get(key)?.as_str().filter(|name| !name.is_empty()))
        .map(str::to_string)
}

/// The VPN glyph before the name of what has the default route: green when that is a VPN, else
/// grey before the `local` network. `beside` are the connections without the default route.
fn route_state(
    default: Option<&str>,
    local: &str,
    beside: &[&str],
    tooltip: String,
) -> WidgetState {
    let detail = if beside.is_empty() {
        String::new()
    } else {
        format!("{BESIDE_ARROW} {}", beside.join(", "))
    };
    WidgetState {
        icon: None,
        symbol: glyph(VPN_GLYPH),
        label: default.unwrap_or(local).to_string(),
        tooltip,
        detail,
        clock: None,
        tint: Some(if default.is_some() {
            [0x6C, 0xCB, 0x5F]
        } else {
            [0x8A, 0x8A, 0x8A]
        }),
        panel: None,
    }
}

/// `adapter` is the connected VPN adapter's name and whether it has the default route; `profile`
/// what it is connected to, when known.
pub fn vpn_state(adapter: Option<(&str, bool)>, profile: Option<&str>, local: &str) -> WidgetState {
    let Some((name, default)) = adapter else {
        let tooltip = format!("VPN: not connected, default route: {local}");
        return route_state(None, local, &[], tooltip);
    };
    let what = profile.unwrap_or(name);
    if default {
        route_state(
            Some(what),
            local,
            &[],
            format!("VPN: {what} ({name}), default route"),
        )
    } else {
        let tooltip = format!("VPN: {what} ({name}), default route: {local}");
        route_state(None, local, &[what], tooltip)
    }
}

/// The exit address as a flag and country code; `dim` while blinking. None yet shows a `?`.
pub fn exit_state(exit: Option<&Exit>, dim: bool) -> WidgetState {
    let code = |e: &Exit| String::from_utf8_lossy(&e.country).to_uppercase();
    WidgetState {
        icon: exit.map(|e| WidgetIcon::Flag {
            country: e.country,
            dim,
        }),
        symbol: exit.map_or_else(|| glyph(0xE774), |_| String::new()),
        label: exit.map_or_else(|| "?".to_string(), code),
        detail: String::new(),
        tooltip: exit.map_or_else(
            || "Exit IP: unknown".to_string(),
            |e| format!("Exit IP: {} ({})", e.ip, code(e)),
        ),
        tint: None,
        clock: None,
        panel: None,
    }
}

/// The VPN widget while Throne has something running; none when it is idle, which leaves the
/// adapters to say.
pub fn throne_state(status: &throne::Status, local: &str) -> Option<WidgetState> {
    if status.state == "idle" {
        return None;
    }
    // Tun only takes the traffic in; the routing profile says where it goes, and a `direct`
    // profile is no tunnel of its own.
    let direct = status.profile_type.as_deref() == Some("direct");
    let through = status.state == "running"
        && status.tun
        && !direct
        && status.routing.as_ref().and_then(|r| r.default_outbound) == Some(throne::PROXY);
    let profile = status.profile.as_deref().unwrap_or("Throne");
    let default = through.then_some(profile);

    let connecting = format!("{}...", status.state);
    let mut beside: Vec<&str> = Vec::new();
    if status.state != "running" {
        beside.push(&connecting);
    } else {
        if let Some(routing) = status.routing.as_ref() {
            beside.extend(routing.endpoint_names.iter().map(String::as_str));
        }
        if through {
            beside.retain(|name| *name != profile);
        } else if beside.is_empty() && !direct {
            beside.push(profile);
        }
    }
    let route = default.unwrap_or(local);
    let mut tooltip = format!("Throne: default route: {route}");
    if !beside.is_empty() {
        tooltip = format!("{tooltip}, also {}", beside.join(", "));
    }
    let mut state = route_state(default, local, &beside, tooltip);
    if status.tun {
        state.tint = Some(TUN_TINT);
        state.tooltip.push_str("\nTun is on");
    }
    Some(state)
}

/// What plays: the title, with the artist under it.
pub fn media_state(title: &str, artist: &str, paused: bool) -> WidgetState {
    let mut tooltip = match artist {
        "" => title.to_string(),
        _ => format!("{title} - {artist}"),
    };
    if paused {
        tooltip.push_str(" (paused)");
    }
    WidgetState {
        icon: None,
        symbol: glyph(MEDIA_GLYPH),
        label: title.to_string(),
        detail: artist.to_string(),
        tooltip,
        tint: None,
        clock: None,
        panel: None,
    }
}

/// The input language indicator: the language code in capitals, two letters such as `EN` (three
/// for a language that has no two letter code).
pub fn language_state(iso_code: &str) -> WidgetState {
    let code: String = iso_code
        .chars()
        .take(3)
        .flat_map(char::to_uppercase)
        .collect();
    WidgetState {
        icon: None,
        symbol: String::new(),
        tooltip: format!("Input language: {code}"),
        label: code,
        detail: String::new(),
        tint: None,
        clock: None,
        panel: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_state_carries_the_level_and_power() {
        assert_eq!(
            battery_state(60, Power::Charging).icon,
            Some(WidgetIcon::Battery {
                percent: 60,
                power: Power::Charging
            })
        );
        assert!(battery_state(60, Power::Battery).symbol.is_empty());
    }

    #[test]
    fn battery_tooltip_says_how_it_is_powered() {
        assert_eq!(
            battery_state(80, Power::Charging).tooltip,
            "Battery: 80%, charging"
        );
        assert_eq!(
            battery_state(100, Power::Plugged).tooltip,
            "Battery: 100%, plugged in"
        );
        assert_eq!(battery_state(80, Power::Battery).tooltip, "Battery: 80%");
        assert_eq!(battery_state(80, Power::Battery).label, "80");
    }

    #[test]
    fn volume_icon_follows_the_level_and_mute() {
        let icon = |percent, muted| volume_state(percent, muted).icon;
        let volume = |level, muted| Some(WidgetIcon::Volume { level, muted });
        assert_eq!(icon(0, false), volume(0, true));
        assert_eq!(icon(50, true), volume(0, true));
        assert_eq!(icon(20, false), volume(1, false));
        assert_eq!(icon(50, false), volume(2, false));
        assert_eq!(icon(90, false), volume(3, false));
        assert_eq!(volume_state(50, true).label, "");
        assert_eq!(volume_state(50, false).label, "");
        assert_eq!(volume_state(50, false).tooltip, "Speakers: 50%");
    }

    #[test]
    fn wifi_glyph_follows_the_signal() {
        let wifi = |quality| Network::Wifi {
            name: "home".to_string(),
            quality,
        };
        assert_eq!(network_state(&wifi(10)).symbol, "\u{E872}");
        assert_eq!(network_state(&wifi(60)).symbol, "\u{E874}");
        assert_eq!(network_state(&wifi(100)).symbol, "\u{E701}");
        assert_eq!(network_state(&wifi(60)).tooltip, "Wi-Fi: home, signal 60%");
        assert_eq!(network_state(&Network::Ethernet).symbol, "\u{E839}");
        assert_eq!(network_state(&Network::Offline).symbol, "\u{F384}");
        assert_eq!(
            network_state(&Network::Offline).tint,
            Some([0xFF, 0x99, 0xA4])
        );
    }

    #[test]
    fn vpn_adapters_are_told_from_the_others() {
        assert!(is_vpn_adapter(
            6,
            "TAP-Windows Adapter V9 for OpenVPN Connect"
        ));
        assert!(is_vpn_adapter(53, "OpenVPN Data Channel Offload"));
        assert!(is_vpn_adapter(53, "WireGuard Tunnel"));
        assert!(is_vpn_adapter(23, "Work"));
        assert!(!is_vpn_adapter(6, "Intel(R) Ethernet Connection"));
        assert!(!is_vpn_adapter(6, "Hyper-V Virtual Ethernet Adapter"));
        assert!(!is_vpn_adapter(71, "Intel(R) Wi-Fi 6 AX201 160MHz"));
    }

    #[test]
    fn the_vpn_row_leads_with_what_has_the_default_route() {
        let off = vpn_state(None, Some("stale"), "home");
        assert_eq!((off.label.as_str(), off.detail.as_str()), ("home", ""));
        let on = vpn_state(Some(("tap", true)), Some("office"), "home");
        assert_eq!((on.label.as_str(), on.detail.as_str()), ("office", ""));
        assert_ne!(on.tint, off.tint);
        let beside = vpn_state(Some(("tap", false)), None, "home");
        assert_eq!(beside.label, "home");
        assert_eq!(beside.detail, "\u{21B3} tap");
        assert_eq!(beside.tint, off.tint);
        assert!(off.listed());
    }

    #[test]
    fn throne_lists_its_endpoints_under_the_default_route() {
        let status = |state: &str, tun, outbound: i64, endpoints: &[&str]| throne::Status {
            state: state.to_string(),
            profile: Some("de".to_string()),
            tun,
            system_proxy: !tun,
            profile_type: None,
            route: Some(1),
            routing: Some(throne::Routing {
                kind: "rules".to_string(),
                default_outbound: Some(outbound),
                endpoints: Vec::new(),
                endpoint_names: endpoints.iter().map(|e| e.to_string()).collect(),
            }),
        };
        let rows = |status: &throne::Status| {
            let state = throne_state(status, "home").unwrap();
            (state.label, state.detail)
        };
        let row = |label: &str, detail: &str| (label.to_string(), detail.to_string());
        assert_eq!(throne_state(&status("idle", true, -1, &[]), "home"), None);
        let through = status("running", true, throne::PROXY, &["lab"]);
        assert_eq!(rows(&through), row("de", "\u{21B3} lab"));
        let bypass = status("running", true, -2, &["lab"]);
        assert_eq!(rows(&bypass), row("home", "\u{21B3} lab"));
        let alone = status("running", false, throne::PROXY, &[]);
        assert_eq!(rows(&alone), row("home", "\u{21B3} de"));
        let mut placeholder = status("running", true, throne::PROXY, &[]);
        placeholder.profile_type = Some("direct".to_string());
        assert_eq!(rows(&placeholder), row("home", ""));
        let connecting = status("connecting", true, throne::PROXY, &[]);
        assert_eq!(rows(&connecting), row("home", "\u{21B3} connecting..."));
        let tint = |status: &throne::Status| throne_state(status, "home").unwrap().tint;
        assert_eq!(tint(&through), Some(TUN_TINT));
        assert_ne!(tint(&alone), Some(TUN_TINT));
    }

    #[test]
    fn media_is_listed_and_a_long_title_stays_in_bounds() {
        let state = media_state("Song", "", true);
        assert_eq!(state.tooltip, "Song (paused)");
        assert!(state.listed());
        assert!(sizes(&state, 900.0).side < 220.0);
        assert_eq!(media_state("Song", "Band", false).tooltip, "Song - Band");
    }

    #[test]
    fn the_openvpn_profile_is_read_from_the_nested_config() {
        let config = |status: Value| {
            let root = serde_json::json!({ "status": status.to_string() });
            serde_json::json!({ "persist:root": root.to_string() }).to_string()
        };
        let connected =
            serde_json::json!({ "connectedProfile": { "profileDisplayName": "office" } });
        assert_eq!(
            openvpn_profile(&config(connected)),
            Some("office".to_string())
        );
        assert_eq!(openvpn_profile(&config(serde_json::json!({}))), None);
        assert_eq!(openvpn_profile("not json"), None);
    }

    #[test]
    fn a_dragged_widget_takes_the_target_position_and_place() {
        let moved = |from, to| {
            let mut root = serde_json::json!({
                "widgets": ["language", "network", {"name": "battery", "place": "tray"}]
            });
            move_widget(&mut root, &[], from, to).then(|| root["widgets"].clone())
        };
        assert_eq!(
            moved("network", "language"),
            Some(serde_json::json!(["network", "language", {"name": "battery", "place": "tray"}]))
        );
        assert_eq!(
            moved("language", "battery"),
            Some(serde_json::json!([
                "network",
                {"name": "battery", "place": "tray"},
                {"name": "language", "place": "tray"}
            ]))
        );
        assert_eq!(moved("language", "language"), None);
        assert_eq!(moved("language", "volume"), None);
    }

    #[test]
    fn a_config_without_widgets_gets_the_shown_list() {
        let shown = ["language", "network"].map(|name| WidgetConfig {
            name: name.to_string(),
            place: WidgetPlace::Bar,
        });
        let mut root = serde_json::json!({ "version": 1 });
        assert!(move_widget(&mut root, &shown, "network", "language"));
        assert_eq!(root["widgets"], serde_json::json!(["network", "language"]));
    }

    #[test]
    fn rssi_maps_linearly_to_quality() {
        assert_eq!(quality_from_rssi(-100), 0);
        assert_eq!(quality_from_rssi(-75), 50);
        assert_eq!(quality_from_rssi(-50), 100);
        assert_eq!(quality_from_rssi(-30), 100);
        assert_eq!(quality_from_rssi(-120), 0);
    }

    #[test]
    fn the_wifi_tooltip_leaves_out_an_unknown_name() {
        assert_eq!(wifi_tooltip(Some("home"), 60), "Wi-Fi: home, signal 60%");
        assert_eq!(wifi_tooltip(None, 60), "Wi-Fi: signal 60%");
        assert_eq!(wifi_tooltip(Some(""), 60), "Wi-Fi: signal 60%");
    }

    #[test]
    fn language_is_two_capital_letters() {
        let state = language_state("en");
        assert_eq!(state.label, "EN");
        assert_eq!(state.tooltip, "Input language: EN");
        assert!(!state.has_art());
        assert_eq!(language_state("ru").label, "RU");
        assert_eq!(language_state("fil").label, "FIL");
    }

    #[test]
    fn memory_is_told_in_gigabytes_and_percent() {
        let state = memory_state((8 << 30, 32 << 30), Some((3 << 29, 8 << 30)));
        assert_eq!(
            state.tooltip,
            "RAM: 8.0 of 32.0 GB (25%)\nVRAM: 1.5 of 8.0 GB (18%)"
        );
        assert_eq!(
            state.icon,
            Some(WidgetIcon::Memory {
                ram: 25,
                vram: Some(18)
            })
        );
    }

    #[test]
    fn the_clock_widget_is_as_long_as_the_fixed_clock() {
        let time = clock::Time::hm(9, 5);
        let state = clock_state("%H:%M", &time);
        let face = state.clock.clone().unwrap();
        assert_eq!(face.lines[0].text, "09:05");
        assert_eq!((face.long, face.tall), (80, 30));
        assert_eq!(sizes(&state, 35.0).side, 80.0);
        assert_eq!(sizes(&state, 35.0).compact, 39.0);
    }

    #[test]
    fn sizes_grow_with_the_label_and_shrink_in_the_stacked_and_compact_layouts() {
        let state = WidgetState {
            label: "100%".to_string(),
            ..volume_state(80, false)
        };
        let labeled = sizes(&state, 26.0);
        assert_eq!(labeled.side, 2.0 + 26.0 + 3.0 + 28.0 + 2.0);
        assert_eq!(labeled.stacked, 2.0 + 28.0 + 2.0);
        assert_eq!(labeled.compact, 2.0 + 26.0 + 2.0);
        assert!(labeled.compact < labeled.stacked && labeled.stacked < labeled.side);
        let language = sizes(&language_state("en"), 20.0);
        assert_eq!(language.side, language.compact);
        assert_eq!(language.side, 2.0 + 22.0 + 2.0);
    }

    #[test]
    fn the_volume_bars_are_larger_than_glyphs_and_the_battery_as_tall_as_the_signal_ink() {
        let battery = battery_state(80, Power::Battery);
        assert_eq!(battery.icon_size(), 18.0);
        assert_eq!(volume_state(80, false).icon_size(), 26.0);
        assert_eq!(language_state("en").icon_size(), 20.0);
        assert!(battery.label_on_icon());
        assert!(!volume_state(80, false).label_on_icon());
        assert_eq!(battery.icon_aspect(), 1.75);
        let battery_sizes = sizes(&battery, 26.0);
        assert_eq!(battery_sizes.side, 2.0 + 31.5 + 2.0);
        assert_eq!(battery_sizes.stacked, battery_sizes.side);
        assert_eq!(battery_sizes.compact, battery_sizes.side);
    }

    #[test]
    fn a_widget_without_a_label_is_icon_sized_in_every_layout() {
        let network = sizes(
            &network_state(&Network::Wifi {
                name: "home".to_string(),
                quality: 100,
            }),
            0.0,
        );
        assert_eq!([network.side, network.stacked, network.compact], [24.0; 3]);
    }
}
