//! Reads the ASUS sensors on a thread of its own, while a widget asks for them, and selects a
//! performance mode when the user picks one.
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use jtb_core::hardware::{self, Chosen, Mode, ModeDevice, Reading};
use jtb_core::widget::Power;
use jtb_win::atkacpi::Driver;
use jtb_win::{gputemp, system};

const POLL: Duration = Duration::from_secs(2);
const CHECK: Duration = Duration::from_millis(500);
/// No widget asked for this long: stop reading.
const UNWANTED: Duration = Duration::from_secs(5);
/// A pause this long (sleep, or no widget) may have seen another program set the mode.
const FORGET: Duration = Duration::from_secs(30);

struct Shared {
    wanted: Option<Instant>,
    reading: Reading,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static THREAD: OnceLock<Sender<Mode>> = OnceLock::new();

fn shared<T>(with: impl FnOnce(&mut Shared) -> T) -> T {
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    with(shared.get_or_insert_with(|| Shared {
        wanted: None,
        reading: Reading::default(),
    }))
}

fn thread() -> &'static Sender<Mode> {
    THREAD.get_or_init(|| {
        let (send, receive) = channel::<Mode>();
        std::thread::spawn(move || {
            let mut reader = Reader::default();
            let mut polled: Option<Instant> = None;
            loop {
                match receive.recv_timeout(CHECK) {
                    Ok(mode) => reader.select(mode),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if !shared(|s| s.wanted.is_some_and(|at| at.elapsed() < UNWANTED)) {
                    shared(|s| s.reading = Reading::default());
                    polled = None;
                    continue;
                }
                if polled.is_none_or(|at| at.elapsed() >= POLL) {
                    polled = Some(Instant::now());
                    reader.poll();
                }
            }
        });
        send
    })
}

/// The last reading; empty before the first one and without the driver.
pub fn current() -> Reading {
    thread();
    shared(|s| {
        s.wanted = Some(Instant::now());
        s.reading.clone()
    })
}

/// Selects `mode`; only for a choice the user just made.
pub fn select(mode: Mode) {
    let _ = thread().send(mode);
}

#[derive(Default)]
struct Reader {
    driver: Option<Driver>,
    missing_logged: bool,
    /// The first answer of the display driver is logged, to tell why a GPU shows no temperature.
    gpu_logged: bool,
    chosen: Option<Chosen>,
    /// Wall clock, which unlike a monotonic one surely counts the time asleep.
    last: Option<SystemTime>,
}

impl Reader {
    fn open(&mut self) {
        if self.driver.is_none() {
            match Driver::open() {
                Ok(driver) => self.driver = Some(driver),
                Err(e) if !self.missing_logged => {
                    crate::log(&format!("widgets: the ASUS driver cannot be opened: {e}"));
                    self.missing_logged = true;
                }
                Err(_) => {}
            }
        }
    }

    fn driver_gpu_temp(&mut self) -> Option<u8> {
        let answer = gputemp::deci_celsius();
        if !std::mem::replace(&mut self.gpu_logged, true) {
            crate::log(&format!(
                "widgets: no ASUS GPU temperature, the display driver says {answer:?} tenths C"
            ));
        }
        hardware::driver_temperature(answer.ok()?)
    }

    fn poll(&mut self) {
        let now = SystemTime::now();
        let gap = self
            .last
            .replace(now)
            .is_some_and(|at| now.duration_since(at).unwrap_or(FORGET) >= FORGET);
        if gap {
            self.chosen = None;
        }
        self.open();
        if self.driver.is_none() {
            shared(|s| s.reading = Reading::default());
            return;
        }
        let asus_gpu = self
            .driver
            .as_ref()
            .and_then(|d| hardware::temperature(&d.read(hardware::GPU_TEMP)));
        let gpu_temp = asus_gpu.or_else(|| self.driver_gpu_temp());
        let Some(driver) = &self.driver else {
            return;
        };
        let mut reading = Reading {
            cpu_temp: hardware::temperature(&driver.read(hardware::CPU_TEMP)),
            gpu_temp,
            cpu_rpm: hardware::fan_rpm(&driver.read(hardware::CPU_FAN)),
            gpu_rpm: hardware::fan_rpm(&driver.read(hardware::GPU_FAN)),
            mode_device: mode_device(driver),
            chosen: None,
            ghelper: ghelper(),
        };
        self.chosen = self
            .chosen
            .filter(|c| c.holds(reading.ghelper.as_ref(), on_battery()));
        reading.chosen = self.chosen;
        shared(|s| s.reading = reading);
    }

    fn select(&mut self, mode: Mode) {
        self.open();
        let Some(driver) = &self.driver else {
            return;
        };
        let Some(device) = mode_device(driver) else {
            crate::log("widgets: no performance mode device, nothing written");
            return;
        };
        if let Err(e) = driver.select_mode(device, mode) {
            crate::log(&format!("widgets: {} mode not set: {e}", mode.name()));
            return;
        }
        crate::log(&format!("widgets: {} mode set on {device:?}", mode.name()));
        let chosen = Chosen {
            mode,
            ghelper: ghelper().map(|g| g.number),
            on_battery: on_battery(),
        };
        self.chosen = Some(chosen);
        shared(|s| s.reading.chosen = Some(chosen));
    }
}

fn mode_device(driver: &Driver) -> Option<ModeDevice> {
    ModeDevice::ALL
        .into_iter()
        .find(|device| hardware::status(&driver.read(device.id())).is_some())
}

fn ghelper() -> Option<hardware::GHelperMode> {
    let path = std::path::Path::new(&std::env::var_os("APPDATA")?).join(r"GHelper\config.json");
    hardware::ghelper_mode(&std::fs::read_to_string(path).ok()?)
}

fn on_battery() -> bool {
    system::battery().is_some_and(|(_, power)| power == Power::Battery)
}
