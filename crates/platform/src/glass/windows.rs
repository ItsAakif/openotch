//! D3D11 producer for the HyperGlass stage-0 spike.
//!
//! Creates a D3D11 device on the exact adapter LUID Rune's window device
//! published, allocates a BGRA8 texture with a named NT shared handle, animates
//! a test pattern into it, and hands the name to the app's [`FrameSink`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, GENERIC_ALL, HANDLE, LUID};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_RESOURCE_MISC_SHARED, D3D11_RESOURCE_MISC_SHARED_NTHANDLE, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIResource1;
use windows::core::{HSTRING, Interface};

use super::{FrameSink, GlassError, HEIGHT, WIDTH, fill_pattern, frame_len};

/// How long the worker waits for Rune's window device before giving up.
const LUID_WAIT: Duration = Duration::from_secs(20);
/// One producer frame every 40 ms (25 fps); the overlay wakes per push.
const FRAME_INTERVAL: Duration = Duration::from_millis(40);

/// A named NT shared handle kept open for the producer texture's lifetime.
struct SharedName(HANDLE);

impl Drop for SharedName {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateSharedHandle and is closed once.
        unsafe {
            CloseHandle(self.0).ok();
        }
    }
}

struct ProducerTexture {
    texture: ID3D11Texture2D,
    _name: SharedName,
}

/// Start the producer on a worker thread.
///
/// `luid` is polled until it returns Rune's adapter (the window device is made
/// after the app starts). The returned handle stops and joins the worker when
/// dropped; the texture and D3D11 device live only on that worker.
#[must_use]
pub fn spawn<S, F>(sink: S, name: String, luid: F) -> super::GlassSpike
where
    S: FrameSink,
    F: Fn() -> Option<(i32, u32)> + Send + 'static,
{
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop);
    let spawned = thread::Builder::new()
        .name(String::from("openotch-glass-spike"))
        .spawn(move || run(sink, name, luid, worker_stop));
    super::GlassSpike {
        stop,
        worker: match spawned {
            Ok(handle) => Some(handle),
            Err(error) => {
                eprintln!("openotch: glass spike worker did not start: {error}");
                None
            }
        },
    }
}

fn run<S, F>(sink: S, name: String, luid: F, stop: Arc<AtomicBool>)
where
    S: FrameSink,
    F: Fn() -> Option<(i32, u32)>,
{
    let Some((high, low)) = wait_for_luid(&luid, &stop) else {
        eprintln!("openotch: glass spike: Rune's adapter LUID was not available");
        return;
    };
    let luid = LUID {
        HighPart: high,
        LowPart: low,
    };
    let device = match rune_gpu::d3d11_interop::create_d3d11_device_for_luid(luid, false, true) {
        Ok(device) => device,
        Err(error) => {
            eprintln!("openotch: glass spike: {}", GlassError::Device(error));
            return;
        }
    };
    let producer = match create_shared_texture(&device.device, &name) {
        Ok(producer) => producer,
        Err(error) => {
            eprintln!("openotch: glass spike: {error}");
            return;
        }
    };
    eprintln!(
        "openotch: glass spike: D3D11 device on LUID {high}:{low}, BGRA8 {WIDTH}x{HEIGHT} shared as {name:?}"
    );

    let mut pixels = vec![0u8; frame_len(WIDTH, HEIGHT)];
    let mut frame = 0u64;
    while !stop.load(Ordering::Acquire) {
        // 0.06 rad per frame: a visibly drifting field at 25 fps.
        let phase = frame as f32 * 0.06;
        fill_pattern(&mut pixels, WIDTH, HEIGHT, phase);
        // SAFETY: pixels holds WIDTH * HEIGHT BGRA texels and the row pitch
        // WIDTH * 4 matches the CPU buffer; the texture is a live default-usage 2D texture.
        unsafe {
            device.context.UpdateSubresource(
                &producer.texture,
                0,
                None,
                pixels.as_ptr().cast(),
                WIDTH * 4,
                0,
            );
            device.context.Flush();
        }
        sink.present(&name, WIDTH, HEIGHT, frame);
        frame = frame.wrapping_add(1);
        thread::sleep(FRAME_INTERVAL);
    }
    // SAFETY: a final flush so the last update reaches the GPU before the
    // D3D11 device drops with this thread.
    unsafe {
        device.context.Flush();
    }
}

fn wait_for_luid<F>(luid: &F, stop: &AtomicBool) -> Option<(i32, u32)>
where
    F: Fn() -> Option<(i32, u32)>,
{
    let deadline = Instant::now() + LUID_WAIT;
    loop {
        if stop.load(Ordering::Acquire) {
            return None;
        }
        if let Some(pair) = luid() {
            return Some(pair);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn create_shared_texture(
    device: &windows::Win32::Graphics::Direct3D11::ID3D11Device,
    name: &str,
) -> Result<ProducerTexture, GlassError> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: WIDTH,
        Height: HEIGHT,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: 0,
        CPUAccessFlags: 0,
        MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0) as u32,
    };
    // SAFETY: valid descriptor, no initial data, and an out-pointer we own.
    let mut texture: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }
        .map_err(|error| GlassError::Texture(error.message()))?;
    let texture =
        texture.ok_or_else(|| GlassError::Texture("CreateTexture2D returned null".into()))?;
    let resource = texture
        .cast::<IDXGIResource1>()
        .map_err(|error| GlassError::Texture(error.message()))?;
    // SAFETY: a named NT handle for the live texture; keeping it open keeps the
    // name valid for Rune's OpenSharedHandleByName import.
    let handle = unsafe { resource.CreateSharedHandle(None, GENERIC_ALL.0, &HSTRING::from(name)) }
        .map_err(|error| GlassError::SharedName(error.message()))?;
    Ok(ProducerTexture {
        texture,
        _name: SharedName(handle),
    })
}
