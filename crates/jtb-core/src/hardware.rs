//! The ASUS ACPI driver (`\\.\ATKACPI`) as data: requests, replies and what the hardware widget
//! shows. The interface was learned from G-Helper and the Linux `asus-wmi` driver.
use serde_json::Value;

use crate::widget::WidgetState;
use crate::widgeticon::WidgetIcon;

/// The one control code; every method goes through it.
pub const IOCTL: u32 = 0x0022_240C;
const DSTS: u32 = 0x5354_5344;
const DEVS: u32 = 0x5356_4544;

pub const CPU_TEMP: u32 = 0x0012_0094;
pub const GPU_TEMP: u32 = 0x0012_0097;
pub const CPU_FAN: u32 = 0x0011_0013;
pub const GPU_FAN: u32 = 0x0011_0014;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Silent,
    Balanced,
    Turbo,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Silent, Mode::Balanced, Mode::Turbo];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Silent => "Silent",
            Mode::Balanced => "Balanced",
            Mode::Turbo => "Turbo",
        }
    }

    /// The mode G-Helper numbers `value`.
    fn from_ghelper(value: i64) -> Option<Mode> {
        match value {
            0 => Some(Mode::Balanced),
            1 => Some(Mode::Turbo),
            2 => Some(Mode::Silent),
            _ => None,
        }
    }
}

/// Which of the two performance mode devices the machine has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeDevice {
    Rog,
    Vivobook,
}

impl ModeDevice {
    /// In the order they are looked for.
    pub const ALL: [ModeDevice; 2] = [ModeDevice::Rog, ModeDevice::Vivobook];

    pub fn id(self) -> u32 {
        match self {
            ModeDevice::Rog => 0x0012_0075,
            ModeDevice::Vivobook => 0x0011_0019,
        }
    }

    /// Vivobooks number Silent and Turbo the other way round.
    fn value(self, mode: Mode) -> u32 {
        match (self, mode) {
            (_, Mode::Balanced) => 0,
            (ModeDevice::Rog, Mode::Turbo) | (ModeDevice::Vivobook, Mode::Silent) => 1,
            (ModeDevice::Rog, Mode::Silent) | (ModeDevice::Vivobook, Mode::Turbo) => 2,
        }
    }
}

fn request(method: u32, device: u32, argument: u32) -> [u8; 16] {
    let mut bytes = [0; 16];
    for (to, word) in bytes
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([method, 8, device, argument])
    {
        *to = word.to_le_bytes();
    }
    bytes
}

/// Asks for the status of a device.
pub fn read_request(device: u32) -> [u8; 16] {
    request(DSTS, device, 0)
}

/// Selects a performance mode. This is the only request that changes anything.
pub fn mode_request(device: ModeDevice, mode: Mode) -> [u8; 16] {
    request(DEVS, device.id(), device.value(mode))
}

fn word(reply: &[u8]) -> Option<i32> {
    reply.first_chunk().copied().map(i32::from_le_bytes)
}

/// The value of a status reply; none when the machine does not have the device.
pub fn status(reply: &[u8]) -> Option<u16> {
    const PRESENT: i32 = 0x1_0000;
    // Negative is an error code such as 0xFFFFFFFE, which has the presence bit set too.
    let word = word(reply).filter(|&word| word > 0 && word & PRESENT != 0)?;
    Some((word & 0xFFFF) as u16)
}

/// Whether the reply to a mode request says it was taken.
pub fn accepted(reply: &[u8]) -> bool {
    word(reply) == Some(1)
}

/// Degrees Celsius; a sleeping GPU reports 0.
pub fn temperature(reply: &[u8]) -> Option<u8> {
    let value = status(reply)?;
    u8::try_from(value).ok().filter(|t| (1..125).contains(t))
}

/// The display driver's tenths of a degree, for a GPU the ASUS sensor does not cover.
pub fn driver_temperature(deci: u32) -> Option<u8> {
    u8::try_from(deci.div_ceil(10))
        .ok()
        .filter(|t| (1..125).contains(t))
}

/// Revolutions per minute; 0 is a stopped fan.
pub fn fan_rpm(reply: &[u8]) -> Option<u32> {
    status(reply)
        .filter(|&hundreds| hundreds <= 120)
        .map(|hundreds| u32::from(hundreds) * 100)
}

/// The mode in G-Helper's `config.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GHelperMode {
    /// Its number there; 3 and up are the user's own modes.
    pub number: i64,
    /// The standard mode it is or is built on.
    pub base: Option<Mode>,
    /// The name of a user's own mode.
    pub name: Option<String>,
}

pub fn ghelper_mode(config: &str) -> Option<GHelperMode> {
    let root: Value = serde_json::from_str(config).ok()?;
    let number = root.get("performance_mode")?.as_i64()?;
    let own = number > 2;
    let base = if own {
        root.get(format!("mode_base_{number}"))
            .and_then(Value::as_i64)
    } else {
        Some(number)
    };
    let name = root.get(format!("mode_name_{number}"));
    Some(GHelperMode {
        number,
        base: base.and_then(Mode::from_ghelper),
        name: name
            .and_then(Value::as_str)
            .filter(|_| own)
            .map(String::from),
    })
}

/// A mode selected from the widget, kept until something else is known to have set one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    pub mode: Mode,
    /// G-Helper's mode number at that time.
    pub ghelper: Option<i64>,
    pub on_battery: bool,
}

impl Chosen {
    /// G-Helper switching modes, or applying its own again on a power source change, ends it.
    pub fn holds(&self, ghelper: Option<&GHelperMode>, on_battery: bool) -> bool {
        self.ghelper == ghelper.map(|g| g.number) && self.on_battery == on_battery
    }
}

/// What was last read; every part may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    pub cpu_temp: Option<u8>,
    pub gpu_temp: Option<u8>,
    pub cpu_rpm: Option<u32>,
    pub gpu_rpm: Option<u32>,
    /// None when modes cannot be selected, and then none is shown.
    pub mode_device: Option<ModeDevice>,
    pub chosen: Option<Chosen>,
    pub ghelper: Option<GHelperMode>,
}

impl Reading {
    /// The mode selected from the widget, else G-Helper's; none when neither is known.
    pub fn mode(&self) -> Option<Mode> {
        self.mode_device?;
        match self.chosen {
            Some(chosen) => Some(chosen.mode),
            None => self.ghelper.as_ref()?.base,
        }
    }
}

fn line(name: &str, temp: Option<u8>, rpm: Option<u32>) -> String {
    let temp = temp.map(|t| format!("{t} C"));
    let rpm = rpm.map(|r| format!("{r} rpm"));
    let parts: Vec<String> = temp.into_iter().chain(rpm).collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("{name} {}", parts.join("  "))
    }
}

/// The narrow row's form of `line`: a side bar has no room for names and units.
fn short(temp: Option<u8>, rpm: Option<u32>) -> Option<String> {
    let temp = temp.map(|t| format!("{t}\u{b0}"));
    let rpm = rpm.map(|r| r.to_string());
    let parts: Vec<String> = temp.into_iter().chain(rpm).collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// A gauge for the mode with the CPU and GPU under each other; none when there is nothing to show.
pub fn hardware_state(reading: &Reading) -> Option<WidgetState> {
    let cpu = line("CPU", reading.cpu_temp, reading.cpu_rpm);
    let gpu = line("GPU", reading.gpu_temp, reading.gpu_rpm);
    let lines: Vec<String> = [cpu, gpu].into_iter().filter(|l| !l.is_empty()).collect();
    if lines.is_empty() && reading.mode_device.is_none() {
        return None;
    }
    let mode = reading.mode();
    let own = reading
        .ghelper
        .as_ref()
        .filter(|_| reading.chosen.is_none() && mode.is_some())
        .and_then(|g| g.name.as_deref());
    let title = reading.mode_device.map(|_| match (mode, own) {
        (Some(mode), Some(own)) => format!("Mode: {own} ({})", mode.name()),
        (Some(mode), None) => format!("Mode: {}", mode.name()),
        (None, _) => "Mode: not known".to_string(),
    });
    let tooltip: Vec<&str> = title.iter().chain(&lines).map(String::as_str).collect();
    let tooltip = tooltip.join("\n");
    let shorts = [
        short(reading.cpu_temp, reading.cpu_rpm),
        short(reading.gpu_temp, reading.gpu_rpm),
    ];
    // The dial stands for the mode only while there is no reading to show.
    let [has_cpu, has_gpu] = [shorts[0].is_some(), shorts[1].is_some()];
    let icon = if has_cpu || has_gpu {
        WidgetIcon::Chips {
            cpu: has_cpu,
            gpu: has_gpu,
        }
    } else {
        WidgetIcon::Gauge { mode }
    };
    let mut shorts = shorts.into_iter().flatten();
    Some(WidgetState {
        icon: Some(icon),
        symbol: String::new(),
        label: shorts.next().unwrap_or_default(),
        detail: shorts.next().unwrap_or_default(),
        tooltip,
        tint: None,
        clock: None,
        panel: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(word: u32) -> [u8; 16] {
        let mut reply = [0; 16];
        reply[..4].copy_from_slice(&word.to_le_bytes());
        reply
    }

    #[test]
    fn a_read_request_is_the_method_the_length_and_the_device() {
        assert_eq!(
            read_request(CPU_TEMP),
            [0x44, 0x53, 0x54, 0x53, 8, 0, 0, 0, 0x94, 0, 0x12, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn a_mode_request_writes_only_the_mode_device() {
        let sent = |device, mode| mode_request(device, mode);
        assert_eq!(
            sent(ModeDevice::Rog, Mode::Silent),
            [0x44, 0x45, 0x56, 0x53, 8, 0, 0, 0, 0x75, 0, 0x12, 0, 2, 0, 0, 0]
        );
        let values = |device| Mode::ALL.map(|mode| sent(device, mode)[12]);
        assert_eq!(values(ModeDevice::Rog), [2, 0, 1]);
        assert_eq!(values(ModeDevice::Vivobook), [1, 0, 2]);
        assert_eq!(
            sent(ModeDevice::Vivobook, Mode::Turbo)[8..12],
            [0x19, 0, 0x11, 0]
        );
    }

    #[test]
    fn only_a_present_device_has_a_value() {
        assert_eq!(status(&reply(0x1_0000)), Some(0));
        assert_eq!(status(&reply(0x3_0021)), Some(0x21));
        assert_eq!(status(&reply(0)), None);
        assert_eq!(status(&reply(0x36)), None);
        assert_eq!(status(&reply(0xFFFF_FFFE)), None);
        assert_eq!(status(&[0, 0, 1]), None);
    }

    #[test]
    fn implausible_readings_are_dropped() {
        assert_eq!(temperature(&reply(0x1_0036)), Some(54));
        assert_eq!(temperature(&reply(0x1_0000)), None);
        assert_eq!(temperature(&reply(0x1_007D)), None);
        assert_eq!(temperature(&reply(0x1_0136)), None);
        assert_eq!(fan_rpm(&reply(0x1_0018)), Some(2400));
        assert_eq!(fan_rpm(&reply(0x1_0000)), Some(0));
        assert_eq!(fan_rpm(&reply(0x1_0079)), None);
        assert_eq!(fan_rpm(&reply(0)), None);
    }

    #[test]
    fn a_driver_temperature_is_in_tenths_and_zero_is_none() {
        assert_eq!(driver_temperature(470), Some(47));
        assert_eq!(driver_temperature(0), None);
        assert_eq!(driver_temperature(1250), None);
    }

    #[test]
    fn only_one_means_the_mode_was_taken() {
        assert!(accepted(&reply(1)));
        assert!(!accepted(&reply(0)));
        assert!(!accepted(&reply(0xFFFF_FFFE)));
        assert!(!accepted(&[]));
    }

    #[test]
    fn the_mode_of_ghelper_is_its_base_for_an_own_mode() {
        let plain = ghelper_mode(r#"{"performance_mode": 2}"#).unwrap();
        assert_eq!((plain.base, plain.name), (Some(Mode::Silent), None));
        let own =
            ghelper_mode(r#"{"performance_mode": 3, "mode_base_3": 1, "mode_name_3": "Custom 1"}"#)
                .unwrap();
        assert_eq!(own.base, Some(Mode::Turbo));
        assert_eq!(own.name.as_deref(), Some("Custom 1"));
        assert_eq!(
            ghelper_mode(r#"{"performance_mode": 7}"#).unwrap().base,
            None
        );
        assert_eq!(ghelper_mode(r#"{"performance_mode": "1"}"#), None);
        assert_eq!(ghelper_mode("{"), None);
    }

    #[test]
    fn a_chosen_mode_ends_when_ghelper_switches_or_the_power_source_changes() {
        let ghelper = ghelper_mode(r#"{"performance_mode": 0}"#);
        let chosen = Chosen {
            mode: Mode::Turbo,
            ghelper: Some(0),
            on_battery: false,
        };
        assert!(chosen.holds(ghelper.as_ref(), false));
        assert!(!chosen.holds(ghelper.as_ref(), true));
        let switched = ghelper_mode(r#"{"performance_mode": 2}"#);
        assert!(!chosen.holds(switched.as_ref(), false));
        assert!(!chosen.holds(None, false));
    }

    #[test]
    fn the_widget_lists_cpu_and_gpu_and_names_the_mode() {
        let reading = Reading {
            cpu_temp: Some(54),
            cpu_rpm: Some(2400),
            gpu_rpm: Some(0),
            mode_device: Some(ModeDevice::Rog),
            ghelper: ghelper_mode(r#"{"performance_mode": 2}"#),
            ..Reading::default()
        };
        let state = hardware_state(&reading).unwrap();
        assert_eq!(state.label, "54\u{b0} 2400");
        assert_eq!(state.detail, "0");
        assert_eq!(state.tooltip, "Mode: Silent\nCPU 54 C  2400 rpm\nGPU 0 rpm");
        assert_eq!(
            state.icon,
            Some(WidgetIcon::Chips {
                cpu: true,
                gpu: true
            })
        );
    }

    #[test]
    fn nothing_is_shown_for_what_is_missing() {
        assert_eq!(hardware_state(&Reading::default()), None);
        let no_modes = Reading {
            gpu_temp: Some(40),
            ghelper: ghelper_mode(r#"{"performance_mode": 1}"#),
            ..Reading::default()
        };
        let state = hardware_state(&no_modes).unwrap();
        assert_eq!(
            (state.label.as_str(), state.detail.as_str()),
            ("40\u{b0}", "")
        );
        assert_eq!(state.tooltip, "GPU 40 C");
        assert_eq!(
            state.icon,
            Some(WidgetIcon::Chips {
                cpu: false,
                gpu: true
            })
        );
    }
}
