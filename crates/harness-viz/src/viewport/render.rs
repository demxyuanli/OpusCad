//! Render-thread event loop and viewport window management.

use std::panic::AssertUnwindSafe;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use harness_cad::{CadBuild, SelectionTarget};
use rc3d_core::geometry_spec::GeometrySpecResponseDocument;
use rc3d_core::{DisplayMode, NodeId};
use rc3d_engine_api::{Engine, EventRouteOpts};
use rc3d_scene::node_data::NodeData;
use rc3d_scene::SceneGraph;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::cad::{self, CadSceneTarget, CadStatus};
use crate::cad_refine::CadRefinementWorker;
use crate::display::display_mode_name;
use crate::platform;
use crate::scenes::{self, SceneId};

use super::{set_error, set_string, CaptureFrame, PendingRect, PublishedRevision, SharedStatus};

pub(super) enum UserEvent {
    SetRect(PendingRect),
    SetScene(SceneId),
    SetCadBuild {
        build: Arc<CadBuild>,
        reply: Sender<Result<PublishedRevision, String>>,
    },
    ClearCad,
    ClearSelection,
    SetDisplayMode(DisplayMode),
    ResetCamera,
    StandardView(String),
    Capture {
        width: u32,
        height: u32,
        reply: Sender<Result<CaptureFrame, String>>,
    },
    RefinementResponse(GeometrySpecResponseDocument),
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

fn clear_selection_shared(shared: &SharedStatus) {
    set_string(&shared.selection, "");
    if let Ok(mut slot) = shared.selection_target.lock() {
        *slot = None;
    }
}

fn face_id_for_triangle(graph: &SceneGraph, node: NodeId, tri_idx: u32) -> Option<u32> {
    let entry = graph.get(node)?;
    let NodeData::IndexedFaceSet(ifs) = &entry.data else {
        return None;
    };
    let spec = ifs.geometry_spec.as_ref()?;
    let offset = tri_idx.checked_mul(3)?;
    spec.parts
        .iter()
        .find(|part| {
            part.index_start <= offset
                && offset < part.index_start.saturating_add(part.index_count)
        })
        .map(|part| part.face_id)
}

fn camera_motion_active(engine: &Engine) -> bool {
    if engine.controller.walk_mode
        || engine.controller.is_flying()
        || engine.controller.is_smoothing()
    {
        return true;
    }
    engine.viewport_cameras.cameras.iter().any(|camera| {
        camera.controller.walk_mode
            || camera.controller.is_flying()
            || camera.controller.is_smoothing()
    })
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

    let worker_proxy = Arc::new(event_loop.create_proxy());
    let mut app = ViewportApp::new(parent_hwnd, Arc::clone(&shared), worker_proxy);
    if let Err(err) = event_loop.run_app(&mut app) {
        set_error(&shared, format!("viewport event loop exited with error: {err}"));
    }
}

struct ViewportApp {
    parent_hwnd: isize,
    shared: Arc<SharedStatus>,
    proxy: Arc<EventLoopProxy<UserEvent>>,
    window: Option<Window>,
    engine: Option<Engine>,
    scene: SceneId,
    cad_build: Option<Arc<CadBuild>>,
    build_slot: Arc<Mutex<Option<Arc<CadBuild>>>>,
    cad_refiner: Option<CadRefinementWorker>,
    refine_redraws: u32,
    refine_settle_frames: u32,
    pending_rect: Option<PendingRect>,
    pending_view: Option<String>,
    display_mode: DisplayMode,
    panic_streak: u32,
    dirty: bool,
}

impl ViewportApp {
    fn new(
        parent_hwnd: isize,
        shared: Arc<SharedStatus>,
        proxy: Arc<EventLoopProxy<UserEvent>>,
    ) -> Self {
        Self {
            parent_hwnd,
            shared,
            proxy,
            window: None,
            engine: None,
            scene: SceneId::PbrShowcase,
            cad_build: None,
            build_slot: Arc::new(Mutex::new(None)),
            cad_refiner: None,
            refine_redraws: 0,
            refine_settle_frames: 2,
            pending_rect: None,
            pending_view: None,
            display_mode: DisplayMode::ShadedWithEdges,
            panic_streak: 0,
            dirty: true,
        }
    }

    fn stop_cad_refinement(&mut self) {
        self.cad_refiner = None;
        self.refine_redraws = 0;
    }

    fn schedule_refinement_redraws(&mut self) {
        if self.cad_refiner.is_some() {
            let frames = self.refine_settle_frames.saturating_add(2).max(2);
            self.refine_redraws = self.refine_redraws.max(frames);
        }
    }

    fn start_cad_refinement(&mut self, target: CadSceneTarget) {
        self.cad_refiner = None;
        let proxy = Arc::clone(&self.proxy);
        let metrics = Arc::clone(&self.shared.refinement);
        let worker = match CadRefinementWorker::spawn(target.base.clone(), metrics, move |response| {
            let _ = proxy.send_event(UserEvent::RefinementResponse(response));
        }) {
            Ok(worker) => worker,
            Err(err) => {
                set_error(&self.shared, err);
                return;
            }
        };
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let settle_frames = {
            let runtime = engine.geometry_refinement_mut();
            runtime.bind_async(target.node);
            runtime.invalidate_views();
            runtime.settle_frames()
        };
        self.refine_settle_frames = settle_frames;
        self.cad_refiner = Some(worker);
        self.schedule_refinement_redraws();
    }

    fn take_and_dispatch_requests(&mut self) {
        let requests = self
            .engine
            .as_mut()
            .map(|engine| engine.take_refinement_requests())
            .unwrap_or_default();
        if requests.is_empty() {
            return;
        }
        if let Some(worker) = self.cad_refiner.as_ref() {
            worker.dispatch(requests);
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
                .with_title("OpusCAD Viewport")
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
        if let Ok(mut slot) = self.build_slot.lock() {
            *slot = None;
        }
        clear_selection_shared(&self.shared);
        self.stop_cad_refinement();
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
        let build_slot = Arc::clone(&self.build_slot);
        engine.pick_mode = rc3d_actions::PickMode::Face;
        engine.on_pick_hit = Some(Box::new(move |graph, hit| {
            graph.clear_selection();
            graph.select(hit.node);
            let target = hit.face_index.and_then(|tri_idx| {
                let face_id = face_id_for_triangle(graph, hit.node, tri_idx)?;
                let build = build_slot.lock().ok().and_then(|slot| slot.clone())?;
                Some(SelectionTarget::face(
                    &build.document_id,
                    build.revision_id,
                    &format!("node:{:?}", hit.node),
                    face_id,
                    [
                        hit.point.x as f64,
                        hit.point.y as f64,
                        hit.point.z as f64,
                    ],
                    [
                        hit.normal.x as f64,
                        hit.normal.y as f64,
                        hit.normal.z as f64,
                    ],
                    None,
                ))
            });
            match target {
                Some(selection) => {
                    set_string(&pick_shared.selection, &selection.describe());
                    if let Ok(mut slot) = pick_shared.selection_target.lock() {
                        *slot = Some(selection);
                    }
                }
                None => clear_selection_shared(&pick_shared),
            }
        }));

        let cad_target = if let Some(build) = self.cad_build.as_ref() {
            let target = cad::apply_cad_scene(&mut engine, build);
            sync_cad_status(&self.shared, build);
            Some(target)
        } else {
            scenes::apply_scene(&mut engine, self.scene);
            sync_scene_status(&self.shared, self.scene, &engine);
            None
        };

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
        self.stop_cad_refinement();
        if let Some(target) = cad_target {
            self.start_cad_refinement(target);
        }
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
        self.take_and_dispatch_requests();
        if self.refine_redraws > 0 {
            self.refine_redraws -= 1;
            self.dirty = true;
        } else {
            self.dirty = false;
        }
    }

    fn recover_after_panic(&mut self, payload: &(dyn std::any::Any + Send)) {
        self.panic_streak = self.panic_streak.saturating_add(1);
        set_error(
            &self.shared,
            format!("viewport operation panicked: {}", panic_message(payload)),
        );
        self.stop_cad_refinement();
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
                let mut resized = false;
                if let Some(engine) = self.engine.as_mut() {
                    if size.width > 0 && size.height > 0 {
                        engine.resize(size.width, size.height);
                        self.shared.width.store(size.width, Ordering::Relaxed);
                        self.shared.height.store(size.height, Ordering::Relaxed);
                        self.dirty = true;
                        resized = true;
                    }
                }
                if resized {
                    self.schedule_refinement_redraws();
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
                    clear_selection_shared(&self.shared);
                }
                let mut needs_redraw = false;
                let mut camera_changed = false;
                if let Some(engine) = self.engine.as_mut() {
                    let routed = engine.handle_window_event(&other, EventRouteOpts::default());
                    if routed.redraw || routed.camera_changed || routed.scene_consumed {
                        needs_redraw = true;
                    }
                    camera_changed = routed.camera_changed;
                }
                if camera_changed {
                    self.schedule_refinement_redraws();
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
                if let Ok(mut slot) = self.build_slot.lock() {
                    *slot = None;
                }
                self.stop_cad_refinement();
                self.pending_view = None;
                clear_selection_shared(&self.shared);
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
            UserEvent::SetCadBuild { build, reply } => {
                let applied_doc = self
                    .shared
                    .applied_document_id
                    .lock()
                    .map(|value| value.clone())
                    .unwrap_or_default();
                let applied_rev = self.shared.applied_revision.load(Ordering::Relaxed);
                let stale = !build.document_id.is_empty()
                    && applied_doc == build.document_id
                    && build.revision_id < applied_rev;
                if stale {
                    let _ = reply.send(Err(format!(
                        "stale viewport publish: revision {} is older than applied revision {applied_rev}",
                        build.revision_id
                    )));
                } else {
                    self.cad_build = Some(Arc::clone(&build));
                    if let Ok(mut slot) = self.build_slot.lock() {
                        *slot = Some(Arc::clone(&build));
                    }
                    self.stop_cad_refinement();
                    self.pending_view = None;
                    clear_selection_shared(&self.shared);
                    let mut target = None;
                    let mut redraw = false;
                    let mut result = Ok(PublishedRevision {
                        document_id: build.document_id.clone(),
                        revision_id: build.revision_id,
                    });
                    if let Some(engine) = self.engine.as_mut() {
                        target = Some(cad::apply_cad_scene(engine, &build));
                        sync_cad_status(&self.shared, &build);
                        redraw = true;
                    } else {
                        if let Ok(mut slot) = self.shared.cad.lock() {
                            *slot = cad::error_status(
                                &build.spec,
                                "viewport engine is not ready".to_string(),
                            );
                        }
                        result = Err("viewport engine is not ready".to_string());
                    }
                    if result.is_ok() {
                        if !build.document_id.is_empty() {
                            set_string(&self.shared.applied_document_id, &build.document_id);
                            self.shared
                                .applied_revision
                                .store(build.revision_id, Ordering::Relaxed);
                        }
                    }
                    if let Some(target) = target {
                        self.start_cad_refinement(target);
                    }
                    if redraw {
                        self.dirty = true;
                        if let Some(window) = self.window.as_ref() {
                            window.request_redraw();
                        }
                    }
                    let _ = reply.send(result);
                }
            }
            UserEvent::ClearCad => {
                self.cad_build = None;
                if let Ok(mut slot) = self.build_slot.lock() {
                    *slot = None;
                }
                self.stop_cad_refinement();
                self.pending_view = None;
                clear_selection_shared(&self.shared);
                set_string(&self.shared.applied_document_id, "");
                self.shared.applied_revision.store(0, Ordering::Relaxed);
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
            UserEvent::ClearSelection => {
                clear_selection_shared(&self.shared);
                if let Some(engine) = self.engine.as_mut() {
                    engine.world_mut().graph.clear_selection();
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
                self.schedule_refinement_redraws();
            }
            UserEvent::StandardView(view) => {
                self.pending_view = Some(view.clone());
                let mut applied = false;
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
                        applied = true;
                    }
                }
                if applied {
                    self.schedule_refinement_redraws();
                }
            }
            UserEvent::Capture {
                width,
                height,
                reply,
            } => self.handle_capture(width, height, reply),
            UserEvent::RefinementResponse(response) => {
                let mut applied = false;
                if let Some(engine) = self.engine.as_mut() {
                    let outcome = engine.submit_refinement_response(response);
                    applied = outcome.is_applied();
                }
                if applied {
                    self.dirty = true;
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
            }
        }
    }
}

mod capture;
mod sync;

use sync::{apply_window_rect, sync_cad_status, sync_scene_status, view_preset};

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

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.engine.is_none() {
            return;
        }
        let continuous = self
            .engine
            .as_ref()
            .map(|engine| engine.continuous_redraw || camera_motion_active(engine))
            .unwrap_or(false);
        if continuous {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);
        }
        if continuous || self.dirty {
            self.dirty = false;
            if let Some(window) = self.window.as_ref() {
                window.request_redraw();
            }
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.stop_cad_refinement();
        self.engine = None;
        self.window = None;
        self.shared.running.store(false, Ordering::Relaxed);
    }
}