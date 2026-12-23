use std::path::PathBuf;
use std::time::{Duration, Instant};

use harness_cad::worker::{
    build_geometry_digest, worker_geometry_digest, KernelWorker,
};
use harness_cad::{import_shape_in_unit, CadDocument, ImportFormat, Unit};

fn worker_exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_opuscad-kernel-worker"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("data")
        .join("occ")
        .join(name)
}

fn spawn_worker() -> KernelWorker {
    KernelWorker::spawn(worker_exe(), "--kernel-worker".to_string()).expect("spawn worker")
}

#[test]
fn worker_ping_latency_p95_within_budget() {
    let mut worker = spawn_worker();
    let _ = worker
        .ping(Duration::from_secs(5), || Ok(()))
        .expect("warmup ping");
    let mut samples = Vec::new();
    for _ in 0..20 {
        let started = Instant::now();
        worker
            .ping(Duration::from_secs(5), || Ok(()))
            .expect("ping");
        samples.push(started.elapsed().as_millis());
    }
    samples.sort_unstable();
    let p95 = samples[((samples.len() as f64 * 0.95).ceil() as usize).saturating_sub(1)];
    eprintln!("worker ping p95 = {p95} ms (samples {samples:?})");
    assert!(p95 <= 50, "ping p95 {p95} ms exceeds 50 ms budget");
}

#[test]
fn worker_kill_and_restart_within_two_seconds() {
    let mut worker = spawn_worker();
    let started = Instant::now();
    let result = worker.debug_sleep(10_000, Duration::from_secs(10), || {
        if started.elapsed() >= Duration::from_millis(80) {
            Err("cancelled: spike cancel".to_string())
        } else {
            Ok(())
        }
    });
    let cancel_elapsed = started.elapsed();
    assert!(result.is_err());
    assert!(result.unwrap_err().starts_with("cancelled:"));
    assert!(
        cancel_elapsed <= Duration::from_secs(2),
        "cancel take {cancel_elapsed:?}"
    );
    assert!(
        worker.last_terminate_ms() <= 2_000,
        "terminate took {} ms",
        worker.last_terminate_ms()
    );
    assert!(!worker.is_alive());

    let restart_started = Instant::now();
    let recovery = worker.restart().expect("restart worker");
    let restart_elapsed = restart_started.elapsed();
    eprintln!(
        "worker terminate = {} ms, cancel wall = {} ms, restart = {} ms",
        worker.last_terminate_ms(),
        cancel_elapsed.as_millis(),
        restart_elapsed.as_millis()
    );
    assert!(recovery <= Duration::from_secs(2));
    assert!(restart_elapsed <= Duration::from_secs(2));
    assert_eq!(
        worker
            .ping(Duration::from_secs(5), || Ok(()))
            .expect("ping after restart")
            <= 50,
        true
    );
}

#[test]
fn worker_import_matches_in_process_geometry() {
    let path = fixture("a3n00.stp");
    let format = Some(ImportFormat::Step);
    let deflection = 0.1;
    let unit = Unit::Millimeter;

    let direct_started = Instant::now();
    let imported = import_shape_in_unit(&path, format, unit).expect("direct import");
    let direct_document = CadDocument::from_import_in_unit(
        imported,
        deflection,
        Some("a3n00.stp".to_string()),
        format,
        unit,
    )
    .expect("direct document");
    let direct_build = direct_document.to_build().expect("direct build");
    let direct_elapsed = direct_started.elapsed();

    let mut worker = spawn_worker();
    let _ = worker
        .ping(Duration::from_secs(5), || Ok(()))
        .expect("warmup ping");
    let worker_started = Instant::now();
    let result = worker
        .import(
            &path,
            format,
            unit,
            deflection,
            Duration::from_secs(120),
            || Ok(()),
        )
        .expect("worker import");
    let worker_elapsed = worker_started.elapsed();
    let worker_document = result
        .to_document(Some("a3n00.stp".to_string()), format)
        .expect("worker document");
    let worker_doc_build = worker_document.to_build().expect("worker doc build");

    let direct_digest = build_geometry_digest(&direct_build);
    let worker_digest = worker_geometry_digest(&result);
    let worker_doc_digest = build_geometry_digest(&worker_doc_build);
    eprintln!(
        "worker import direct = {} ms, worker = {} ms, overhead = {:.2}%",
        direct_elapsed.as_millis(),
        worker_elapsed.as_millis(),
        (worker_elapsed.as_secs_f64() / direct_elapsed.as_secs_f64() - 1.0) * 100.0
    );
    assert_eq!(direct_digest, worker_digest);
    assert_eq!(direct_digest, worker_doc_digest);
    assert_eq!(direct_build.mesh.positions.len(), result.mesh.positions.len());
}
