//! Kernel worker process boundary and IPC protocol.
//!
//! The worker owns kernel handles (B-Rep shapes and tessellation) inside a
//! separate process. The host exchanges only serializable JSON requests and
//! results over stdin/stdout and can terminate or respawn the worker when it
//! hangs or crashes.

use std::env;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::document::CadDocument;
use crate::io::{deserialize_shape_brep, import_shape_in_unit, serialize_shape_brep, ImportFormat};
use crate::model::{build_from_shape, BuildMeta, CadBuild, CadMesh, CadPartRange};
use crate::spec::{CadKind, CadSpec};
use crate::unit::Unit;
use crate::verify::VerificationReport;

pub const WORKER_ARG: &str = "--kernel-worker";
const POLL_SLICE_MS: u64 = 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum WorkerRequest {
    Ping { id: u64 },
    Import {
        id: u64,
        path: String,
        format: Option<String>,
        unit: String,
        deflection: f64,
    },
    DebugSleep { id: u64, millis: u64 },
    Shutdown { id: u64 },
}

impl WorkerRequest {
    pub fn id(&self) -> u64 {
        match self {
            Self::Ping { id }
            | Self::Import { id, .. }
            | Self::DebugSleep { id, .. }
            | Self::Shutdown { id } => *id,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkerImportResult {
    pub kind: String,
    pub title: String,
    pub source: String,
    pub label: String,
    pub format: Option<String>,
    pub face_count: usize,
    pub edge_count: usize,
    pub vertex_count: usize,
    pub source_bytes: u64,
    pub source_sha256: String,
    pub unit: Unit,
    pub deflection: f64,
    pub brep: String,
    pub mesh: CadMesh,
    pub parts: Vec<CadPartRange>,
    pub wireframe: Vec<Vec<[f32; 3]>>,
    pub volume: f64,
    pub surface_area: f64,
    pub bbox_min: [f32; 3],
    pub bbox_max: [f32; 3],
    pub verification: VerificationReport,
}

impl WorkerImportResult {
    pub fn to_build_with_shape(&self, shape: crate::TopoShape) -> CadBuild {
        let mut spec = CadSpec::for_kind(CadKind::Box);
        spec.deflection = self.deflection;
        CadBuild {
            spec,
            kind: self.kind.clone(),
            title: self.title.clone(),
            source: self.source.clone(),
            label: self.label.clone(),
            shape,
            mesh: self.mesh.clone(),
            parts: self.parts.clone(),
            wireframe: self.wireframe.clone(),
            volume: self.volume,
            surface_area: self.surface_area,
            bbox_min: self.bbox_min,
            bbox_max: self.bbox_max,
            face_count: self.face_count,
            edge_count: self.edge_count,
            vertex_count: self.vertex_count,
            verification: self.verification.clone(),
            document_id: String::new(),
            revision_id: 0,
            unit: self.unit,
        }
    }

    pub fn to_build(&self) -> Result<CadBuild, String> {
        let shape = deserialize_shape_brep(&self.brep)?;
        Ok(self.to_build_with_shape(shape))
    }

    pub fn to_document(
        &self,
        stored_path: Option<String>,
        format: Option<ImportFormat>,
    ) -> Result<CadDocument, String> {
        CadDocument::from_worker_import(self, stored_path, format)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum WorkerResult {
    Pong,
    Import(WorkerImportResult),
    Slept,
    Shutdown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkerResponse {
    pub id: u64,
    pub elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<WorkerResult>,
}

fn execute_import(
    path: &str,
    format: Option<String>,
    unit: &str,
    deflection: f64,
) -> Result<WorkerImportResult, String> {
    let parsed_format = match format.as_deref() {
        Some(text) => Some(
            ImportFormat::parse(text)
                .ok_or_else(|| format!("format_error: unknown import format: {text}"))?,
        ),
        None => None,
    };
    let unit = Unit::parse(unit)?;
    let imported = import_shape_in_unit(Path::new(path), parsed_format, unit)?;
    let mut spec = CadSpec::for_kind(CadKind::Box);
    spec.deflection = deflection;
    let meta = BuildMeta {
        kind: imported.kind.clone(),
        title: imported.title.clone(),
        source: imported.source.clone(),
        label: imported.label.clone(),
    };
    let build = build_from_shape(&imported.shape, &spec, meta)?;
    let brep = serialize_shape_brep(&imported.shape);
    Ok(WorkerImportResult {
        kind: imported.kind,
        title: imported.title,
        source: imported.source,
        label: imported.label,
        format: parsed_format.map(|value| value.as_str().to_string()),
        face_count: imported.face_count,
        edge_count: imported.edge_count,
        vertex_count: imported.vertex_count,
        source_bytes: imported.source_bytes,
        source_sha256: imported.source_sha256,
        unit,
        deflection,
        brep,
        mesh: build.mesh,
        parts: build.parts,
        wireframe: build.wireframe,
        volume: build.volume,
        surface_area: build.surface_area,
        bbox_min: build.bbox_min,
        bbox_max: build.bbox_max,
        verification: build.verification,
    })
}

fn handle_request(request: WorkerRequest) -> Result<Option<WorkerResult>, String> {
    match request {
        WorkerRequest::Ping { .. } => Ok(Some(WorkerResult::Pong)),
        WorkerRequest::DebugSleep { millis, .. } => {
            thread::sleep(Duration::from_millis(millis));
            Ok(Some(WorkerResult::Slept))
        }
        WorkerRequest::Shutdown { .. } => Ok(Some(WorkerResult::Shutdown)),
        WorkerRequest::Import {
            path,
            format,
            unit,
            deflection,
            ..
        } => {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                execute_import(&path, format, &unit, deflection)
            }));
            match outcome {
                Ok(result) => result.map(|value| Some(WorkerResult::Import(value))),
                Err(_) => Err("geometry_error: kernel worker panicked".to_string()),
            }
        }
    }
}

/// Runs the blocking newline-delimited JSON worker loop on stdio.
pub fn run_worker_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    let reader = BufReader::new(stdin.lock());
    for line in reader.lines() {
        let line = line.map_err(|err| format!("worker_ipc_error: {err}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let request: WorkerRequest = serde_json::from_str(trimmed)
            .map_err(|err| format!("worker_protocol_error: {err}"))?;
        let id = request.id();
        let is_shutdown = matches!(request, WorkerRequest::Shutdown { .. });
        let started = Instant::now();
        let (result, error) = match handle_request(request) {
            Ok(result) => (result, None),
            Err(err) => (None, Some(err)),
        };
        let response = WorkerResponse {
            id,
            elapsed_ms: started.elapsed().as_millis() as u64,
            error,
            result,
        };
        let text = serde_json::to_string(&response)
            .map_err(|err| format!("worker_protocol_error: {err}"))?;
        writeln!(writer, "{text}").map_err(|err| format!("worker_ipc_error: {err}"))?;
        writer
            .flush()
            .map_err(|err| format!("worker_ipc_error: {err}"))?;
        if is_shutdown {
            break;
        }
    }
    Ok(())
}

type ResponseRx = Receiver<Result<WorkerResponse, String>>;

pub struct KernelWorker {
    executable: PathBuf,
    worker_arg: String,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    rx: Option<ResponseRx>,
    pid: Option<u32>,
    next_id: u64,
    last_terminate_ms: u128,
    last_spawn_ms: u128,
}

impl KernelWorker {
    pub fn spawn_default() -> Result<Self, String> {
        let (executable, worker_arg) = match env::var("OPUSCAD_KERNEL_WORKER_EXE") {
            Ok(value) if !value.trim().is_empty() => (
                PathBuf::from(value),
                env::var("OPUSCAD_KERNEL_WORKER_ARG").unwrap_or_else(|_| WORKER_ARG.to_string()),
            ),
            _ => (
                env::current_exe().map_err(|err| format!("worker_spawn_error: {err}"))?,
                WORKER_ARG.to_string(),
            ),
        };
        Self::spawn(executable, worker_arg)
    }

    pub fn spawn(executable: PathBuf, worker_arg: String) -> Result<Self, String> {
        let mut worker = Self {
            executable,
            worker_arg,
            child: None,
            stdin: None,
            rx: None,
            pid: None,
            next_id: 1,
            last_terminate_ms: 0,
            last_spawn_ms: 0,
        };
        worker.spawn_process()?;
        Ok(worker)
    }

    fn spawn_process(&mut self) -> Result<(), String> {
        let started = Instant::now();
        let mut child = Command::new(&self.executable)
            .arg(&self.worker_arg)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| {
                format!(
                    "worker_spawn_error: failed to spawn '{}': {err}",
                    self.executable.display()
                )
            })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "worker_spawn_error: missing stdin pipe".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "worker_spawn_error: missing stdout pipe".to_string())?;
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("kernel-worker-reader".to_string())
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                loop {
                    let mut line = String::new();
                    match reader.read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            let trimmed = line.trim();
                            if trimmed.is_empty() {
                                continue;
                            }
                            let parsed = serde_json::from_str::<WorkerResponse>(trimmed)
                                .map_err(|err| format!("worker_protocol_error: {err}"));
                            if tx.send(parsed).is_err() {
                                break;
                            }
                        }
                        Err(err) => {
                            let _ = tx.send(Err(format!("worker_ipc_error: {err}")));
                            break;
                        }
                    }
                }
            })
            .map_err(|err| {
                format!("worker_spawn_error: failed to start reader thread: {err}")
            })?;
        self.pid = Some(child.id());
        self.child = Some(child);
        self.stdin = Some(stdin);
        self.rx = Some(rx);
        self.last_spawn_ms = started.elapsed().as_millis();
        Ok(())
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn is_alive(&mut self) -> bool {
        let alive = match self.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        };
        if !alive {
            self.clear_handles();
        }
        alive
    }

    pub fn last_terminate_ms(&self) -> u128 {
        self.last_terminate_ms
    }

    pub fn last_spawn_ms(&self) -> u128 {
        self.last_spawn_ms
    }

    fn clear_handles(&mut self) {
        self.child = None;
        self.stdin = None;
        self.rx = None;
        self.pid = None;
    }

    fn ensure_alive(&mut self) -> Result<(), String> {
        if self.child.is_some() && self.is_alive() {
            return Ok(());
        }
        if self.child.is_some() {
            let _ = self.terminate();
        }
        self.spawn_process()
    }

    /// Terminates the child process and waits for it to exit within 2 seconds.
    pub fn terminate(&mut self) -> Result<Duration, String> {
        let started = Instant::now();
        let Some(mut child) = self.child.take() else {
            self.clear_handles();
            self.last_terminate_ms = 0;
            return Ok(Duration::ZERO);
        };
        let _ = child.kill();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut exited = false;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => {
                    exited = true;
                    break;
                }
                Ok(None) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(10));
                }
                _ => break,
            }
        }
        if !exited {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.clear_handles();
        let elapsed = started.elapsed();
        self.last_terminate_ms = elapsed.as_millis();
        Ok(elapsed)
    }

    /// Restarts a crashed or terminated worker and returns the recovery time.
    pub fn restart(&mut self) -> Result<Duration, String> {
        let started = Instant::now();
        if self.child.is_some() {
            let _ = self.terminate();
        }
        self.spawn_process()?;
        Ok(started.elapsed())
    }

    fn next_request_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    pub fn ping<F>(&mut self, timeout: Duration, check_cancel: F) -> Result<u64, String>
    where
        F: FnMut() -> Result<(), String>,
    {
        let id = self.next_request_id();
        let request = WorkerRequest::Ping { id };
        let response = self.exchange(request, id, timeout, check_cancel)?;
        match response.result {
            Some(WorkerResult::Pong) => Ok(response.elapsed_ms),
            _ => Err("worker_protocol_error: unexpected ping response".to_string()),
        }
    }

    pub fn debug_sleep<F>(
        &mut self,
        millis: u64,
        timeout: Duration,
        check_cancel: F,
    ) -> Result<(), String>
    where
        F: FnMut() -> Result<(), String>,
    {
        let id = self.next_request_id();
        let request = WorkerRequest::DebugSleep { id, millis };
        let response = self.exchange(request, id, timeout, check_cancel)?;
        match response.result {
            Some(WorkerResult::Slept) => Ok(()),
            _ => Err("worker_protocol_error: unexpected sleep response".to_string()),
        }
    }

    pub fn import<F>(
        &mut self,
        path: &Path,
        format: Option<ImportFormat>,
        unit: Unit,
        deflection: f64,
        timeout: Duration,
        check_cancel: F,
    ) -> Result<WorkerImportResult, String>
    where
        F: FnMut() -> Result<(), String>,
    {
        let id = self.next_request_id();
        let path_text = path
            .to_str()
            .ok_or_else(|| "format_error: import path is not valid UTF-8".to_string())?
            .to_string();
        let request = WorkerRequest::Import {
            id,
            path: path_text,
            format: format.map(|value| value.as_str().to_string()),
            unit: unit.as_str().to_string(),
            deflection,
        };
        let response = self.exchange(request, id, timeout, check_cancel)?;
        match response.result {
            Some(WorkerResult::Import(result)) => Ok(result),
            _ => Err("worker_protocol_error: unexpected import response".to_string()),
        }
    }

    fn exchange<F>(
        &mut self,
        request: WorkerRequest,
        id: u64,
        timeout: Duration,
        mut check_cancel: F,
    ) -> Result<WorkerResponse, String>
    where
        F: FnMut() -> Result<(), String>,
    {
        self.ensure_alive()?;
        let line = serde_json::to_string(&request)
            .map_err(|err| format!("worker_protocol_error: {err}"))?;
        let write_result = {
            let stdin = self
                .stdin
                .as_mut()
                .ok_or_else(|| "worker_ipc_error: stdin unavailable".to_string())?;
            stdin
                .write_all(format!("{line}\n").as_bytes())
                .and_then(|_| stdin.flush())
        };
        if let Err(err) = write_result {
            let _ = self.terminate();
            return Err(format!("worker_ipc_error: failed to write request: {err}"));
        }
        let deadline = Instant::now() + timeout;
        let rx = self
            .rx
            .as_ref()
            .ok_or_else(|| "worker_ipc_error: response channel unavailable".to_string())?;
        loop {
            let now = Instant::now();
            if now >= deadline {
                let killed_ms = self.terminate().map(|value| value.as_millis()).unwrap_or(0);
                return Err(format!(
                    "worker_timeout: kernel worker exceeded {} ms; terminated in {killed_ms} ms",
                    timeout.as_millis()
                ));
            }
            let remaining = deadline.saturating_duration_since(now);
            let wait = remaining.min(Duration::from_millis(POLL_SLICE_MS));
            match rx.recv_timeout(wait) {
                Ok(Ok(response)) => {
                    if response.id != id {
                        return Err(format!(
                            "worker_protocol_error: response id {} does not match request id {id}",
                            response.id
                        ));
                    }
                    if let Some(error) = response.error {
                        return Err(error);
                    }
                    return Ok(response);
                }
                Ok(Err(err)) => {
                    let _ = self.terminate();
                    return Err(err);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if let Err(cancel) = check_cancel() {
                        let _ = self.terminate();
                        return Err(cancel);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let _ = self.terminate();
                    return Err("worker_crashed: kernel worker disconnected".to_string());
                }
            }
        }
    }
}

impl Drop for KernelWorker {
    fn drop(&mut self) {
        if self.child.is_some() {
            let _ = self.terminate();
        }
    }
}

#[derive(Serialize)]
struct GeometryDigest<'a> {
    positions: &'a [[f32; 3]],
    normals: &'a [[f32; 3]],
    indices: &'a [u32],
    triangles: usize,
    parts: &'a [CadPartRange],
    wireframe: &'a [Vec<[f32; 3]>],
    volume_bits: u64,
    surface_area_bits: u64,
    bbox_min_bits: [u32; 3],
    bbox_max_bits: [u32; 3],
    verification: String,
}

fn geometry_digest_hex(
    mesh: &CadMesh,
    parts: &[CadPartRange],
    wireframe: &[Vec<[f32; 3]>],
    volume: f64,
    surface_area: f64,
    bbox_min: [f32; 3],
    bbox_max: [f32; 3],
    verification: Option<&VerificationReport>,
) -> String {
    let verified = verification
        .and_then(|report| serde_json::to_string(report).ok())
        .unwrap_or_default();
    let digest = GeometryDigest {
        positions: &mesh.positions,
        normals: &mesh.normals,
        indices: &mesh.indices,
        triangles: mesh.triangles,
        parts,
        wireframe,
        volume_bits: volume.to_bits(),
        surface_area_bits: surface_area.to_bits(),
        bbox_min_bits: bbox_min.map(f32::to_bits),
        bbox_max_bits: bbox_max.map(f32::to_bits),
        verification: verified,
    };
    let bytes = serde_json::to_vec(&digest).unwrap_or_default();
    crate::io::sha256_hex(&bytes)
}

/// Stable hash of the geometry fields that must be identical across IPC.
pub fn build_geometry_digest(build: &CadBuild) -> String {
    geometry_digest_hex(
        &build.mesh,
        &build.parts,
        &build.wireframe,
        build.volume,
        build.surface_area,
        build.bbox_min,
        build.bbox_max,
        Some(&build.verification),
    )
}

pub fn worker_geometry_digest(result: &WorkerImportResult) -> String {
    geometry_digest_hex(
        &result.mesh,
        &result.parts,
        &result.wireframe,
        result.volume,
        result.surface_area,
        result.bbox_min,
        result.bbox_max,
        Some(&result.verification),
    )
}
