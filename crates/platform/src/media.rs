//! Now-playing data from the Windows System Media Transport Controls (SMTC).
//!
//! One worker thread initialises COM/WinRT in the multithreaded apartment,
//! obtains the session manager and then blocks on the command channel. Each
//! command reads the current session's media properties, playback state and
//! timeline, performs the requested transport action and sends one snapshot.
//! The worker never polls on its own and exits when the command channel closes;
//! every WinRT failure becomes an empty snapshot instead of a panic.
//!
//! Album artwork is decoded once per track on this worker, never on the UI
//! thread. The only source is the session's WinRT thumbnail stream: no disk
//! read, no network request and no encoded asset. The decoded pixels are
//! bounded to a 384 pt longest side and carried in one shared `Arc`, so a
//! one-second refresh of the same track reuses the same buffer and performs
//! no decode. A track change, a failed thumbnail, or no session replaces it.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBufferAccessMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::System::WinRT::{
    IMemoryBufferByteAccess, RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
};
use windows::core::Interface;

/// One decoded album-art thumbnail, shared across snapshots of the same track.
///
/// The `rgba` buffer is straight-alpha sRGB, `width * height * 4` bytes, rows
/// top first. A repeated snapshot of the same `(title, artist)` reuses the same
/// `Arc`, so the shell's pointer check skips a second upload. `accent` is the
/// usable dominant-colour tint derived from the pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artwork {
    /// Decoded width in pixels.
    pub width: u32,
    /// Decoded height in pixels.
    pub height: u32,
    /// Straight-alpha sRGB RGBA8 pixels, shared between snapshots.
    pub rgba: Arc<[u8]>,
    /// A legible dominant-colour tint derived from `rgba`.
    pub accent: [u8; 3],
}

/// A request handled by the media worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCommand {
    /// Re-read the current session and send a snapshot.
    Refresh,
    /// Pause a playing session, or play a paused one.
    TogglePlayPause,
    /// Ask the current session to skip to the next track.
    Next,
    /// Ask the current session to skip to the previous track.
    Previous,
    /// Ask the current session to jump to a fraction of its timeline.
    SeekTo {
        /// Target position in basis points of the session's `start..=end` range,
        /// clamped to `0..=10_000`. A bad range is a no-op.
        fraction_bp: u16,
    },
}

/// One observable state of the current media session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaSnapshot {
    /// Track title, empty when unavailable.
    pub title: String,
    /// Track artist, empty when unavailable.
    pub artist: String,
    /// Whether the session reports itself as playing.
    pub playing: bool,
    /// Playback position in whole seconds.
    pub position_secs: u64,
    /// Track length in whole seconds.
    pub duration_secs: u64,
    /// Whether a media session existed when this snapshot was taken.
    pub available: bool,
    /// The album-art thumbnail for this track, when one decoded.
    ///
    /// Empty snapshots leave this `None`; a track without a thumbnail also
    /// sends `None` rather than a placeholder.
    pub artwork: Option<Artwork>,
}

impl MediaSnapshot {
    /// The honest "nothing playing" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }
}

/// Why the media worker could not start or read the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A WinRT call failed.
    Runtime(String),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("media worker thread could not start"),
            Self::Runtime(reason) => write!(f, "media session unavailable: {reason}"),
        }
    }
}

impl std::error::Error for MediaError {}

/// Starts the now-playing worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct MediaService;

impl MediaService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// empty snapshot when no session exists. The worker stops when the command
    /// sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`MediaError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<MediaCommand>, Receiver<MediaSnapshot>), MediaError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-media"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(MediaError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its session
        // for the process lifetime and is stopped by dropping the command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// Number of 100-nanosecond ticks in one second.
const TICKS_PER_SECOND: i64 = 10_000_000;

/// The WinRT apartment guard for the worker thread.
struct RuntimeGuard;

impl RuntimeGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let initialised = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful `RoInitialize` on
        // this thread, so the apartment is still owned here.
        unsafe {
            RoUninitialize();
        }
    }
}

/// Read commands until the channel closes, sending one snapshot per command.
fn run(commands: Receiver<MediaCommand>, snapshots: Sender<MediaSnapshot>) {
    let _runtime = RuntimeGuard::init();
    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
    let mut artwork_cache = ArtworkCache::default();

    while let Ok(command) = commands.recv() {
        // A failed request is retried on the next command; the worker stays up
        // so a session that appears later still reaches the panel.
        if manager.is_none() {
            manager = request_manager();
        }
        if let Some(current) = manager.as_ref() {
            // The snapshot below is the source of truth, so a rejected
            // transport request is not fatal and is not logged per press.
            let _ = perform(current, command);
        }
        if snapshots
            .send(snapshot(manager.as_ref(), &mut artwork_cache))
            .is_err()
        {
            break;
        }
    }
}

/// Ask WinRT for the session manager, or `None` when the call fails.
fn request_manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .join()
        .ok()
}

/// Perform one transport action against the current session.
fn perform(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    command: MediaCommand,
) -> Result<(), MediaError> {
    if command == MediaCommand::Refresh {
        return Ok(());
    }
    let session = manager.GetCurrentSession().map_err(runtime_error)?;
    match command {
        MediaCommand::Refresh => Ok(()),
        MediaCommand::TogglePlayPause => {
            let playing = session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .is_ok_and(|status| status == Status::Playing);
            let operation = if playing {
                session.TryPauseAsync()
            } else {
                session.TryPlayAsync()
            };
            // The operation's bool only says whether the source app accepted
            // the request; the snapshot sent afterwards is the real state.
            let _accepted = operation
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
        MediaCommand::Next => {
            let _accepted = session
                .TrySkipNextAsync()
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
        MediaCommand::Previous => {
            let _accepted = session
                .TrySkipPreviousAsync()
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
        MediaCommand::SeekTo { fraction_bp } => {
            let Some(target) = seek_target(&session, fraction_bp) else {
                // No readable timeline, or an empty or reversed range. The
                // snapshot sent after every command still reports the truth.
                return Ok(());
            };
            // The returned bool only says whether the source app accepted the
            // request; the snapshot below is the real state either way.
            let _accepted = session
                .TryChangePlaybackPositionAsync(target)
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
    }
}

/// Read the current session into a snapshot; no session is an empty snapshot.
fn snapshot(
    manager: Option<&GlobalSystemMediaTransportControlsSessionManager>,
    artwork_cache: &mut ArtworkCache,
) -> MediaSnapshot {
    let Some(manager) = manager else {
        artwork_cache.clear();
        return MediaSnapshot::empty();
    };
    let Ok(session) = manager.GetCurrentSession() else {
        artwork_cache.clear();
        return MediaSnapshot::empty();
    };

    // One properties read supplies both the labels and the thumbnail stream.
    let properties = session
        .TryGetMediaPropertiesAsync()
        .and_then(|operation| operation.join())
        .ok();
    let (title, artist) = properties
        .as_ref()
        .map(title_and_artist)
        .unwrap_or_default();
    let artwork = match properties.as_ref() {
        Some(properties) => artwork_cache.artwork(properties, &title, &artist),
        None => {
            artwork_cache.clear();
            None
        }
    };
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == Status::Playing);
    let (position_secs, duration_secs) = timeline(&session);

    MediaSnapshot {
        title,
        artist,
        playing,
        position_secs,
        duration_secs,
        available: true,
        artwork,
    }
}

/// Title and artist for [properties], or empty strings when the read fails.
fn title_and_artist(
    properties: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> (String, String) {
    (
        properties
            .Title()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default(),
        properties
            .Artist()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default(),
    )
}

/// The worker's last thumbnail, keyed by track so a refresh decodes nothing.
///
/// The `Arc` is reused for the same `(title, artist)`, so repeated snapshots
/// for one track are pointer-equal. A track change, a failed thumbnail or no
/// session replaces the entry.
#[derive(Default)]
struct ArtworkCache {
    key: Option<(String, String)>,
    artwork: Option<Artwork>,
}

impl ArtworkCache {
    /// Return the cached artwork for this track, decoding it on a track change.
    fn artwork(
        &mut self,
        properties: &GlobalSystemMediaTransportControlsSessionMediaProperties,
        title: &str,
        artist: &str,
    ) -> Option<Artwork> {
        let key = (title.to_string(), artist.to_string());
        if self.key.as_ref() == Some(&key) {
            return self.artwork.clone();
        }
        let decoded = decode_artwork(properties);
        self.key = Some(key);
        self.artwork = decoded.clone();
        decoded
    }

    /// Forget the last track; the next session decodes its own thumbnail.
    fn clear(&mut self) {
        self.key = None;
        self.artwork = None;
    }
}

/// Decode the session thumbnail into bounded RGBA, or `None` on any failure.
fn decode_artwork(
    properties: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Artwork> {
    let thumbnail = properties.Thumbnail().ok()?;
    let stream = thumbnail.OpenReadAsync().ok()?.join().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.join().ok()?;
    let bitmap = decoder.GetSoftwareBitmapAsync().ok()?.join().ok()?;
    let converted = SoftwareBitmap::ConvertWithAlpha(
        &bitmap,
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Premultiplied,
    )
    .ok()?;
    let (width, height, bgra) = read_bitmap(&converted)?;
    artwork_from_bgra(width, height, &bgra)
}

/// Copy a locked software bitmap out as tightly packed premultiplied BGRA.
fn read_bitmap(bitmap: &SoftwareBitmap) -> Option<(u32, u32, Vec<u8>)> {
    let width = u32::try_from(bitmap.PixelWidth().ok()?).ok()?;
    let height = u32::try_from(bitmap.PixelHeight().ok()?).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let buffer = bitmap.LockBuffer(BitmapBufferAccessMode::Read).ok()?;
    let plane = buffer.GetPlaneDescription(0).ok()?;
    let reference = buffer.CreateReference().ok()?;
    // SAFETY: `reference` is the live memory reference of the locked bitmap
    // buffer. The pointer and capacity are read back from WinRT itself and are
    // valid for as long as the lock (held here by `buffer`) is alive; every
    // byte copied below is bounds-checked against that capacity first.
    let access = reference.cast::<IMemoryBufferByteAccess>().ok()?;
    let mut data = std::ptr::null_mut();
    let mut capacity = 0u32;
    unsafe {
        access.GetBuffer(&mut data, &mut capacity).ok()?;
    }
    if data.is_null() {
        return None;
    }
    let start = usize::try_from(plane.StartIndex).ok()?;
    let stride = usize::try_from(plane.Stride).ok()?;
    let row_bytes = usize::try_from(width).ok()?.checked_mul(4)?;
    let last_row = usize::try_from(height)
        .ok()?
        .checked_sub(1)?
        .checked_mul(stride)?;
    let end = start.checked_add(last_row)?.checked_add(row_bytes)?;
    if end > usize::try_from(capacity).ok()? {
        return None;
    }

    let mut bgra = Vec::with_capacity(row_bytes.checked_mul(usize::try_from(height).ok()?)?);
    for row in 0..usize::try_from(height).ok()? {
        let offset = start + row * stride;
        // SAFETY: `offset..offset + row_bytes` was proven inside `capacity`
        // above, and `data` points at a buffer at least `capacity` bytes long.
        let src = unsafe { std::slice::from_raw_parts(data.add(offset), row_bytes) };
        bgra.extend_from_slice(src);
    }
    Some((width, height, bgra))
}

/// Largest decoded side accepted before any conversion or allocation.
const MAX_DECODED_SIDE: u32 = 4096;
/// Longest side of the RGBA buffer handed to the shell.
const MAX_ART_SIDE: u32 = 384;
/// Fallback tint when the pixels carry no usable hue.
const NEUTRAL_ACCENT: [u8; 3] = [0x80, 0x80, 0x80];

/// Convert premultiplied BGRA to straight RGBA and bound the longest side.
fn artwork_from_bgra(width: u32, height: u32, bgra: &[u8]) -> Option<Artwork> {
    if width == 0 || height == 0 || width > MAX_DECODED_SIDE || height > MAX_DECODED_SIDE {
        return None;
    }
    if bgra.len() != usize::try_from(width).ok()? * usize::try_from(height).ok()? * 4 {
        return None;
    }
    let rgba = bgra_to_rgba(bgra);
    let factor = downsample_factor(width, height);
    let (out_width, out_height, out_rgba) = if factor > 1 {
        area_downsample(&rgba, width, height, factor)
    } else {
        (width, height, rgba)
    };
    if out_rgba.len() != usize::try_from(out_width).ok()? * usize::try_from(out_height).ok()? * 4 {
        return None;
    }
    let accent = dominant_accent(&out_rgba, out_width, out_height);
    Some(Artwork {
        width: out_width,
        height: out_height,
        rgba: Arc::from(out_rgba),
        accent,
    })
}

/// Swap BGRA to RGBA and undo WinRT's premultiplication for translucent pixels.
fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    for pixel in bgra.as_chunks::<4>().0 {
        let (b, g, r, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        if a == 0 || a == 255 {
            rgba.extend_from_slice(&[r, g, b, a]);
            continue;
        }
        let unpremultiply = |channel: u8| {
            ((u16::from(channel) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8
        };
        rgba.extend_from_slice(&[unpremultiply(r), unpremultiply(g), unpremultiply(b), a]);
    }
    rgba
}

/// Integer area-downsample factor that keeps the longest side within the bound.
fn downsample_factor(width: u32, height: u32) -> u32 {
    let longest = width.max(height);
    if longest <= MAX_ART_SIDE {
        1
    } else {
        longest.div_ceil(MAX_ART_SIDE)
    }
}

/// Average `factor x factor` source blocks into one output pixel.
fn area_downsample(rgba: &[u8], width: u32, height: u32, factor: u32) -> (u32, u32, Vec<u8>) {
    let factor = factor.max(1);
    let out_width = width.div_ceil(factor).max(1);
    let out_height = height.div_ceil(factor).max(1);
    let mut out = Vec::with_capacity(
        usize::try_from(out_width)
            .unwrap_or(0)
            .saturating_mul(usize::try_from(out_height).unwrap_or(0))
            .saturating_mul(4),
    );
    for out_y in 0..out_height {
        for out_x in 0..out_width {
            let mut sums = [0u64; 4];
            let mut count = 0u64;
            for step_y in 0..factor {
                let y = out_y * factor + step_y;
                if y >= height {
                    break;
                }
                for step_x in 0..factor {
                    let x = out_x * factor + step_x;
                    if x >= width {
                        break;
                    }
                    let index = ((y * width + x) * 4) as usize;
                    for channel in 0..4 {
                        sums[channel] += u64::from(rgba[index + channel]);
                    }
                    count += 1;
                }
            }
            let average = |sum: u64| ((sum + count / 2).checked_div(count).unwrap_or(0)) as u8;
            out.extend_from_slice(&[
                average(sums[0]),
                average(sums[1]),
                average(sums[2]),
                average(sums[3]),
            ]);
        }
    }
    (out_width, out_height, out)
}

/// Pick a legible dominant-colour tint from straight RGBA pixels.
///
/// Deterministic and allocation-free: a coarse 4x4x4 weighted histogram favours
/// saturated mid-light pixels, falling back to the plain mean of opaque pixels,
/// then to a neutral grey. Transparent pixels (`alpha < 128`) never contribute,
/// and the result is clamped so it is neither near-black nor near-white.
fn dominant_accent(rgba: &[u8], width: u32, height: u32) -> [u8; 3] {
    const LEVELS: u32 = 4;
    const BINS: usize = (LEVELS * LEVELS * LEVELS) as usize;
    let pixels = usize::try_from(width)
        .unwrap_or(0)
        .saturating_mul(usize::try_from(height).unwrap_or(0));
    let mut weights = [0.0f32; BINS];
    let mut sums = [[0.0f32; 3]; BINS];
    let mut mean = [0.0f64; 3];
    let mut opaque = 0u64;

    for pixel in rgba.as_chunks::<4>().0.iter().take(pixels) {
        let alpha = pixel[3];
        if alpha < 128 {
            continue;
        }
        let r = f32::from(pixel[0]) / 255.0;
        let g = f32::from(pixel[1]) / 255.0;
        let b = f32::from(pixel[2]) / 255.0;
        mean[0] += f64::from(r);
        mean[1] += f64::from(g);
        mean[2] += f64::from(b);
        opaque += 1;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let saturation = max - min;
        let light = (max + min) * 0.5;
        let mid_light = (1.0 - (light - 0.5).abs() * 2.0).max(0.0);
        let weight = (f32::from(alpha) / 255.0) * (0.08 + saturation) * mid_light;
        if weight <= 0.0 {
            continue;
        }
        let quantise = |channel: f32| ((channel * LEVELS as f32) as u32).min(LEVELS - 1) as usize;
        let bin =
            quantise(r) * (LEVELS * LEVELS) as usize + quantise(g) * LEVELS as usize + quantise(b);
        weights[bin] += weight;
        sums[bin][0] += r * weight;
        sums[bin][1] += g * weight;
        sums[bin][2] += b * weight;
    }

    if let Some(bin) = (0..BINS).max_by(|a, b| weights[*a].total_cmp(&weights[*b]))
        && weights[bin] > 0.0
    {
        let weight = weights[bin];
        return usable_tint([
            sums[bin][0] / weight,
            sums[bin][1] / weight,
            sums[bin][2] / weight,
        ]);
    }
    if opaque > 0 {
        let count = opaque as f64;
        return usable_tint([
            (mean[0] / count) as f32,
            (mean[1] / count) as f32,
            (mean[2] / count) as f32,
        ]);
    }
    NEUTRAL_ACCENT
}

/// Clamp a colour into a usable tint: neither near-black nor near-white.
fn usable_tint(rgb: [f32; 3]) -> [u8; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    if !max.is_finite() || max <= 0.0 {
        return NEUTRAL_ACCENT;
    }
    let value = max.clamp(0.34, 0.80);
    let scale = value / max;
    [
        (rgb[0] * scale * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgb[1] * scale * 255.0).round().clamp(0.0, 255.0) as u8,
        (rgb[2] * scale * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Position and length for [session], in whole seconds.
fn timeline(session: &GlobalSystemMediaTransportControlsSession) -> (u64, u64) {
    let Ok(timeline) = session.GetTimelineProperties() else {
        return (0, 0);
    };
    let position = timeline.Position().map_or(0, |span| span.Duration);
    let start = timeline.StartTime().map_or(0, |span| span.Duration);
    let end = timeline.EndTime().map_or(0, |span| span.Duration);
    (
        ticks_to_secs(position),
        ticks_to_secs(end.saturating_sub(start)),
    )
}

/// The WinRT tick to send for a seek, or `None` when the range is unusable.
///
/// Reads the session's own timeline start and end; a failed read, an empty
/// range or a reversed range is a no-op, never a guessed target.
fn seek_target(
    session: &GlobalSystemMediaTransportControlsSession,
    fraction_bp: u16,
) -> Option<i64> {
    let timeline = session.GetTimelineProperties().ok()?;
    let start = timeline.StartTime().map_or(0, |span| span.Duration);
    let end = timeline.EndTime().map_or(0, |span| span.Duration);
    seek_ticks(start, end, fraction_bp)
}

/// Map a basis-point fraction onto `start..=end` in 100 ns ticks, clamped.
///
/// Negative endpoints are treated as zero because a span cannot start before
/// the session origin. A zero-width or reversed range returns `None` so the
/// caller sends no seek. The 128-bit intermediate cannot overflow for any
/// `i64` timeline.
fn seek_ticks(start: i64, end: i64, fraction_bp: u16) -> Option<i64> {
    let start = start.max(0);
    let end = end.max(0);
    if end <= start {
        return None;
    }
    let span = end - start;
    let fraction = i64::from(fraction_bp.min(10_000));
    let offset = (i128::from(span) * i128::from(fraction) / 10_000) as i64;
    Some(start + offset)
}

/// Convert a WinRT `TimeSpan` in 100 ns ticks to whole seconds, clamped at zero.
fn ticks_to_secs(ticks: i64) -> u64 {
    u64::try_from(ticks.max(0) / TICKS_PER_SECOND).unwrap_or(0)
}

/// Map a WinRT error into a typed media error.
fn runtime_error(error: windows::core::Error) -> MediaError {
    MediaError::Runtime(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_convert_to_whole_seconds_and_clamp_negative() {
        assert_eq!(ticks_to_secs(0), 0);
        assert_eq!(ticks_to_secs(TICKS_PER_SECOND - 1), 0);
        assert_eq!(ticks_to_secs(TICKS_PER_SECOND), 1);
        assert_eq!(ticks_to_secs(TICKS_PER_SECOND * 225), 225);
        assert_eq!(ticks_to_secs(-TICKS_PER_SECOND), 0);
    }

    #[test]
    fn seek_ticks_map_and_clamp_inside_the_timeline() {
        let start = 2 * TICKS_PER_SECOND;
        let end = 12 * TICKS_PER_SECOND;
        assert_eq!(seek_ticks(start, end, 0), Some(start), "zero is the start");
        assert_eq!(seek_ticks(start, end, 10_000), Some(end), "100% is the end");
        assert_eq!(
            seek_ticks(start, end, 5_000),
            Some(start + 5 * TICKS_PER_SECOND),
            "half is the midpoint"
        );
        assert_eq!(
            seek_ticks(start, end, 6_500),
            Some(start + 65 * TICKS_PER_SECOND / 10),
            "65% maps exactly"
        );
        assert_eq!(
            seek_ticks(start, end, u16::MAX),
            Some(end),
            "a value over 100% clamps to the end"
        );
        assert_eq!(
            seek_ticks(end, start, 5_000),
            None,
            "a reversed range is inert"
        );
        assert_eq!(
            seek_ticks(start, start, 5_000),
            None,
            "a zero range is inert"
        );
        assert_eq!(
            seek_ticks(-TICKS_PER_SECOND, 4 * TICKS_PER_SECOND, 5_000),
            Some(2 * TICKS_PER_SECOND),
            "a negative start clamps to zero before mapping"
        );
    }

    #[test]
    fn seek_command_round_trips_without_a_session() {
        // The worker owns the real session; this pins the command's channel
        // round-trip and its value semantics without starting a worker.
        let (tx, rx) = mpsc::channel();
        let command = MediaCommand::SeekTo { fraction_bp: 6_500 };
        tx.send(command).expect("the command channel is open");
        assert_eq!(rx.try_recv(), Ok(command));
        assert!(rx.try_recv().is_err(), "one send is one command");
        let copied = command;
        assert_eq!(
            copied,
            MediaCommand::SeekTo { fraction_bp: 6_500 },
            "the command is Copy and compares by value"
        );
    }

    #[test]
    fn empty_snapshot_is_unavailable_and_zeroed() {
        let snapshot = MediaSnapshot::empty();
        assert!(!snapshot.available);
        assert_eq!(snapshot.title, "");
        assert_eq!(snapshot.artist, "");
        assert!(!snapshot.playing);
        assert_eq!(snapshot.position_secs, 0);
        assert_eq!(snapshot.duration_secs, 0);
        assert!(snapshot.artwork.is_none());
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(MediaError::Spawn.to_string().contains("thread"));
        assert!(
            MediaError::Runtime(String::from("no session"))
                .to_string()
                .contains("no session")
        );
    }

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        rgba.iter()
            .copied()
            .cycle()
            .take((width * height * 4) as usize)
            .collect()
    }

    #[test]
    fn dominant_accent_reads_a_solid_colour() {
        let pixels = solid(8, 8, [200, 40, 40, 255]);
        let accent = dominant_accent(&pixels, 8, 8);
        assert!(
            accent[0] > accent[1] && accent[0] > accent[2],
            "solid red must read red-dominant, got {accent:?}"
        );
        let max = accent[0].max(accent[1]).max(accent[2]);
        let min = accent[0].min(accent[1]).min(accent[2]);
        assert!(
            (87..=204).contains(&max),
            "the tint must be clamped into a usable range, got {accent:?}"
        );
        assert!(min < max, "a solid colour keeps a hue, got {accent:?}");
    }

    #[test]
    fn dominant_accent_picks_the_dominant_of_two_colours() {
        let mut pixels = solid(2, 2, [220, 30, 30, 255]);
        pixels[12..16].copy_from_slice(&[30, 30, 220, 255]);
        let accent = dominant_accent(&pixels, 2, 2);
        assert!(
            accent[0] > accent[2],
            "three red pixels must beat one blue, got {accent:?}"
        );
    }

    #[test]
    fn dominant_accent_ignores_transparent_pixels() {
        let mut pixels = solid(2, 2, [0, 0, 255, 0]);
        pixels[0..4].copy_from_slice(&[220, 40, 40, 255]);
        let accent = dominant_accent(&pixels, 2, 2);
        assert!(
            accent[0] > accent[2],
            "zero-alpha blue must not contribute, got {accent:?}"
        );
    }

    #[test]
    fn dominant_accent_is_deterministic() {
        let mut pixels = Vec::new();
        for index in 0..64u32 {
            pixels.extend_from_slice(&[
                (index * 3) as u8,
                (255 - index * 2) as u8,
                (index * 5 % 255) as u8,
                255,
            ]);
        }
        let first = dominant_accent(&pixels, 8, 8);
        let second = dominant_accent(&pixels, 8, 8);
        assert_eq!(first, second);
    }

    #[test]
    fn area_downsample_averages_each_block() {
        let mut rgba = solid(4, 4, [100, 50, 200, 255]);
        rgba[0..4].copy_from_slice(&[200, 150, 100, 255]);
        let (width, height, out) = area_downsample(&rgba, 4, 4, 2);
        assert_eq!((width, height), (2, 2));
        assert_eq!(
            &out[0..4],
            &[125, 75, 175, 255],
            "the top-left 2x2 block must be averaged"
        );
        assert_eq!(out.len(), 2 * 2 * 4);
        assert_eq!(&out[4..8], &[100, 50, 200, 255]);
    }

    #[test]
    fn artwork_rejects_oversize_and_mismatched_buffers() {
        let small = solid(1, 1, [0, 0, 0, 255]);
        assert!(
            artwork_from_bgra(MAX_DECODED_SIDE + 1, 1, &small).is_none(),
            "a side over 4096 is dropped"
        );
        assert!(
            artwork_from_bgra(2, 2, &solid(1, 1, [0, 0, 0, 255])).is_none(),
            "a short RGBA buffer is dropped"
        );
        assert!(
            artwork_from_bgra(0, 1, &[]).is_none(),
            "a zero side is dropped"
        );
    }

    #[test]
    fn artwork_downsample_keeps_the_longest_side_within_the_bound() {
        let source = solid(768, 256, [40, 120, 200, 255]);
        let artwork = artwork_from_bgra(768, 256, &source).expect("the buffer is valid");
        assert_eq!(downsample_factor(768, 256), 2);
        assert_eq!((artwork.width, artwork.height), (384, 128));
        assert_eq!(artwork.rgba.len(), 384 * 128 * 4);
        assert_eq!(
            &artwork.rgba[0..4],
            &[200, 120, 40, 255],
            "the BGRA source is converted to RGBA through the downsample"
        );
    }
}
