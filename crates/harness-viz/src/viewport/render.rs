//! Render-thread event loop and viewport window management.

use std::panic::AssertUnwindSafe;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use harness_cad::CadBuild;
use rc3d_core::DisplayMode;
use rc3d_engine_api::{Engine, EventRouteOpts, ViewPreset};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::cad::{self, CadStatus};
use crate::display::display_mode_name;
use crate::platform;
use crate::scenes::{self, SceneId};

use super::{
    encode_png_rgba, set_error, set_string, CaptureFrame, PendingRect, SharedStatus,
};

pub(super) enum UserEvent {
    SetRect(PendingRect),
    SetScene(SceneId),
    SetCadBuild(Arc<CadBuild>),
    ClearCad,
    SetDisplayMode(DisplayMode),
    ResetCamera,
    StandardView(String),
    Capture {
        width: u32,
        height: u32,
        reply: Sender<Result<CaptureFrame, String>>,
    },
    Shutdown,
}

pub(super) fn spawn_render_thread(
    parent_hwnd: isize,
    shared: Arc<SharedStatus>,
) -> Result<(EventLoopProxy<UserEvent>, JoinHandle<()>), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (parent_hwnd, shared);
        return Err("embedded viewport is only supported on Windows".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let (proxy_tx, proxy_rx) = mpsc::channel::<EventLoopProxy<UserEvent>>();
        let thread_shared = Arc::clone(&shared);
        if let Ok(mut slot) = shared.error.lock() {
            *slot = None;
        }
        let join = thread::Builder::new()
            .name("harness-viz-render".to_string())
            .spawn(move || run_render_thread(parent_hwnd, proxy_tx, thread_shared))
            .map_err(|err| format!("failed to spawn render thread: {err}"))?;

        match proxy_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(proxy) => Ok((proxy, join)),
            Err(err) => {
                let _ = join.join();
                let detail = shared
                    .error
                    .lock()
                    .ok()
                    .and_then(|error| error.clone())
                    .unwrap_or_else(|| err.to_string());
                Err(format!("viewport render thread failed to start: {detail}"))
            }
        }
    }
}

fn run_render_thread(
    parent_hwnd: isize,
    proxy_tx: Sender<EventLoopProxy<UserEvent>>,
    shared: Arc<SharedStatus>,
) {
    let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
        run_render_loop(parent_hwnd, proxy_tx, Arc::clone(&shared));
    }));
    if let Err(payload) = outcome {
        let message = panic_message(payload.as_ref());
        set_error(
            &shared,
            format!("viewport render thread panicked: {message}"),
        );
    }
    shared.running.store(false, Ordering::Relaxed);
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    "unknown panic".to_string()
}

fn run_render_loop(
    parent_hwnd: isize,
    proxy_tx: Sender<EventLoopProxy<UserEvent>>,
    shared: Arc<SharedStatus>,
) {
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "windows")]
    {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        builder.with_any_thread(true);
        builder.with_dpi_aware(false);
    }

    let event_loop = match builder.build() {
        Ok(event_loop) => event_loop,
        Err(err) => {
            set_error(&shared, format!("failed to build winit event loop: {err}"));
            return;
        }
    };

    if proxy_tx.send(event_loop.create_proxy()).is_err() {
        return;
    }
    drop(proxy_tx);

    let mut app = ViewportApp::new(parent_hwnd, Arc::clone(&shared));
    if let Err(err) = event_loop.run_app(&mut app) {
        set_error(&shared, format!("viewport event loop exited with error: {err}"));
    }
}

struct ViewportApp {
    parent_hwnd: isize,
    shared: Arc<SharedStatus>,
    window: Option<Window>,
    engine: Option<Engine>,
    scene: SceneId,
    cad_build: Option<Arc<CadBuild>>,
    pending_rect: Option<PendingRect>,
    pending_view: Option<String>,
    display_mode: DisplayMode,
    panic_streak: u32,
    dirty: bool,
}

impl ViewportApp {
    fn new(parent_hwnd: isize, shared: Arc<SharedStatus>) -> Self {
        Self {
            parent_hwnd,
            shared,
            window: None,
            engine: None,
            scene: SceneId::PbrShowcase,
            cad_build: None,
            pending_rect: None,
            pending_view: None,
            display_mode: DisplayMode::ShadedWithEdges,
            panic_streak: 0,
            dirty: true,
        }
    }

    fn ensure_ready(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let created = std::panic::catch_unwind(AssertUnwindSafe(|| {
                self.create_window(event_loop)
            }));
            match created {
                Ok(Ok(())) => {}
                Ok(Err(err)) => {
                    set_error(&self.shared, err);
                    return;
                }
                Err(payload) => {
                    set_error(
                        &self.shared,
                        format!(
                            "viewport window creation panicked: {}",
                            panic_message(payload.as_ref())
                        ),
                    );
                    return;
                }
            }
        }
        if self.engine.is_none() && self.window.is_some() {
            self.rebuild_engine();
        }
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if self.window.is_some() {
            return Ok(());
        }
        let attributes = platform::attach_parent(
            Window::default_attributes()
                .with_title("3DExplorer Viewport")
                .with_decorations(false)
                .with_resizable(false)
                .with_visible(false)
                .with_inner_size(PhysicalSize::new(16u32, 16u32)),
            self.parent_hwnd,
        )?;
        let window = event_loop
            .create_window(attributes)
            .map_err(|err| format!("failed to create viewport child window: {err}"))?;
        if let Some(rect) = self.pending_rect {
            apply_window_rect(&window, rect);
        }
        window.request_redraw();
        self.window = Some(window);
        Ok(())
    }

    fn rebuild_engine(&mut self) {
        if self.panic_streak >= 2 {
            self.reset_scene_fallback();
        }
        match std::panic::catch_unwind(AssertUnwindSafe(|| self.install_engine())) {
            Ok(Ok(())) => {}
            Ok(Err(err)) => set_error(&self.shared, err),
            Err(payload) => {
                set_error(
                    &self.shared,
                    format!(
                        "viewport engine rebuild panicked: {}",
                        panic_message(payload.as_ref())
                    ),
                );
                self.engine = None;
                self.reset_scene_fallback();
                match std::panic::catch_unwind(AssertUnwindSafe(|| self.install_engine())) {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => set_error(&self.shared, err),
                    Err(payload) => {
                        self.engine = None;
                        set_error(
                            &self.shared,
                            format!(
                                "viewport engine rebuild failed: {}",
                                panic_message(payload.as_ref())
                            ),
                        );
                    }
                }
            }
        }
    }

    fn reset_scene_fallback(&mut self) {
        self.scene = SceneId::PbrShowcase;
        self.cad_build = None;
        self.pending_view = None;
        if let Ok(mut slot) = self.shared.cad.lock() {
            *slot = CadStatus::default();
        }
    }

    fn install_engine(&mut self) -> Result<(), String> {
        let Some(window) = self.window.as_ref() else {
            return Err("viewport window is not available".to_string());
        };
        let mut engine = Engine::new(window);
        let mode = self.display_mode;
        engine.set_display_mode(mode);
        set_string(&self.shared.display_mode, display_mode_name(mode));
        let adapter = engine.wgpu_device().adapter_info().name;
        set_string(&self.shared.adapter, &adapter);

        let pick_shared = Arc::clone(&self.shared);
        engine.on_pick = Some(Box::new(move |graph, node, point| {
            graph.clear_selection();
            graph.select(node);
            let text = format!(
                "node {node:?} @ {:.2}, {:.2}, {:.2}",
                point.x, point.y, point.z
            );
            set_string(&pick_shared.selection, &text);
        }));

        if let Some(build) = self.cad_build.as_ref() {
            cad::apply_cad_scene(&mut engine, build);
            sync_cad_status(&self.shared, build);
        } else {
            scenes::apply_scene(&mut engine, self.scene);
            sync_scene_status(&self.shared, self.scene, &engine);
        }

        if let Some(view) = self.pending_view.take() {
            let result = if let Some(build) = self.cad_build.as_ref() {
                cad::set_standard_view(&mut engine, build, &view)
            } else if let Some(preset) = view_preset(&view) {
                engine.set_view_preset(preset);
                Ok(())
            } else {
                Err(format!("unknown standard view: {view}"))
            };
            if let Err(err) = result {
                set_error(&self.shared, err);
            }
        }

        self.engine = Some(engine);
        self.dirty = true;
        self.shared.running.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn render_frame(&mut self) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let stats = engine.render();
        self.panic_streak = 0;
        self.shared.frame_count.fetch_add(1, Ordering::Relaxed);
        self.shared
            .triangles
            .store(stats.visible_triangles, Ordering::Relaxed);
        self.dirty = false;
    }

    fn recover_after_panic(&mut self, payload: &(dyn std::any::Any + Send)) {
        self.panic_streak = self.panic_streak.saturating_add(1);
        set_error(
            &self.shared,
            format!("viewport operation panicked: {}", panic_message(payload)),
        );
        self.engine = None;
        self.dirty = true;
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }

    fn handle_window_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {}
            WindowEvent::RedrawRequested => self.render_frame(),
            WindowEvent::Resized(size) => {
                if let Some(engine) = self.engine.as_mut() {
                    if size.width > 0 && size.height > 0 {
                        engine.resize(size.width, size.height);
                        self.shared.width.store(size.width, Ordering::Relaxed);
                        self.shared.height.store(size.height, Ordering::Relaxed);
                        self.dirty = true;
                    }
                }
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {}
            other => {
                if matches!(
                    &other,
                    WindowEvent::MouseInput {
                        state: winit::event::ElementState::Pressed,
                        button: winit::event::MouseButton::Left,
                        ..
                    }
                ) {
                    set_string(&self.shared.selection, "");
                }
                let mut needs_redraw = false;
                if let Some(engine) = self.engine.as_mut() {
                    let routed = engine.handle_window_event(&other, EventRouteOpts::default());
                    if routed.redraw || routed.camera_changed || routed.scene_consumed {
                        needs_redraw = true;
                    }
                }
                if needs_redraw {
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
        }
    }

    fn handle_user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Shutdown => event_loop.exit(),
            UserEvent::SetRect(rect) => {
                self.pending_rect = Some(rect);
                if let Some(window) = self.window.as_ref() {
                    apply_window_rect(window, rect);
                }
            }
            UserEvent::SetScene(scene) => {
                self.scene = scene;
                self.cad_build = None;
                self.pending_view = None;
                set_string(&self.shared.selection, "");
                if let Ok(mut slot) = self.shared.cad.lock() {
                    *slot = CadStatus::default();
                }
                let shared = Arc::clone(&self.shared);
                let mut redraw = false;
                if let Some(engine) = self.engine.as_mut() {
                    scenes::apply_scene(engine, scene);
                    sync_scene_status(&shared, scene, engine);
                    redraw = true;
                }
                if redraw {
                    self.dirty = true;
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
            UserEvent::SetCadBuild(build) => {
                self.cad_build = Some(Arc::clone(&build));
                self.pending_view = None;
                set_string(&self.shared.selection, "");
                let mut redraw = false;
                if let Some(engine) = self.engine.as_mut() {
                    cad::apply_cad_scene(engine, &build);
                    sync_cad_status(&self.shared, &build);
                    redraw = true;
                } else if let Ok(mut slot) = self.shared.cad.lock() {
                    *slot = cad::error_status(
                        &build.spec,
                        "viewport engine is not ready".to_string(),
                    );
                }
                if redraw {
                    self.dirty = true;
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
            UserEvent::ClearCad => {
                self.cad_build = None;
                self.pending_view = None;
                set_string(&self.shared.selection, "");
                if let Ok(mut slot) = self.shared.cad.lock() {
                    *slot = CadStatus::default();
                }
                if let Some(engine) = self.engine.as_mut() {
                    scenes::apply_scene(engine, self.scene);
                    sync_scene_status(&self.shared, self.scene, engine);
                    self.dirty = true;
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
            UserEvent::SetDisplayMode(mode) => {
                self.display_mode = mode;
                let shared = Arc::clone(&self.shared);
                let mut redraw = false;
                if let Some(engine) = self.engine.as_mut() {
                    if let Some(renderer) = engine.renderer.as_mut() {
                        renderer.set_display_mode(mode);
                    }
                    set_string(&shared.display_mode, display_mode_name(mode));
                    redraw = true;
                }
                if redraw {
                    self.dirty = true;
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
            UserEvent::ResetCamera => {
                self.pending_view = None;
                if let Some(engine) = self.engine.as_mut() {
                    if let Some(build) = self.cad_build.as_ref() {
                        cad::reset_cad_camera(engine, build);
                    } else {
                        scenes::reset_camera(engine, self.scene);
                    }
                    self.dirty = true;
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
            UserEvent::StandardView(view) => {
                self.pending_view = Some(view.clone());
                if let Some(engine) = self.engine.as_mut() {
                    let result = if let Some(build) = self.cad_build.as_ref() {
                        cad::set_standard_view(engine, build, &view)
                    } else if let Some(preset) = view_preset(&view) {
                        engine.set_view_preset(preset);
                        Ok(())
                    } else {
                        Err(format!("unknown standard view: {view}"))
                    };
                    if let Err(err) = result {
                        set_error(&self.shared, err);
                    } else {
                        self.pending_view = None;
                        self.dirty = true;
                        if let Some(window) = self.window.as_ref() {
                            window.request_redraw();
                        }
                    }
                }
            }
            UserEvent::Capture {
                width,
                height,
                reply,
            } => {
                let attempted = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    let Some(engine) = self.engine.as_mut() else {
                        return Err("viewport engine is not ready".to_string());
                    };
                    engine.render();
                    let dcs = engine.draw_calls().to_vec();
                    let Some(renderer) = engine.renderer.as_mut() else {
                        return Err("viewport renderer is not ready".to_string());
                    };
                    let (w, h, pixels) =
                        renderer.render_to_image(&dcs, &engine.world.graph, width, height);
                    let png = encode_png_rgba(w, h, &pixels)?;
                    Ok(CaptureFrame {
                        width: w,
                        height: h,
                        png,
                    })
                }));
                let result = match attempted {
                    Ok(result) => result,
                    Err(payload) => {
                        let message = format!(
                            "viewport capture panicked: {}",
                            panic_message(payload.as_ref())
                        );
                        self.engine = None;
                        self.dirty = true;
                        if let Some(window) = self.window.as_ref() {
                            window.request_redraw();
                        }
                        Err(message)
                    }
                };
                if let Err(err) = &result {
                    if let Ok(mut slot) = self.shared.error.lock() {
                        *slot = Some(err.clone());
                    }
                }
                let _ = reply.send(result);
            }
        }
    }
}

fn view_preset(view: &str) -> Option<ViewPreset> {
    match view {
        "top" => Some(ViewPreset::Top),
        "bottom" => Some(ViewPreset::Bottom),
        "front" => Some(ViewPreset::Front),
        "back" => Some(ViewPreset::Back),
        "left" => Some(ViewPreset::Left),
        "right" => Some(ViewPreset::Right),
        "iso" => Some(ViewPreset::Iso),
        _ => None,
    }
}

fn sync_scene_status(shared: &SharedStatus, scene: SceneId, engine: &Engine) {
    set_string(&shared.scene, scene.as_str());
    set_string(&shared.scene_title, scene.title());
    set_string(&shared.scene_source, scene.source());
    let mode = engine
        .renderer
        .as_ref()
        .map(|renderer| renderer.display_mode())
        .unwrap_or_default();
    set_string(&shared.display_mode, display_mode_name(mode));
}

fn sync_cad_status(shared: &SharedStatus, build: &CadBuild) {
    set_string(&shared.scene, &format!("cad_{}", build.kind));
    set_string(&shared.scene_title, &build.title);
    set_string(&shared.scene_source, &build.source);
    if let Ok(mut slot) = shared.cad.lock() {
        *slot = cad::status_from_build(build);
    }
}

fn apply_window_rect(window: &Window, rect: PendingRect) {
    window.set_outer_position(PhysicalPosition::new(rect.x, rect.y));
    let width = rect.width.max(1);
    let height = rect.height.max(1);
    let _ = window.request_inner_size(PhysicalSize::new(width, height));
    window.set_visible(rect.visible);
    if rect.visible {
        raise_child_window(window);
    }
    window.request_redraw();
}

#[cfg(target_os = "windows")]
fn raise_child_window(window: &Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        let hwnd = HWND(handle.hwnd.get() as *mut std::ffi::c_void);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn raise_child_window(_window: &Window) {}

impl ApplicationHandler<UserEvent> for ViewportApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.ensure_ready(event_loop);
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            if self.engine.is_none() && self.window.is_some() {
                self.rebuild_engine();
            }
            self.handle_window_event(event);
        }));
        if let Err(payload) = outcome {
            self.recover_after_panic(payload.as_ref());
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            self.ensure_ready(event_loop);
            self.handle_user_event(event_loop, event);
        }));
        if let Err(payload) = outcome {
            self.recover_after_panic(payload.as_ref());
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if self.engine.is_none() {
            return;
        }
        let continuous = self
            .engine
            .as_ref()
            .map(|engine| engine.continuous_redraw)
            .unwrap_or(false);
        if continuous || self.dirty {
            self.dirty = false;
            if let Some(window) = self.window.as_ref() {
                window.request_redraw();
            }
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.engine = None;
        self.window = None;
        self.shared.running.store(false, Ordering::Relaxed);
    }
}
