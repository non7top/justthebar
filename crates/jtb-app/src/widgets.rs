//! The built-in bar widgets. Each one reads some system state and shows it either on the bar itself
//! or as a small cell in the notification area; `prybar.json` picks which ones and where.
use std::cell::RefCell;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use jtb_core::config::{WidgetConfig, WidgetPlace};
use jtb_core::containers::{self, Container};
use jtb_core::hardware::{self, Mode};
use jtb_core::icon::Icon;
use jtb_core::media::Corner;
use jtb_core::scene::{BigCover, PanelView, Part, StartView, WidgetView};
use jtb_core::settings::{Kind, OptionSpec};
use jtb_core::usage;
use jtb_core::weather;
use jtb_core::widget::{self, WidgetState};
use jtb_core::widgeticon;
use jtb_win::plugin::Input;
use jtb_win::{glyph, media, memory, system};

const SYMBOL_FONT: &str = "Segoe MDL2 Assets";
const TEXT_FONT: &str = "Segoe UI Semibold";
/// The font and pixel size the bar draws labels in; a label is measured in it to size its cell.
const BAR_FONT: &str = "Segoe UI";
const BAR_FONT_PX: u32 = 14;
const BITMAP_SIZE: u32 = 32;
const WHITE: [u8; 3] = [255, 255, 255];

/// What a click asks the app to do, once the widget list is no longer borrowed.
pub enum Action {
    /// The quick settings panel (Win+A).
    QuickSettings,
    /// The list of input languages.
    LanguageMenu,
    /// The VPN client, or the VPN page of Windows settings.
    Vpn,
    /// The calendar flyout.
    Calendar,
    /// The Start menu.
    Start,
    /// The list of performance modes, with the current one marked.
    PerformanceMode(Option<Mode>),
    /// A plugin's own handling of the mouse, which may run a message loop.
    Plugin(std::rc::Rc<jtb_win::plugin::Instance>, Input),
}

pub trait Widget {
    /// The name used in `prybar.json`.
    fn name(&self) -> &'static str;
    /// The name shown to people.
    fn title(&self) -> &'static str;
    /// What the widgets window says about it.
    fn description(&self) -> &'static str;
    /// The widget's settings in `prybar.json`; its settings window is built from them.
    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }
    /// Says in the settings window how the current settings work.
    fn status(&self) -> Option<String> {
        None
    }
    /// Rejects a value that the option's type alone would accept.
    fn check(&self, _path: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }
    /// What the widget shows now; none hides it (a battery widget on a desktop).
    fn state(&mut self) -> Option<WidgetState>;
    /// Whether the widget is cheap and changes fast enough to be read every 100 ms.
    fn quick(&self) -> bool {
        false
    }
    /// A tooltip read when it is shown, for what is too costly or gated to read on every poll; none
    /// uses the one in the state.
    fn tooltip(&mut self) -> Option<String> {
        None
    }
    /// A picture that takes the place of the glyph.
    fn picture(&mut self) -> Option<Arc<Icon>> {
        None
    }
    /// Set while the widget is to be a square of its picture on a side bar.
    fn expanded(&mut self) -> Option<Expanded> {
        None
    }
    /// Set on the Start widget, which is drawn as the Start button.
    fn start(&mut self) -> Option<StartView> {
        None
    }
    /// A left click on the widget.
    fn click(&mut self) -> Option<Action> {
        None
    }
    /// The mouse beyond the left click: none leaves it to the bar.
    fn input(&mut self, _input: Input) -> Option<Action> {
        None
    }
    /// The picture that takes the icon's place while the pointer is on the widget.
    fn hover_picture(&mut self) -> Option<Arc<Icon>> {
        None
    }
    /// Whose volume the mouse wheel turns over the widget.
    fn wheel(&self) -> Option<VolumeOf> {
        None
    }
}

/// The pictures of an expanded widget: as it is, and while the pointer is on it.
pub struct Expanded {
    picture: Option<Arc<Icon>>,
    hover: Arc<Icon>,
}

#[derive(PartialEq)]
pub enum VolumeOf {
    Speakers,
    /// The player, as Windows names it.
    App(String),
}

static THRONE_OPTIONS: [OptionSpec; 2] = [
    OptionSpec {
        path: "throne.key",
        kind: Kind::Secret,
        description: "Throne API key (empty turns Throne off)",
        default: "",
    },
    OptionSpec {
        path: "throne.port",
        kind: Kind::Int { min: 1, max: 65535 },
        description: "Throne API port",
        default: "9095",
    },
];

struct Battery;

impl Widget for Battery {
    fn name(&self) -> &'static str {
        "battery"
    }

    fn title(&self) -> &'static str {
        "Battery"
    }

    fn description(&self) -> &'static str {
        "The charge of the battery, with a bolt while on power. Click it for quick settings."
    }

    fn state(&mut self) -> Option<WidgetState> {
        system::battery().map(|(percent, power)| widget::battery_state(percent, power))
    }

    fn click(&mut self) -> Option<Action> {
        Some(Action::QuickSettings)
    }
}

struct Language;

impl Widget for Language {
    fn name(&self) -> &'static str {
        "language"
    }

    fn title(&self) -> &'static str {
        "Input language"
    }

    fn description(&self) -> &'static str {
        "The input language you type in. Click it to pick another."
    }

    fn state(&mut self) -> Option<WidgetState> {
        system::input_language().map(|code| widget::language_state(&code))
    }

    fn quick(&self) -> bool {
        true
    }

    fn click(&mut self) -> Option<Action> {
        Some(Action::LanguageMenu)
    }
}

#[derive(Default)]
struct Volume {
    last_error: Option<String>,
}

impl Widget for Volume {
    fn name(&self) -> &'static str {
        "volume"
    }

    fn title(&self) -> &'static str {
        "Volume"
    }

    fn description(&self) -> &'static str {
        "How loud the speakers are. The wheel turns them up and down."
    }

    fn quick(&self) -> bool {
        true
    }

    fn state(&mut self) -> Option<WidgetState> {
        match system::volume() {
            Ok((percent, muted)) => {
                self.last_error = None;
                Some(widget::volume_state(percent, muted))
            }
            Err(error) => {
                if self.last_error.as_ref() != Some(&error) {
                    crate::log(&format!("widgets: volume cannot be read: {error}"));
                    self.last_error = Some(error);
                }
                None
            }
        }
    }

    fn click(&mut self) -> Option<Action> {
        Some(Action::QuickSettings)
    }

    fn wheel(&self) -> Option<VolumeOf> {
        Some(VolumeOf::Speakers)
    }
}

#[derive(Default)]
struct Network {
    was_offline: bool,
    /// The signal of the Wi-Fi connection at the last poll; none when not on Wi-Fi.
    quality: Option<u8>,
}

impl Widget for Network {
    fn name(&self) -> &'static str {
        "network"
    }

    fn title(&self) -> &'static str {
        "Network"
    }

    fn description(&self) -> &'static str {
        "Wi-Fi signal, wired or offline at a glance. Click it for quick settings."
    }

    fn state(&mut self) -> Option<WidgetState> {
        let network = system::network();
        let state = widget::network_state(&network);
        let offline = network == widget::Network::Offline;
        if offline && !self.was_offline {
            crate::log(&format!(
                "widgets: no connection found among {}",
                system::network_report()
            ));
        }
        self.was_offline = offline;
        self.quality = match network {
            widget::Network::Wifi { quality, .. } => Some(quality),
            _ => None,
        };
        Some(state)
    }

    fn tooltip(&mut self) -> Option<String> {
        let quality = self.quality?;
        Some(widget::wifi_tooltip(
            system::wifi_name().as_deref(),
            quality,
        ))
    }

    fn click(&mut self) -> Option<Action> {
        Some(Action::QuickSettings)
    }
}

#[derive(Default)]
struct Vpn {
    /// Whether Throne is what is shown, so that a click does not open another client.
    throne: bool,
    /// The profile in OpenVPN Connect's config, with the file time it was read at.
    profile: Option<(SystemTime, Option<String>)>,
}

impl Vpn {
    fn profile(&mut self) -> Option<String> {
        let path = std::path::Path::new(&std::env::var_os("APPDATA")?)
            .join(r"OpenVPN Connect\config.json");
        let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
        if self.profile.as_ref().is_none_or(|(at, _)| *at != modified) {
            let text = std::fs::read_to_string(&path).ok()?;
            self.profile = Some((modified, widget::openvpn_profile(&text)));
        }
        self.profile.as_ref()?.1.clone()
    }
}

impl Widget for Vpn {
    fn name(&self) -> &'static str {
        "vpn"
    }

    fn title(&self) -> &'static str {
        "VPN"
    }

    fn description(&self) -> &'static str {
        "Where your traffic goes: the VPN that is connected, or the local network."
    }

    fn options(&self) -> &'static [OptionSpec] {
        &THRONE_OPTIONS
    }

    fn status(&self) -> Option<String> {
        let text = if crate::current_config().throne.key.is_empty() {
            "Throne is not set up. Its key: Settings, Integration Settings, Throne API."
        } else if crate::throne::status().is_some() {
            "Throne answers with these settings."
        } else {
            "Throne does not answer with these settings."
        };
        Some(text.to_string())
    }

    fn check(&self, path: &str, value: &str) -> Result<(), String> {
        let wrong = path == "throne.key"
            && !value.is_empty()
            && jtb_core::throne::decode_key(value).is_none();
        if wrong {
            return Err("copy it with the button next to the key in Throne".to_string());
        }
        Ok(())
    }

    fn state(&mut self) -> Option<WidgetState> {
        let local = system::wifi_name().unwrap_or_else(|| {
            let name = match system::network() {
                widget::Network::Wifi { .. } => "Wi-Fi",
                widget::Network::Ethernet => "Ethernet",
                widget::Network::Offline => "offline",
            };
            name.to_string()
        });
        let throne = crate::throne::status().and_then(|s| widget::throne_state(&s, &local));
        self.throne = throne.is_some();
        if throne.is_some() {
            return throne;
        }
        let adapter = system::vpn();
        let profile = match &adapter {
            Some(vpn) if widget::is_openvpn_adapter(&vpn.description) => self.profile(),
            _ => None,
        };
        Some(widget::vpn_state(
            adapter
                .as_ref()
                .map(|vpn| (vpn.name.as_str(), vpn.default_route)),
            profile.as_deref(),
            &local,
        ))
    }

    fn click(&mut self) -> Option<Action> {
        (!self.throne).then_some(Action::Vpn)
    }
}

fn mode_menu(current: Option<Mode>) {
    thread_local! {
        static DISMISSED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    }
    // The click that closes the menu reaches the widget too and would open it again.
    if DISMISSED
        .get()
        .is_some_and(|at| at.elapsed() < Duration::from_millis(500))
    {
        return;
    }
    let Some(anchor) = crate::bar::flyout_anchor() else {
        return;
    };
    let labels = Mode::ALL.map(|mode| {
        let mark = if current == Some(mode) {
            " (current)"
        } else {
            ""
        };
        format!("{}{mark}", mode.name())
    });
    let items = labels.each_ref().map(|label| (label.as_str(), true));
    let chosen = jtb_win::shell::popup_menu(anchor.window, &items);
    DISMISSED.set(chosen.is_none().then(Instant::now));
    if let Some(mode) = chosen.and_then(|i| Mode::ALL.get(i)) {
        crate::hardware::select(*mode);
    }
}

/// How long the flag blinks after the exit address changed, and the length of each half.
const BLINK: std::time::Duration = std::time::Duration::from_secs(3);
const BLINK_HALF_MS: u128 = 300;

#[derive(Default)]
struct ExitFlag {
    /// The last known answer, and when it last became another one.
    seen: Option<jtb_core::exitip::Exit>,
    changed: Option<std::time::Instant>,
}

impl Widget for ExitFlag {
    fn name(&self) -> &'static str {
        "exit-flag"
    }

    fn title(&self) -> &'static str {
        "Exit country flag"
    }

    fn description(&self) -> &'static str {
        "The flag of the country your address is seen from. It blinks on a change."
    }

    fn state(&mut self) -> Option<WidgetState> {
        let exit = crate::exitip::current();
        if let Some(now) = &exit {
            if self.seen.as_ref().is_some_and(|seen| seen != now) {
                self.changed = Some(std::time::Instant::now());
            }
            self.seen = Some(now.clone());
        }
        let dim = self.changed.is_some_and(|at| {
            at.elapsed() < BLINK && (at.elapsed().as_millis() / BLINK_HALF_MS).is_multiple_of(2)
        });
        Some(widget::exit_state(exit.as_ref(), dim))
    }

    fn quick(&self) -> bool {
        true
    }
}

fn open_vpn() {
    let client = std::env::var_os("ProgramFiles")
        .map(|dir| std::path::Path::new(&dir).join(r"OpenVPN Connect\OpenVPNConnect.exe"))
        .filter(|exe| exe.is_file());
    let target = match &client {
        Some(exe) => exe.to_string_lossy().into_owned(),
        None => "ms-settings:network-vpn".to_string(),
    };
    if !jtb_win::tasks::launch(&target, &[]) {
        crate::log(&format!("widgets: cannot open {target}"));
    }
}

/// The cover and the player's icon that pictures were made of.
type Seen = (Option<Arc<media::Art>>, Option<Arc<Icon>>);

fn same_seen(a: &Seen, b: &Seen) -> bool {
    fn same<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
        a.as_ref().map(Arc::as_ptr) == b.as_ref().map(Arc::as_ptr)
    }
    same(&a.0, &b.0) && same(&a.1, &b.1)
}

#[derive(Default)]
struct Media {
    /// What was last seen, with the small and large pictures made of it.
    cover: Option<(Seen, Arc<Icon>, Arc<Icon>)>,
    /// The player last logged.
    player: String,
}

/// The large cover with the player's icon, and its side.
fn large_face(seen: &Seen) -> (Option<Vec<u8>>, u32) {
    let art = seen.0.as_deref();
    let size = art.map_or(media::LARGE, |art| art.size);
    let cover = art.map(|art| art.large.as_slice());
    let face = jtb_core::media::face(cover, size, seen.1.as_deref(), Corner::TopRight);
    (face, size)
}

fn small_face(seen: &Seen) -> Option<Vec<u8>> {
    let cover = seen.0.as_deref().map(|art| art.small.as_slice());
    jtb_core::media::face(cover, media::ART, seen.1.as_deref(), Corner::BottomRight)
}

fn square(side: u32, bgra: Vec<u8>) -> Arc<Icon> {
    Arc::new(Icon {
        id: crate::next_icon_id(),
        width: side,
        height: side,
        bgra,
    })
}

impl Widget for Media {
    fn name(&self) -> &'static str {
        "media"
    }

    fn title(&self) -> &'static str {
        "Now playing"
    }

    fn description(&self) -> &'static str {
        "Cover, title and artist of what plays. Click to pause, scroll for its volume."
    }

    fn state(&mut self) -> Option<WidgetState> {
        let playing = media::playing();
        if let Some(p) = &playing {
            let player = format!("{:?}, icon {}", p.app, p.icon.is_some());
            if player != self.player {
                crate::log(&format!("widgets: media player {player}"));
                self.player = player;
            }
        }
        let seen = playing
            .as_ref()
            .map(|p| (p.art.clone(), p.icon.clone()))
            .unwrap_or_default();
        self.cover = match self.cover.take() {
            Some(old) if same_seen(&old.0, &seen) => Some(old),
            _ => small_face(&seen).and_then(|small| {
                let (large, size) = large_face(&seen);
                Some((seen, square(media::ART, small), square(size, large?)))
            }),
        };
        playing.map(|p| widget::media_state(&p.title, &p.artist, p.paused))
    }

    fn picture(&mut self) -> Option<Arc<Icon>> {
        self.cover.as_ref().map(|(_, small, _)| Arc::clone(small))
    }

    fn click(&mut self) -> Option<Action> {
        media::send(media::Command::Toggle);
        None
    }

    fn hover_picture(&mut self) -> Option<Arc<Icon>> {
        let playing = media::playing()?;
        let face = small_face(&(playing.art, playing.icon));
        let marked = jtb_core::media::marked_cover(face.as_deref(), media::ART, playing.paused);
        Some(square(media::ART, marked))
    }

    fn expanded(&mut self) -> Option<Expanded> {
        let playing = media::playing()?;
        let (face, size) = large_face(&(playing.art, playing.icon));
        let marked = jtb_core::media::marked_cover(face.as_deref(), size, playing.paused);
        Some(Expanded {
            picture: self.cover.as_ref().map(|(_, _, large)| Arc::clone(large)),
            hover: square(size, marked),
        })
    }

    fn wheel(&self) -> Option<VolumeOf> {
        media::playing().map(|p| VolumeOf::App(p.app))
    }
}

#[derive(Default)]
struct Memory {
    /// Made on the first reading; an error is not tried again.
    video: Option<Result<memory::Video, String>>,
}

impl Widget for Memory {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn title(&self) -> &'static str {
        "Memory"
    }

    fn description(&self) -> &'static str {
        "Bars for the memory and video memory in use."
    }

    fn state(&mut self) -> Option<WidgetState> {
        let ram = memory::ram()?;
        let video = self.video.get_or_insert_with(|| {
            memory::Video::new().inspect_err(|e| {
                crate::log(&format!("widgets: video memory cannot be read: {e}"));
            })
        });
        let vram = video.as_ref().ok().and_then(|v| v.read().ok());
        let state = widget::memory_state(ram, vram);
        Some(state)
    }
}

static USAGE_OPTIONS: [OptionSpec; 1] = [OptionSpec {
    path: "ai_usage.file",
    kind: Kind::File,
    description: "File the status lines of Claude Code and agy write",
    default: "",
}];

#[derive(Default)]
struct AiUsage {
    /// The path, when it was read, and its text or why there is none.
    read: Option<(String, Instant, Result<String, String>)>,
}

impl Widget for AiUsage {
    fn name(&self) -> &'static str {
        "ai-usage"
    }

    fn title(&self) -> &'static str {
        "AI usage"
    }

    fn description(&self) -> &'static str {
        "How much of the Claude Code and agy limits is used and when they reset."
    }

    fn options(&self) -> &'static [OptionSpec] {
        &USAGE_OPTIONS
    }

    fn state(&mut self) -> Option<WidgetState> {
        /// The status lines write no more often than this.
        const EVERY: Duration = Duration::from_secs(60);
        let config = crate::current_config().ai_usage;
        let path = config.file;
        let fresh = |(of, at, _): &(String, Instant, _)| *of == path && at.elapsed() < EVERY;
        if !self.read.as_ref().is_some_and(fresh) {
            let text = if path.is_empty() {
                Err("no file chosen; right click to choose one".to_string())
            } else {
                std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
            };
            self.read = Some((path, Instant::now(), text));
        }
        let text = &self.read.as_ref()?.2;
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        // Whole minutes, so that the widget is drawn again only once a minute.
        let state = usage::usage_state(
            text.as_deref().unwrap_or_default(),
            now / 60 * 60,
            text.as_ref().err().map(String::as_str),
        );
        Some(state)
    }
}

struct Clock;

impl Widget for Clock {
    fn name(&self) -> &'static str {
        containers::CLOCK
    }

    fn title(&self) -> &'static str {
        "Clock"
    }

    fn description(&self) -> &'static str {
        "The time and date, in the format you chose. Click it for the calendar."
    }

    fn state(&mut self) -> Option<WidgetState> {
        let format = crate::clock_format();
        Some(widget::clock_state(&format, &crate::bar::local_time()))
    }

    fn click(&mut self) -> Option<Action> {
        Some(Action::Calendar)
    }
}

/// A part of the bar that the layout puts where this widget is; it draws nothing itself.
struct PartOfBar(&'static str);

impl Widget for PartOfBar {
    fn name(&self) -> &'static str {
        self.0
    }

    fn title(&self) -> &'static str {
        match self.0 {
            containers::TRAY => "Notification area",
            _ => "Task list",
        }
    }

    fn description(&self) -> &'static str {
        match self.0 {
            containers::TRAY => "The tray icons, in a row of their own.",
            _ => "The window buttons. They take the room the other rows leave.",
        }
    }

    fn state(&mut self) -> Option<WidgetState> {
        Some(widget::start_state())
    }
}

struct Start;

impl Widget for Start {
    fn name(&self) -> &'static str {
        containers::START
    }

    fn title(&self) -> &'static str {
        "Start button"
    }

    fn description(&self) -> &'static str {
        "The Start button, placed in a cell of its own."
    }

    fn state(&mut self) -> Option<WidgetState> {
        Some(widget::start_state())
    }

    fn start(&mut self) -> Option<StartView> {
        Some(crate::start_view(&crate::current_config().start))
    }

    fn click(&mut self) -> Option<Action> {
        Some(Action::Start)
    }
}

static WEATHER_OPTIONS: [OptionSpec; 3] = [
    OptionSpec {
        path: "weather.place",
        kind: Kind::Text,
        description: "Place, such as Paris, France (empty: found by IP address)",
        default: "",
    },
    OptionSpec {
        path: "weather.units",
        kind: Kind::Choice(&["celsius", "fahrenheit"]),
        description: "Units",
        default: "celsius",
    },
    OptionSpec {
        path: "weather.token",
        kind: Kind::Text,
        description: "ipinfo.io token (may be empty)",
        default: "",
    },
];

struct Weather;

impl Widget for Weather {
    fn name(&self) -> &'static str {
        "weather"
    }

    fn title(&self) -> &'static str {
        "Weather"
    }

    fn description(&self) -> &'static str {
        "The weather now and, where there is room, the next hours."
    }

    fn options(&self) -> &'static [OptionSpec] {
        &WEATHER_OPTIONS
    }

    fn status(&self) -> Option<String> {
        let place = crate::weather::last().place;
        let place = place.map_or_else(String::new, |place| format!("Reading for {place}.\n"));
        Some(format!(
            "{place}Open-Meteo.com (CC BY 4.0), location by ipinfo.io or GeoJS.io."
        ))
    }

    fn state(&mut self) -> Option<WidgetState> {
        let config = crate::current_config().weather;
        let view = crate::weather::current(weather::Wanted {
            place: config.place.trim().to_string(),
            units: config.units,
            token: config.token.trim().to_string(),
        });
        // Whole minutes, so that the widget is drawn again only once a minute.
        let state = weather::weather_state(&view, crate::weather::now() / 60 * 60);
        Some(state)
    }
}

struct Hardware;

impl Widget for Hardware {
    fn name(&self) -> &'static str {
        "hardware"
    }

    fn title(&self) -> &'static str {
        "Hardware"
    }

    fn description(&self) -> &'static str {
        "Temperatures and fan speeds of an ASUS laptop. Click to pick a performance mode."
    }

    fn state(&mut self) -> Option<WidgetState> {
        hardware::hardware_state(&crate::hardware::current())
    }

    fn click(&mut self) -> Option<Action> {
        let reading = crate::hardware::current();
        reading.mode_device?;
        Some(Action::PerformanceMode(reading.mode()))
    }
}

/// The widget of an empty container cell.
struct Empty;

impl Widget for Empty {
    fn name(&self) -> &'static str {
        ""
    }

    fn title(&self) -> &'static str {
        ""
    }

    fn description(&self) -> &'static str {
        ""
    }

    fn state(&mut self) -> Option<WidgetState> {
        None
    }
}

pub fn create(name: &str) -> Option<Box<dyn Widget>> {
    match name {
        containers::CLOCK => Some(Box::new(Clock)),
        containers::START => Some(Box::new(Start)),
        containers::TRAY => Some(Box::new(PartOfBar(containers::TRAY))),
        containers::TASKS => Some(Box::new(PartOfBar(containers::TASKS))),
        "battery" => Some(Box::new(Battery)),
        "volume" => Some(Box::new(Volume::default())),
        "network" => Some(Box::new(Network::default())),
        "language" => Some(Box::new(Language)),
        "vpn" => Some(Box::new(Vpn::default())),
        "exit-flag" => Some(Box::new(ExitFlag::default())),
        "media" => Some(Box::new(Media::default())),
        "memory" => Some(Box::new(Memory::default())),
        "ai-usage" => Some(Box::new(AiUsage::default())),
        "weather" => Some(Box::new(Weather)),
        "hardware" => Some(Box::new(Hardware)),
        _ => crate::plugins::create(name),
    }
}

/// A widget's state with its bitmaps: the glyph, and the label as a bitmap for the tray cell.
struct Shown {
    state: WidgetState,
    symbol: Option<Arc<Icon>>,
    label: Option<Arc<Icon>>,
    /// Width of the label on the bar in pixels at 100% scale; zero without a label.
    label_width: f32,
    /// The id of the widget's own picture, when that is the symbol.
    picture: Option<u64>,
    hover: Option<Arc<Icon>>,
    start: Option<StartView>,
    panel: Option<PanelView>,
    expanded: Option<Expanded>,
}

fn bitmap(icon: &widgeticon::WidgetIcon) -> Arc<Icon> {
    let bitmap = widgeticon::render(icon);
    Arc::new(Icon {
        id: crate::next_icon_id(),
        width: bitmap.width,
        height: bitmap.height,
        bgra: bitmap.bgra,
    })
}

struct Cell {
    widget: Box<dyn Widget>,
    place: WidgetPlace,
    shown: Option<Shown>,
}

thread_local! {
    static CELLS: RefCell<Vec<Cell>> = const { RefCell::new(Vec::new()) };
    /// The row, cell count and bar of each container slot; empty without containers.
    static SLOTS: RefCell<Vec<(usize, usize, Option<usize>)>> = const { RefCell::new(Vec::new()) };
    /// The plugin instance told that the pointer is on it.
    static HOVERED: RefCell<Option<std::rc::Rc<jtb_win::plugin::Instance>>> =
        const { RefCell::new(None) };
    static OUTLINED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static EDITING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether the clock and the Start button are among the widgets, so that bars leave out
    /// their own.
    static CLOCK_PLACED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static START_PLACED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TRAY_REMOVED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The slots that preview what a drag would place.
    static TARGETS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn draw(font: &str, text: &str, em: u32, tint: [u8; 3], center_on: &str) -> Option<Arc<Icon>> {
    if text.is_empty() {
        return None;
    }
    let bgra = glyph::render(font, text, BITMAP_SIZE, em, tint, center_on)?;
    Some(Arc::new(Icon {
        id: crate::next_icon_id(),
        width: BITMAP_SIZE,
        height: BITMAP_SIZE,
        bgra,
    }))
}

/// The glyph whose ink a symbol is centered on: the partial signal glyphs share the place of the
/// full one, so that the bars grow in place.
fn centering_glyph(symbol: &str) -> &str {
    const PARTIAL_WIFI: [&str; 3] = ["\u{E872}", "\u{E873}", "\u{E874}"];
    if PARTIAL_WIFI.contains(&symbol) {
        "\u{E701}"
    } else {
        symbol
    }
}

fn show(
    state: WidgetState,
    picture: Option<Arc<Icon>>,
    hover: Option<Arc<Icon>>,
    start: Option<StartView>,
) -> Shown {
    let symbol = match &state.icon {
        Some(icon) => Some(bitmap(icon)),
        None => draw(
            SYMBOL_FONT,
            &state.symbol,
            BITMAP_SIZE,
            state.tint.unwrap_or(WHITE),
            centering_glyph(&state.symbol),
        ),
    };
    let lines = state.clock.iter().flat_map(|face| &face.lines);
    let label_width = [&state.label, &state.detail]
        .into_iter()
        .chain(lines.map(|line| &line.text))
        .filter(|text| !text.is_empty())
        .map(|text| glyph::text_width(BAR_FONT, text, BAR_FONT_PX) as f32)
        .fold(0.0, f32::max);
    Shown {
        picture: picture.as_ref().map(|icon| icon.id),
        symbol: picture.or(symbol),
        hover,
        label: draw(
            TEXT_FONT,
            &state.label,
            BITMAP_SIZE * 3 / 4,
            WHITE,
            &state.label,
        ),
        label_width,
        start,
        panel: state.panel.clone().map(|face| PanelView {
            icons: hours(&face).iter().map(|hour| bitmap(&hour.icon)).collect(),
            face,
        }),
        expanded: None,
        state,
    }
}

/// Replaces the widgets with those in the config; unknown names are logged and skipped. With
/// containers, their cells are the bar's widgets and `config` gives only the tray ones.
pub fn rebuild(config: &[WidgetConfig], containers: &[Container], removed: &[String]) {
    let known = |name: &str| {
        let widget = create(name);
        if widget.is_none() {
            crate::log(&format!("widgets: unknown widget {name:?}"));
        }
        widget
    };
    let cell = |widget, place| Cell {
        widget,
        place,
        shown: None,
    };
    // A part taken off is as if placed: its fixed place stays empty.
    let gone = |part: &str| removed.iter().any(|p| p == part);
    let placed = |part: &str| containers::placed(config, containers, part) || gone(part);
    CLOCK_PLACED.set(placed(containers::CLOCK));
    START_PLACED.set(placed(containers::START));
    TRAY_REMOVED
        .set(gone(containers::TRAY) && !containers::placed(config, containers, containers::TRAY));
    let mut cells: Vec<Cell> = config
        .iter()
        .map(|entry| {
            // A notification area cell is too small for a part of the bar.
            let place = if containers::is_fixed_part(&entry.name) {
                WidgetPlace::Bar
            } else {
                entry.place
            };
            (entry, place)
        })
        .filter(|&(_, place)| containers.is_empty() || place == WidgetPlace::Tray)
        .filter_map(|(entry, place)| known(&entry.name).map(|widget| cell(widget, place)))
        .collect();
    let mut slots = Vec::new();
    for (row, container) in containers.iter().enumerate() {
        for name in container.slots() {
            let widget = name.and_then(known).unwrap_or_else(|| Box::new(Empty));
            cells.push(cell(widget, WidgetPlace::Bar));
            slots.push((row, container.cells, container.bar));
        }
    }
    SLOTS.set(slots);
    CELLS.set(cells);
    refresh();
}

pub fn clock_placed() -> bool {
    CLOCK_PLACED.get()
}

pub fn tray_removed() -> bool {
    TRAY_REMOVED.get()
}

pub fn start_placed() -> bool {
    START_PLACED.get()
}

/// The bar the row holding the notification area is on; `tray` is that of rows without one.
pub fn tray_row_bar(tray: usize) -> Option<usize> {
    CELLS.with_borrow(|cells| {
        SLOTS.with_borrow(|slots| {
            cells
                .iter()
                .filter(|c| c.place == WidgetPlace::Bar)
                .zip(slots)
                .find(|(cell, _)| cell.widget.name() == containers::TRAY)
                .map(|(_, slot)| slot.2.unwrap_or(tray))
        })
    })
}

/// The bars the task list widget was put on; none while the bars keep their own lists.
pub fn task_bars(tray: usize) -> Vec<usize> {
    CELLS.with_borrow(|cells| {
        SLOTS.with_borrow(|slots| {
            let mut bars = cells
                .iter()
                .filter(|c| c.place == WidgetPlace::Bar)
                .enumerate()
                .filter(|(_, cell)| cell.widget.name() == containers::TASKS)
                .map(|(i, _)| slots.get(i).and_then(|slot| slot.2).unwrap_or(tray))
                .collect::<Vec<_>>();
            bars.dedup();
            bars
        })
    })
}

/// How many widgets the notification area shows.
pub fn in_tray() -> usize {
    CELLS.with_borrow(|cells| {
        cells
            .iter()
            .filter(|c| c.place == WidgetPlace::Tray && c.shown.is_some())
            .count()
    })
}

/// The slots of the rows on bar `index`; `tray` is the bar rows without one are on. A row whose
/// widgets all have nothing to show is left out unless widgets are being arranged.
pub fn bar_slots(index: usize, tray: usize) -> Vec<usize> {
    let arranging = EDITING.get() || OUTLINED.get();
    CELLS.with_borrow(|cells| {
        SLOTS.with_borrow(|slots| {
            let cells: Vec<&Cell> = cells
                .iter()
                .filter(|c| c.place == WidgetPlace::Bar)
                .collect();
            let idle = |row: usize| {
                let mut widgets = cells
                    .iter()
                    .zip(slots)
                    .filter(|(cell, slot)| slot.0 == row && !cell.widget.name().is_empty())
                    .peekable();
                widgets.peek().is_some() && widgets.all(|(cell, _)| cell.shown.is_none())
            };
            (0..slots.len())
                .filter(|&i| slots[i].2.unwrap_or(tray) == index)
                .filter(|&i| arranging || !idle(slots[i].0))
                .collect()
        })
    })
}

pub fn has_slots() -> bool {
    SLOTS.with_borrow(|slots| !slots.is_empty())
}

/// How many widgets are on the bars themselves.
pub fn on_bars() -> usize {
    CELLS.with_borrow(|cells| {
        cells
            .iter()
            .filter(|c| c.place == WidgetPlace::Bar)
            .filter(|c| has_slots() || c.shown.is_some())
            .count()
    })
}

pub fn editing() -> bool {
    EDITING.get()
}

pub fn set_editing(on: bool) {
    EDITING.set(on);
}

/// Marks the slots of a previewed drop.
pub fn set_targets(slots: Vec<usize>) {
    TARGETS.set(slots);
}

/// Turns the cell outlines on or off; true when that changed something to repaint.
pub fn outline(on: bool) -> bool {
    let contained = SLOTS.with_borrow(|slots| !slots.is_empty());
    contained && OUTLINED.replace(on) != on
}

/// Reads every widget again; true when something on screen changed.
pub fn refresh() -> bool {
    refresh_where(|_| true)
}

/// Reads only the widgets that change fast (the input language); true when something changed.
pub fn refresh_quick() -> bool {
    refresh_where(|widget| widget.quick())
}

fn refresh_where(wanted: impl Fn(&dyn Widget) -> bool) -> bool {
    CELLS.with_borrow_mut(|cells| {
        let mut changed = false;
        for cell in cells {
            if !wanted(cell.widget.as_ref()) {
                continue;
            }
            let (mut state, mut picture) = (None, None);
            crate::timed(cell.widget.name(), || {
                state = cell.widget.state();
                picture = cell.widget.picture();
            });
            let same = match (&state, &cell.shown) {
                (Some(new), Some(old)) => {
                    *new == old.state && picture.as_ref().map(|icon| icon.id) == old.picture
                }
                (None, None) => true,
                _ => false,
            };
            if same {
                continue;
            }
            changed = true;
            let tooltip = cell.shown.as_ref().map(|s| s.state.tooltip.clone());
            let hover = cell.widget.hover_picture();
            let start = cell.widget.start();
            let expanded = cell.widget.expanded();
            cell.shown = state.map(|state| Shown {
                expanded,
                ..show(state, picture, hover, start)
            });
            // What plays is nobody's business in the log, and memory use changes all the time.
            if matches!(
                cell.widget.name(),
                "media" | "memory" | "ai-usage" | "weather" | "hardware"
            ) {
                continue;
            }
            // A plugin's tooltip may hold anything.
            if cell.widget.name().starts_with(jtb_core::plugin::PREFIX) {
                continue;
            }
            // A blink changes only the picture.
            if tooltip == cell.shown.as_ref().map(|s| s.state.tooltip.clone()) {
                continue;
            }
            crate::log(&format!(
                "widgets: {} now {:?}",
                cell.widget.name(),
                cell.shown.as_ref().map(|shown| &shown.state.tooltip)
            ));
        }
        changed
    })
}

/// The `at`th shown widget in the order of the cells: those in the notification area, then those
/// on the bar.
fn nth_shown(cells: &mut [Cell], at: usize) -> Option<&mut Cell> {
    let mut order = Vec::new();
    for place in [WidgetPlace::Tray, WidgetPlace::Bar] {
        for (i, cell) in cells.iter().enumerate() {
            let slot = place == WidgetPlace::Bar && SLOTS.with_borrow(|s| !s.is_empty());
            if cell.place == place && (slot || cell.shown.is_some()) {
                order.push(i);
            }
        }
    }
    let index = *order.get(at)?;
    cells.get_mut(index)
}

/// The skies of the current weather pictures of the `at`th shown widget.
pub fn animation(at: usize) -> Vec<(widgeticon::Sky, bool)> {
    if EDITING.get() || OUTLINED.get() {
        return Vec::new();
    }
    CELLS.with_borrow_mut(|cells| {
        let Some(shown) = nth_shown(cells, at).and_then(|cell| cell.shown.as_ref()) else {
            return Vec::new();
        };
        let hours = shown.state.panel.iter().flat_map(hours);
        let mut skies = Vec::new();
        for sky in shown
            .state
            .icon
            .into_iter()
            .chain(hours.map(|hour| hour.icon))
            .filter_map(moving)
        {
            if !skies.contains(&sky) {
                skies.push(sky);
            }
        }
        skies
    })
}

fn moving(icon: widgeticon::WidgetIcon) -> Option<(widgeticon::Sky, bool)> {
    match icon {
        widgeticon::WidgetIcon::Weather {
            sky,
            night,
            stale: false,
        } => Some((sky, night)),
        _ => None,
    }
}

fn frame(icon: widgeticon::WidgetIcon) -> Option<Arc<Icon>> {
    moving(icon).and_then(|(sky, night)| crate::animate::frame(sky, night))
}

/// The hours of a weather panel, which have pictures; other panels have none.
fn hours(panel: &widget::Panel) -> &[weather::PanelHour] {
    match panel {
        widget::Panel::Weather(face) => &face.hours,
        widget::Panel::Meters(_) => &[],
    }
}

/// The panel with its hours' pictures on their current frames.
fn moving_panel(mut panel: PanelView) -> PanelView {
    for (hour, picture) in hours(&panel.face).iter().zip(&mut panel.icons) {
        if let Some(next) = frame(hour.icon) {
            *picture = next;
        }
    }
    panel
}

/// The icons of the widgets shown in the notification area: the glyph, or the text when the widget
/// has no glyph.
pub fn tray_icons() -> Vec<Arc<Icon>> {
    CELLS.with_borrow_mut(|cells| {
        let mut icons = Vec::new();
        for cell in cells.iter().filter(|c| c.place == WidgetPlace::Tray) {
            if let Some(shown) = &cell.shown {
                // The cell is square, so an icon of another shape gives way to the label.
                let square = shown.symbol.as_ref().filter(|s| s.width == s.height);
                if let Some(icon) = square.or(shown.label.as_ref()) {
                    icons.push(Arc::clone(icon));
                }
            }
        }
        icons
    })
}

/// The widgets bar `bar` shows in the cells `shown` (slots, or places in the flat list);
/// `hovered` is the index among them.
pub fn bar_views(bar: usize, shown: &[usize], hovered: Option<usize>) -> Vec<WidgetView> {
    let config = crate::current_config();
    let slots = SLOTS.with_borrow(Vec::clone);
    let outlined = OUTLINED.get() || EDITING.get();
    CELLS.with_borrow(|cells| {
        cells
            .iter()
            .filter(|c| c.place == WidgetPlace::Bar)
            .filter(|c| !slots.is_empty() || c.shown.is_some())
            .enumerate()
            .filter(|(slot, _)| shown.contains(slot))
            .enumerate()
            .map(|(at, (slot, cell))| {
                let row = slots.get(slot).map(|&(row, cells, _)| (row, cells));
                let hovered = hovered == Some(at);
                let target = TARGETS.with_borrow(|t| t.contains(&slot));
                let mut drawn = match &cell.shown {
                    Some(shown) => view(shown, row, outlined, target, hovered),
                    None => empty_view(row, outlined, target, hovered),
                };
                let name = cell.widget.name();
                let closed = match name {
                    "memory" => !config.memory.expanded.on(bar),
                    "ai-usage" => !config.ai_usage.expanded.on(bar),
                    "weather" => config.weather.collapsed.on(bar),
                    _ => false,
                };
                if closed {
                    drawn.panel = None;
                }
                if name == "media" && !config.media.big_cover.on(bar) {
                    drawn.cover = None;
                }
                drawn.part = match name {
                    containers::TRAY => Some(Part::Tray),
                    containers::TASKS => Some(Part::Tasks),
                    _ => None,
                };
                drawn
            })
            .collect()
    })
}

/// What the bar draws for a widget showing `shown`.
fn view(
    shown: &Shown,
    row: Option<(usize, usize)>,
    outlined: bool,
    target: bool,
    hovered: bool,
) -> WidgetView {
    WidgetView {
        part: None,
        symbol: match &shown.hover {
            Some(hover) if hovered && !outlined => Some(Arc::clone(hover)),
            _ => shown
                .state
                .icon
                .filter(|_| hovered && !outlined)
                .and_then(frame)
                .or_else(|| shown.symbol.clone()),
        },
        label: shown.state.label.clone(),
        detail: shown.state.detail.clone(),
        row,
        outlined,
        target,
        sizes: {
            let mut sizes = widget::sizes(&shown.state, shown.label_width);
            if let Some(start) = &shown.start {
                let size = start.size;
                sizes = widget::WidgetSizes {
                    side: size,
                    stacked: size,
                    compact: size,
                };
            }
            if shown.picture.is_some() {
                sizes.side += widget::COVER - widget::ICON;
            }
            sizes
        },
        icon_size: match shown.picture {
            Some(_) => widget::COVER,
            None => shown.state.icon_size(),
        },
        icon_aspect: shown.state.icon_aspect(),
        label_on_icon: shown.state.label_on_icon(),
        // Only the weather widget tints a widget with a drawn icon.
        warn: shown.state.icon.is_some() && shown.state.tint.is_some(),
        listed: shown.state.listed(),
        hovered,
        clock: shown.state.clock.clone(),
        start: shown.start.clone(),
        panel: match shown.panel.clone() {
            Some(panel) if hovered && !outlined => Some(moving_panel(panel)),
            panel => panel,
        },
        // Arranged as a row, so that the cells stay in their places.
        cover: shown
            .expanded
            .as_ref()
            .filter(|_| !outlined)
            .map(|big| BigCover {
                art: if hovered {
                    Some(Arc::clone(&big.hover))
                } else {
                    big.picture.clone()
                },
            }),
    }
}

/// An empty cell, which lights up only as the target of a drag.
pub fn empty_view(
    row: Option<(usize, usize)>,
    outlined: bool,
    target: bool,
    hovered: bool,
) -> WidgetView {
    WidgetView {
        part: None,
        symbol: None,
        label: String::new(),
        detail: String::new(),
        row,
        outlined,
        target,
        sizes: widget::WidgetSizes {
            side: 0.0,
            stacked: 0.0,
            compact: 0.0,
        },
        icon_size: widget::ICON,
        icon_aspect: 1.0,
        label_on_icon: false,
        warn: false,
        listed: false,
        hovered: hovered && outlined,
        clock: None,
        start: None,
        panel: None,
        cover: None,
    }
}

/// A cover for the preview of the player.
fn sample_cover() -> Arc<Icon> {
    let side = media::ART;
    let bgra = (0..side * side)
        .flat_map(|i| {
            let (x, y) = (i % side * 255 / side, i / side * 255 / side);
            [200, y as u8 / 2 + 40, x as u8, 255]
        })
        .collect();
    square(side, bgra)
}

/// Made-up weather with five hours ahead.
fn sample_weather() -> WidgetState {
    const NOW: u64 = 1_900_000_000;
    let hours = (1..=5)
        .map(|i| weather::Hour {
            at: NOW + i * 3600,
            temperature: 18.0 + i as f64,
            code: if i < 3 { 1 } else { 61 },
            day: true,
        })
        .collect();
    let reading = weather::Reading {
        temperature: 18.0,
        feels_like: 17.0,
        wind: 9.0,
        high: 22.0,
        low: 11.0,
        code: 2,
        day: true,
        utc_offset: 0,
        hours,
    };
    let view = weather::View {
        place: Some("Sampleton".into()),
        reading: Some((reading, weather::Units::Celsius, NOW)),
        problem: None,
        source: None,
        elsewhere: None,
    };
    weather::weather_state(&view, NOW)
}

/// The widget `name` as a bar shows it, with made-up readings.
pub fn sample(name: &str) -> Option<WidgetView> {
    let state = match name {
        "ai-usage" => WidgetState {
            panel: None,
            ..usage::usage_state(
                "claude 5h 42 1009000 1000000\nclaude 7d 63 1300000 1000000\n\
                 agy 5h 15 1012000 1000000\nagy 7d 30 1200000 1000000\n",
                1_000_000,
                None,
            )
        },
        "battery" => widget::battery_state(72, widget::Power::Charging),
        containers::CLOCK => widget::clock_state(
            &crate::clock_format(),
            &jtb_core::clock::Time {
                year: 2030,
                month: 5,
                day: 17,
                weekday: 5,
                hour: 10,
                minute: 24,
                ..Default::default()
            },
        ),
        "exit-flag" => widget::exit_state(
            Some(&jtb_core::exitip::Exit {
                ip: "203.0.113.7".into(),
                country: *b"se",
            }),
            false,
        ),
        "hardware" => hardware::hardware_state(&hardware::Reading {
            cpu_temp: Some(58),
            gpu_temp: Some(47),
            cpu_rpm: Some(2400),
            gpu_rpm: Some(2100),
            mode_device: Some(hardware::ModeDevice::Rog),
            chosen: Some(hardware::Chosen {
                mode: Mode::Balanced,
                ghelper: None,
                on_battery: false,
            }),
            ghelper: None,
        })?,
        "language" => widget::language_state("en"),
        "media" => widget::media_state("Sample Song", "Example Band", false),
        "memory" => WidgetState {
            panel: None,
            ..widget::memory_state((9 << 30, 16 << 30), Some((3 << 30, 8 << 30)))
        },
        "network" => widget::network_state(&widget::Network::Wifi {
            name: "Home".into(),
            quality: 100,
        }),
        containers::START => widget::start_state(),
        containers::TRAY | containers::TASKS => {
            let mut state = widget::start_state();
            state.label = create(name)?.title().into();
            state
        }
        "volume" => widget::volume_state(60, false),
        "vpn" => widget::vpn_state(Some(("tap", true)), Some("Office VPN"), "Home"),
        "weather" => sample_weather(),
        _ => {
            let mut state = widget::start_state();
            state.label = create(name)?.title().into();
            state
        }
    };
    let picture = (name == "media").then(sample_cover);
    let start =
        (name == containers::START).then(|| crate::start_view(&crate::current_config().start));
    let shown = show(state, picture, None, start);
    Some(view(&shown, Some((0, 1)), false, false, false))
}

/// The name of the `at`th shown widget (tray ones first, then bar ones).
pub fn name(at: usize) -> Option<&'static str> {
    CELLS.with_borrow_mut(|cells| nth_shown(cells, at).map(|cell| cell.widget.name()))
}

/// The tooltip of the `at`th shown widget (tray ones first, then bar ones).
pub fn tooltip(at: usize) -> Option<String> {
    CELLS.with_borrow_mut(|cells| {
        let cell = nth_shown(cells, at)?;
        let shown = cell.shown.as_ref()?.state.tooltip.clone();
        Some(cell.widget.tooltip().unwrap_or(shown)).filter(|tip| !tip.is_empty())
    })
}

/// A turn of the mouse wheel over the `at`th shown widget, in notches, away from the user
/// being positive.
pub fn wheel(at: usize, notches: f32) {
    if !editing() && input(at, Input::Wheel(notches)) {
        return;
    }
    /// What Windows' own volume keys step by.
    const STEP: f32 = 0.02;
    let of = CELLS.with_borrow_mut(|cells| nth_shown(cells, at).and_then(|c| c.widget.wheel()));
    if let Some(of) = of {
        let _ = mixer().send((of, notches * STEP));
    }
}

/// Changes volumes on a thread of its own: listing the programs with sound takes long enough to
/// stall the bar's animations.
fn mixer() -> &'static Sender<(VolumeOf, f32)> {
    static MIXER: OnceLock<Sender<(VolumeOf, f32)>> = OnceLock::new();
    MIXER.get_or_init(|| {
        let (send, receive) = channel::<(VolumeOf, f32)>();
        std::thread::spawn(move || {
            while let Ok((of, mut by)) = receive.recv() {
                let mut next = None;
                // Turns that piled up meanwhile are made in one.
                for (other, more) in receive.try_iter() {
                    if other == of {
                        by += more;
                    } else {
                        next = Some((other, more));
                        break;
                    }
                }
                turn(&of, by);
                if let Some((of, by)) = next {
                    turn(&of, by);
                }
            }
        });
        send
    })
}

fn turn(of: &VolumeOf, by: f32) {
    let turned = match of {
        VolumeOf::Speakers => system::change_volume(by),
        VolumeOf::App(app) => system::change_app_volume(by, |name| {
            // A packaged app is matched by its whole id, others by their executable.
            name == app || jtb_core::media::plays_for(app, name)
        })
        .map(|(turned, heard)| {
            if turned == 0 {
                crate::log(&format!(
                    "widgets: no sound of player {app:?} among {heard:?}"
                ));
            }
        }),
    };
    if let Err(e) = turned {
        crate::log(&format!("widgets: volume not changed: {e}"));
    }
}

/// A left click on the `at`th shown widget.
pub fn click(at: usize) {
    // An action can pump messages, which re-enter `refresh`, so the borrow must be over.
    let action =
        CELLS.with_borrow_mut(|cells| nth_shown(cells, at).and_then(|cell| cell.widget.click()));
    perform(action);
}

/// Hands `input` to the `at`th shown widget; false when it does not take it.
pub fn input(at: usize, input: Input) -> bool {
    let action = CELLS
        .with_borrow_mut(|cells| nth_shown(cells, at).and_then(|cell| cell.widget.input(input)));
    let taken = action.is_some();
    perform(action);
    taken
}

/// Follows the pointer: `at` is the shown widget it is on.
pub fn hover(at: Option<usize>) {
    let next = at.filter(|_| !editing()).and_then(|at| {
        let action = CELLS.with_borrow_mut(|cells| {
            nth_shown(cells, at).and_then(|cell| cell.widget.input(Input::Hover(true)))
        });
        match action {
            Some(Action::Plugin(instance, _)) => Some(instance),
            _ => None,
        }
    });
    let same = HOVERED.with_borrow(|was| {
        was.as_ref().map(std::rc::Rc::as_ptr) == next.as_ref().map(std::rc::Rc::as_ptr)
    });
    if same {
        return;
    }
    if let Some(was) = HOVERED.replace(next.clone()) {
        perform(Some(Action::Plugin(was, Input::Hover(false))));
    }
    if let Some(now) = next {
        perform(Some(Action::Plugin(now, Input::Hover(true))));
    }
}

fn perform(action: Option<Action>) {
    match action {
        Some(Action::QuickSettings) => {
            let dismissed = jtb_win::flyout::just_dismissed();
            crate::log(&format!(
                "flyout: click, {}, skipping Win+A: {dismissed}",
                jtb_win::flyout::describe()
            ));
            if dismissed {
                return;
            }
            if jtb_win::flyout::is_open() {
                // The click outside the flyout already dismisses it; Win+A would reopen it.
                jtb_win::flyout::leave_alone();
                return;
            }
            if let Some(anchor) = crate::bar::flyout_anchor() {
                jtb_win::flyout::expect(anchor);
            }
            system::open_quick_settings();
        }
        Some(Action::LanguageMenu) => {
            if let Some(anchor) = crate::bar::flyout_anchor() {
                crate::log(&jtb_win::langmenu::show(&anchor));
            }
        }
        Some(Action::Vpn) => open_vpn(),
        Some(Action::PerformanceMode(current)) => mode_menu(current),
        Some(Action::Start) => crate::open_start(),
        Some(Action::Plugin(instance, input)) => {
            instance.send(input);
            // What the plugin changed shows at once, not at the next poll.
            if refresh_where(|w| w.name().starts_with(jtb_core::plugin::PREFIX)) {
                crate::bar::invalidate_all();
            }
        }
        Some(Action::Calendar) => {
            if let Some(anchor) = crate::bar::flyout_anchor() {
                crate::calendar::toggle(&anchor);
            }
        }
        None => {}
    }
}
