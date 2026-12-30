//! The media session Windows shows on the lock screen: what plays, and the transport buttons.
//! WinRT calls block, so they run on a thread of their own.
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use jtb_core::icon::downscale;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat,
    BitmapTransform, ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Width and height of the small cover in pixels.
pub const ART: u32 = 64;
/// The most pixels the large cover is read at.
pub const LARGE: u32 = 512;
const POLL: Duration = Duration::from_secs(1);
/// Players may set the cover a little after the title, so it is read again this many times.
const ART_READS: u8 = 3;

#[derive(Debug, Clone)]
pub struct Playing {
    pub title: String,
    pub artist: String,
    pub paused: bool,
    /// The player, as Windows names it.
    pub app: String,
    /// The same allocation while the cover does not change.
    pub art: Option<Arc<Art>>,
}

/// The cover in premultiplied BGRA.
#[derive(Debug, PartialEq)]
pub struct Art {
    /// `ART` pixels square.
    pub small: Vec<u8>,
    /// `size` pixels square: the picture's own size, from `ART` up to `LARGE`.
    pub large: Vec<u8>,
    pub size: u32,
}

#[derive(Debug, Clone, Copy)]
pub enum Command {
    Toggle,
    Next,
    Previous,
}

static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);
static COMMANDS: OnceLock<Sender<Command>> = OnceLock::new();

fn commands() -> &'static Sender<Command> {
    COMMANDS.get_or_init(|| {
        let (send, receive) = channel();
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let Ok(manager) = Manager::RequestAsync().and_then(|request| request.join()) else {
                return;
            };
            let mut reads = 0;
            loop {
                match receive.recv_timeout(POLL) {
                    Ok(command) => {
                        if let Ok(session) = manager.GetCurrentSession() {
                            run(&session, command);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let before = lock().clone();
                let now = manager
                    .GetCurrentSession()
                    .ok()
                    .and_then(|session| read(&session, before.as_ref(), &mut reads));
                *lock() = now;
            }
        });
        send
    })
}

fn lock() -> std::sync::MutexGuard<'static, Option<Playing>> {
    PLAYING.lock().unwrap_or_else(|e| e.into_inner())
}

/// What plays now; the first call starts watching.
pub fn playing() -> Option<Playing> {
    commands();
    lock().clone()
}

pub fn send(command: Command) {
    let _ = commands().send(command);
}

fn run(session: &Session, command: Command) {
    let _ = match command {
        Command::Toggle => session.TryTogglePlayPauseAsync(),
        Command::Next => session.TrySkipNextAsync(),
        Command::Previous => session.TrySkipPreviousAsync(),
    }
    .and_then(|done| done.join());
}

fn read(session: &Session, before: Option<&Playing>, reads: &mut u8) -> Option<Playing> {
    let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = String::from_utf16_lossy(&properties.Title().ok()?);
    if title.is_empty() {
        return None;
    }
    let artist = properties
        .Artist()
        .map(|a| String::from_utf16_lossy(&a))
        .unwrap_or_default();
    let status = session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus());
    let same = before.filter(|p| p.title == title && p.artist == artist);
    if same.is_none() {
        *reads = 0;
    }
    let mut art = same.and_then(|p| p.art.clone());
    if *reads < ART_READS {
        *reads += 1;
        let read = properties
            .Thumbnail()
            .ok()
            .and_then(|thumbnail| cover(&thumbnail).ok());
        if let Some(read) = read {
            if art.as_deref() != Some(&read) {
                art = Some(Arc::new(read));
            }
        }
    }
    Some(Playing {
        title,
        artist,
        paused: status.is_ok_and(|s| s != PlaybackStatus::Playing),
        app: session
            .SourceAppUserModelId()
            .map(|id| String::from_utf16_lossy(&id))
            .unwrap_or_default(),
        art,
    })
}

/// The middle square of the picture.
fn cover(
    thumbnail: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> windows::core::Result<Art> {
    let stream = thumbnail.OpenReadAsync()?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (width, height) = (decoder.PixelWidth()?.max(1), decoder.PixelHeight()?.max(1));
    let short = u64::from(width.min(height));
    let size = width.min(height).clamp(ART, LARGE);
    let scaled = |side: u32| (u64::from(side) * u64::from(size)).div_ceil(short) as u32;
    let (width, height) = (scaled(width), scaled(height));
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth(width)?;
    transform.SetScaledHeight(height)?;
    // The default takes the nearest pixel.
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    transform.SetBounds(BitmapBounds {
        X: (width - size) / 2,
        Y: (height - size) / 2,
        Width: size,
        Height: size,
    })?;
    let large = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?
        .DetachPixelData()?
        .to_vec();
    let small = downscale(&large, size, size, ART, ART).unwrap_or_else(|| large.clone());
    Ok(Art { small, large, size })
}
