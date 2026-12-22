//! Embedded rustcoin3d viewport host with a panic-resilient render thread.

mod render;

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use harness_cad::CadBuild;
use rc3d_core::DisplayMode;
use winit::event_loop::EventLoopProxy;

use crate::cad::CadStatus;
use crate::scenes::SceneId;

use render::{spawn_render_thread, UserEvent};

pub const RENDERER_NAME: &str = "rustcoin3d";

#[derive(Debug, Clone, Copy)]
pub struct ViewportRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub visible: bool,
}

#[derive(Debug, Clone)]
pub struct ViewportStatus {
    pub running: bool,
    pub frame_count: u64,
    pub width: u32,
    pub height: u32,
    pub triangles: u64,
    pub adapter: String,
    pub renderer: String,
    pub scene: String,
    pub scene_title: String,
    pub scene_source: String,
    pub display_mode: String,
    pub selection: String,
    pub cad: CadStatus,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CaptureFrame {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

pub fn encode_png_rgba(width: u32, height: u32, pixels: &[u8]) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| "capture dimensions are too large".to_string())?;
    if pixels.len() != expected {
        return Err(format!(
            "capture buffer size mismatch: expected {expected} bytes, got {}",
            pixels.len()
        ));
    }
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|err| format!("failed to start PNG capture: {err}"))?;
    writer
        .write_image_data(pixels)
        .map_err(|err| format!("failed to encode PNG capture: {err}"))?;
    drop(writer);
    Ok(output)
}

#[derive(Clone, Copy, Debug)]
struct PendingRect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    visible: bool,
}

struct SharedStatus {
    running: AtomicBool,
    frame_count: AtomicU64,
    width: AtomicU32,
    height: AtomicU32,
    triangles: AtomicU64,
    adapter: Mutex<String>,
    scene: Mutex<String>,
    scene_title: Mutex<String>,
    scene_source: Mutex<String>,
    display_mode: Mutex<String>,
    selection: Mutex<String>,
    cad: Mutex<CadStatus>,
    error: Mutex<Option<String>>,
}

impl SharedStatus {
    fn new() -> Self {
        Self {
            running: AtomicBool::new(false),
            frame_count: AtomicU64::new(0),
            width: AtomicU32::new(0),
            height: AtomicU32::new(0),
            triangles: AtomicU64::new(0),
            adapter: Mutex::new(String::new()),
            scene: Mutex::new(SceneId::PbrShowcase.as_str().to_string()),
            scene_title: Mutex::new(SceneId::PbrShowcase.title().to_string()),
            scene_source: Mutex::new(SceneId::PbrShowcase.source().to_string()),
            display_mode: Mutex::new(String::new()),
            selection: Mutex::new(String::new()),
            cad: Mutex::new(CadStatus::default()),
            error: Mutex::new(None),
        }
    }
}

fn lock_string(slot: &Mutex<String>) -> String {
    slot.lock().map(|value| value.clone()).unwrap_or_default()
}

fn set_string(slot: &Mutex<String>, value: &str) {
    if let Ok(mut inner) = slot.lock() {
        inner.clear();
        inner.push_str(value);
    }
}

fn set_error(shared: &SharedStatus, message: String) {
    if let Ok(mut slot) = shared.error.lock() {
        *slot = Some(message);
    }
}

pub struct ViewportHost {
    proxy: EventLoopProxy<UserEvent>,
    scale_factor: Mutex<f64>,
    shared: Arc<SharedStatus>,
    join: Mutex<Option<JoinHandle<()>>>,
    stopped: AtomicBool,
}

impl ViewportHost {
    pub fn new(parent_hwnd: isize) -> Result<Self, String> {
        let shared = Arc::new(SharedStatus::new());
        let (proxy, join) = spawn_render_thread(parent_hwnd, Arc::clone(&shared))?;
        Ok(Self {
            proxy,
            scale_factor: Mutex::new(1.0),
            shared,
            join: Mutex::new(Some(join)),
            stopped: AtomicBool::new(false),
        })
    }

    pub fn set_scale_factor(&self, scale_factor: f64) {
        if let Ok(mut scale) = self.scale_factor.lock() {
            *scale = scale_factor.max(0.1);
        }
    }

    pub fn set_rect(&self, rect: &ViewportRect) -> Result<(), String> {
        let scale = self.scale_factor.lock().map(|value| *value).unwrap_or(1.0);
        let x = (rect.x * scale).round() as i32;
        let y = (rect.y * scale).round() as i32;
        let width = ((rect.width * scale).round() as i32).max(0) as u32;
        let height = ((rect.height * scale).round() as i32).max(0) as u32;
        let visible = rect.visible && width > 0 && height > 0;
        self.send(UserEvent::SetRect(PendingRect {
            x,
            y,
            width,
            height,
            visible,
        }))
    }

    pub fn set_scene(&self, scene: SceneId) -> Result<(), String> {
        self.send(UserEvent::SetScene(scene))
    }

    pub fn set_cad_build(&self, build: Arc<CadBuild>) -> Result<(), String> {
        self.send(UserEvent::SetCadBuild(build))
    }

    pub fn clear_cad(&self) -> Result<(), String> {
        self.send(UserEvent::ClearCad)
    }

    pub fn set_display_mode(&self, mode: DisplayMode) -> Result<(), String> {
        self.send(UserEvent::SetDisplayMode(mode))
    }

    pub fn reset_camera(&self) -> Result<(), String> {
        self.send(UserEvent::ResetCamera)
    }

    pub fn set_standard_view(&self, view: &str) -> Result<(), String> {
        let key = view.trim().to_ascii_lowercase();
        if !crate::cad::STANDARD_VIEWS.contains(&key.as_str()) {
            return Err(format!("unknown standard view: {view}"));
        }
        self.send(UserEvent::StandardView(key))
    }

    pub fn capture_png(&self, width: u32, height: u32) -> Result<CaptureFrame, String> {
        let width = width.clamp(64, 2048);
        let height = height.clamp(64, 2048);
        let (tx, rx) = mpsc::channel();
        self.send(UserEvent::Capture {
            width,
            height,
            reply: tx,
        })?;
        self.wait_until_ready(Duration::from_secs(5))?;
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err("viewport capture timed out".to_string()),
            Err(RecvTimeoutError::Disconnected) => Err(self
                .last_error()
                .unwrap_or_else(|| "viewport render thread stopped during capture".to_string())),
        }
    }

    pub fn status(&self) -> ViewportStatus {
        ViewportStatus {
            running: self.shared.running.load(Ordering::Relaxed),
            frame_count: self.shared.frame_count.load(Ordering::Relaxed),
            width: self.shared.width.load(Ordering::Relaxed),
            height: self.shared.height.load(Ordering::Relaxed),
            triangles: self.shared.triangles.load(Ordering::Relaxed),
            adapter: lock_string(&self.shared.adapter),
            renderer: RENDERER_NAME.to_string(),
            scene: lock_string(&self.shared.scene),
            scene_title: lock_string(&self.shared.scene_title),
            scene_source: lock_string(&self.shared.scene_source),
            display_mode: lock_string(&self.shared.display_mode),
            selection: lock_string(&self.shared.selection),
            cad: self
                .shared
                .cad
                .lock()
                .map(|value| value.clone())
                .unwrap_or_default(),
            error: self.last_error(),
        }
    }

    pub fn shutdown(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = self.proxy.send_event(UserEvent::Shutdown);
        if let Ok(mut join) = self.join.lock() {
            if let Some(handle) = join.take() {
                let _ = handle.join();
            }
        }
    }

    fn send(&self, event: UserEvent) -> Result<(), String> {
        if self.stopped.load(Ordering::SeqCst) {
            return Err("viewport render thread is not available".to_string());
        }
        self.proxy.send_event(event).map_err(|_| {
            let detail = self.last_error();
            match detail {
                Some(err) => format!("viewport render thread is not available: {err}"),
                None => "viewport render thread is not available".to_string(),
            }
        })
    }

    fn wait_until_ready(&self, timeout: Duration) -> Result<(), String> {
        let start = Instant::now();
        loop {
            if self.shared.running.load(Ordering::Relaxed) {
                return Ok(());
            }
            if let Some(err) = self.last_error() {
                return Err(err);
            }
            if start.elapsed() >= timeout {
                return Err("viewport render thread is not ready".to_string());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn last_error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|value| value.clone())
    }
}

impl Drop for ViewportHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}
