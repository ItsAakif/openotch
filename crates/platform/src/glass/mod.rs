//! HyperGlass stage 0: a D3D11 BGRA8 texture shared by name and imported
//! through Rune's `NativeSurface::push_shared`.
//!
//! Off unless the `glass-spike` feature is enabled and the live run passes
//! `--glass-spike`. The worker creates a D3D11 device on the adapter LUID
//! Rune's window device published, renders an animated BGRA test pattern into a
//! named NT shared texture, and pushes that name through a [`FrameSink`].
//! Without the feature, or when the device/texture cannot be made, the notch
//! draws its normal painted body: the fallback is the existing shell.
//!
//! Rune's native-surface shader expects straight-alpha BGRA and premultiplies
//! it before a premultiplied-alpha blend (`video.wgsl` and
//! `wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING`). The producer therefore
//! writes straight alpha; see [`fill_pattern`].

#![allow(unsafe_code)] // D3D11 COM calls, confined to this module.

mod pattern;
mod windows;

pub use pattern::{HEIGHT, WIDTH, fill_pattern, frame_len};
pub use windows::spawn;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

/// Receives one producer frame. The app implements this over Rune's
/// `NativeSurface`, so this crate stays free of UI types.
pub trait FrameSink: Send + Sync + 'static {
    /// Push the texture shared under `name` as `frame_id`.
    fn present(&self, name: &str, width: u32, height: u32, frame_id: u64);
}

/// A running spike. Dropping it stops and joins the producer thread, which
/// releases the D3D11 texture and device.
pub struct GlassSpike {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl GlassSpike {
    /// Ask the worker to stop at its next check.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Drop for GlassSpike {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Why the D3D11 producer could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlassError {
    /// `ID3D11Device` creation failed (message from D3D11/DXGI).
    Device(String),
    /// The shared BGRA8 texture could not be created or cast.
    Texture(String),
    /// The named NT shared handle could not be made.
    SharedName(String),
}

impl fmt::Display for GlassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(message) => write!(f, "D3D11 device: {message}"),
            Self::Texture(message) => write!(f, "shared BGRA8 texture: {message}"),
            Self::SharedName(message) => write!(f, "named shared handle: {message}"),
        }
    }
}

impl std::error::Error for GlassError {}
