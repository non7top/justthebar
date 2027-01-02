//! Polls slow system and GPU counters on worker threads so the bar's UI thread never stalls.
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use jtb_core::widget::Network;
use jtb_win::{memory, system};

const VOLUME_POLL: Duration = Duration::from_millis(250);
const SYSTEM_CHECK: Duration = Duration::from_millis(500);
const SYSTEM_POLL: Duration = Duration::from_secs(1);
/// Stop polling once no widget has asked for a reading in this long.
const UNWANTED: Duration = Duration::from_secs(5);

struct Slot<T> {
    wanted: Option<Instant>,
    value: Option<T>,
}

impl<T> Slot<T> {
    const fn empty() -> Self {
        Self {
            wanted: None,
            value: None,
        }
    }

    fn is_wanted(&self) -> bool {
        self.wanted.is_some_and(|at| at.elapsed() < UNWANTED)
    }
}

fn ask<T: Clone>(slot: &Mutex<Slot<T>>, wake: impl FnOnce() -> &'static Sender<()>) -> Option<T> {
    let sender = wake();
    let (was_unwanted, value) = {
        let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
        let was_unwanted = !guard.is_wanted();
        guard.wanted = Some(Instant::now());
        (was_unwanted, guard.value.clone())
    };
    if was_unwanted {
        let _ = sender.send(());
    }
    value
}

fn wait_or_nudge(receive: &Receiver<()>, timeout: Duration) -> bool {
    match receive.recv_timeout(timeout) {
        Ok(()) => {
            while receive.try_recv().is_ok() {}
            true
        }
        Err(RecvTimeoutError::Timeout) => true,
        Err(RecvTimeoutError::Disconnected) => false,
    }
}

static VOLUME_SLOT: Mutex<Slot<Result<(u8, bool), String>>> = Mutex::new(Slot::empty());
static VOLUME_WAKE: OnceLock<Sender<()>> = OnceLock::new();

fn volume_worker() -> &'static Sender<()> {
    VOLUME_WAKE.get_or_init(|| {
        let (send, receive) = channel::<()>();
        std::thread::spawn(move || loop {
            if VOLUME_SLOT
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_wanted()
            {
                let res = system::volume();
                VOLUME_SLOT.lock().unwrap_or_else(|e| e.into_inner()).value = Some(res);
            }
            if !wait_or_nudge(&receive, VOLUME_POLL) {
                break;
            }
        });
        send
    })
}

/// Latest speaker `(percent, muted)` or error; `None` until the first background poll completes.
pub fn volume() -> Option<Result<(u8, bool), String>> {
    ask(&VOLUME_SLOT, volume_worker)
}

/// Triggers an immediate speaker volume poll after a user volume change.
pub fn refresh_volume() {
    if let Some(wake) = VOLUME_WAKE.get() {
        let _ = wake.send(());
    }
}

type MemoryReading = (Option<(u64, u64)>, Option<(u64, u64)>);

static MEMORY_SLOT: Mutex<Slot<MemoryReading>> = Mutex::new(Slot::empty());
static MEMORY_WAKE: OnceLock<Sender<()>> = OnceLock::new();

fn memory_worker() -> &'static Sender<()> {
    MEMORY_WAKE.get_or_init(|| {
        let (send, receive) = channel::<()>();
        std::thread::spawn(move || {
            // PDH query handles are owned solely by this thread for their lifetime.
            let mut video: Option<Result<memory::Video, String>> = None;
            let mut polled: Option<Instant> = None;
            loop {
                let wanted = MEMORY_SLOT
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .is_wanted();
                if !wanted {
                    polled = None;
                } else if polled.is_none_or(|at| at.elapsed() >= SYSTEM_POLL) {
                    polled = Some(Instant::now());
                    let ram = memory::ram();
                    let vram = ram.and_then(|_| {
                        let v = video.get_or_insert_with(|| {
                            memory::Video::new().inspect_err(|e| {
                                crate::log(&format!("widgets: video memory cannot be read: {e}"));
                            })
                        });
                        v.as_ref().ok().and_then(|v| v.read().ok())
                    });
                    MEMORY_SLOT.lock().unwrap_or_else(|e| e.into_inner()).value = Some((ram, vram));
                }
                if !wait_or_nudge(&receive, SYSTEM_CHECK) {
                    break;
                }
            }
        });
        send
    })
}

/// Latest `(ram, vram)` byte pairs; `None` until the first background poll completes.
pub fn memory() -> Option<MemoryReading> {
    ask(&MEMORY_SLOT, memory_worker)
}

type VpnReading = (Option<system::VpnAdapter>, String);

static NET_SLOT: Mutex<Slot<Network>> = Mutex::new(Slot::empty());
static VPN_SLOT: Mutex<Slot<VpnReading>> = Mutex::new(Slot::empty());
static NET_WAKE: OnceLock<Sender<()>> = OnceLock::new();

fn net_worker() -> &'static Sender<()> {
    NET_WAKE.get_or_init(|| {
        let (send, receive) = channel::<()>();
        std::thread::spawn(move || {
            let mut polled: Option<Instant> = None;
            let mut was_offline = false;
            loop {
                let need_net = NET_SLOT
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .is_wanted();
                let (need_vpn, first_vpn) = {
                    let g = VPN_SLOT.lock().unwrap_or_else(|e| e.into_inner());
                    (g.is_wanted(), g.value.is_none())
                };
                if !need_net && !need_vpn {
                    polled = None;
                } else if polled.is_none_or(|at| at.elapsed() >= SYSTEM_POLL)
                    || (need_vpn && first_vpn)
                {
                    polled = Some(Instant::now());
                    let network = system::network();
                    let offline = network == Network::Offline;
                    if need_net && offline && !was_offline {
                        crate::log(&format!(
                            "widgets: no connection found among {}",
                            system::network_report()
                        ));
                    }
                    was_offline = offline;
                    let vpn_reading = need_vpn.then(|| {
                        let local = system::wifi_name().unwrap_or_else(|| {
                            let name = match network {
                                Network::Wifi { .. } => "Wi-Fi",
                                Network::Ethernet => "Ethernet",
                                Network::Offline => "offline",
                            };
                            name.to_string()
                        });
                        (system::vpn(), local)
                    });
                    NET_SLOT.lock().unwrap_or_else(|e| e.into_inner()).value = Some(network);
                    if let Some(vpn_reading) = vpn_reading {
                        VPN_SLOT.lock().unwrap_or_else(|e| e.into_inner()).value =
                            Some(vpn_reading);
                    }
                }
                if !wait_or_nudge(&receive, SYSTEM_CHECK) {
                    break;
                }
            }
        });
        send
    })
}

/// Latest network state; `None` until the first background poll completes.
pub fn network() -> Option<Network> {
    ask(&NET_SLOT, net_worker)
}

/// Latest `(vpn_adapter, local_network_label)`; `None` until the first background poll completes.
pub fn vpn() -> Option<VpnReading> {
    ask(&VPN_SLOT, net_worker)
}
