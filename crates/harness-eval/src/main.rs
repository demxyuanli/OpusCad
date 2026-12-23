//! Command line runner for the OpusCAD CAD agent benchmark.

use std::env;
use std::path::PathBuf;

use harness_eval::{
    compare_e2e_report, compare_reports, run_benchmark, run_fault_suite, run_import_matrix,
    run_live_e2e, run_scripted_e2e, run_security_suite, run_selection_suite,
    run_sketch_entities_suite, run_visual_suite, BenchmarkReport, E2eBaseline, E2eRunReport,
    FaultReport, ImportMatrixReport, SecurityReport, SelectionReport, SketchEntityReport,
    VisualReport, E2E_SUITE_LIVE, E2E_SUITE_SCRIPTED,
};

fn main() {
    if env::args().skip(1).any(|arg| arg == "--mcp-echo-server") {
        if let Err(err) = harness_plugin::serve_stdio_echo() {
            eprintln!("harness-eval: mcp echo server failed: {err}");
            std::process::exit(2);
        }
        return;
    }
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(err) => {
            eprintln!("harness-eval: {err}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<bool, String> {
    let mut args = env::args().skip(1);
    let mut report_path: Option<PathBuf> = None;
    let mut baseline_path: Option<PathBuf> = None;
    let mut update_baseline: Option<PathBuf> = None;
    let mut drift_report_path: Option<PathBuf> = None;
    let mut import_matrix = false;
    let mut import_matrix_dir: Option<PathBuf> = None;
    let mut import_matrix_report: Option<PathBuf> = None;
    let mut allow_missing_import_samples = false;
    let mut e2e_suite: Option<String> = None;
    let mut e2e_baseline: Option<PathBuf> = None;
    let mut e2e_report: Option<PathBuf> = None;
    let mut e2e_update_baseline: Option<PathBuf> = None;
    let mut e2e_repeats: Option<u32> = None;
    let mut fault_suite = false;
    let mut fault_report_path: Option<PathBuf> = None;
    let mut visual_suite = false;
    let mut visual_report_path: Option<PathBuf> = None;
    let mut selection_suite = false;
    let mut selection_report_path: Option<PathBuf> = None;
    let mut sketch_entities_suite = false;
    let mut sketch_entities_report_path: Option<PathBuf> = None;
    let mut security_suite = false;
    let mut security_report_path: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--e2e-suite" => {
                let value = args
                    .next()
                    .ok_or_else(|| "missing value for --e2e-suite".to_string())?;
                e2e_suite = Some(value);
            }
            "--e2e-baseline" => e2e_baseline = Some(next_path(&mut args, "--e2e-baseline")?),
            "--e2e-report" => e2e_report = Some(next_path(&mut args, "--e2e-report")?),
            "--e2e-update-baseline" => {
                e2e_update_baseline = Some(next_path(&mut args, "--e2e-update-baseline")?)
            }
            "--e2e-repeats" => {
                let raw = args
                    .next()
                    .ok_or_else(|| "missing value for --e2e-repeats".to_string())?;
                let parsed = raw
                    .parse::<u32>()
                    .ok()
                    .filter(|value| *value >= 1)
                    .ok_or_else(|| format!("--e2e-repeats must be a positive integer, got '{raw}'"))?;
                e2e_repeats = Some(parsed);
            }
            "--report" => report_path = Some(next_path(&mut args, "--report")?),
            "--baseline" => baseline_path = Some(next_path(&mut args, "--baseline")?),
            "--update-baseline" => update_baseline = Some(next_path(&mut args, "--update-baseline")?),
            "--drift-report" => {
                drift_report_path = Some(next_path(&mut args, "--drift-report")?)
            }
            "--fault-suite" => fault_suite = true,
            "--fault-report" => {
                fault_report_path = Some(next_path(&mut args, "--fault-report")?)
            }
            "--visual-suite" => visual_suite = true,
            "--visual-report" => {
                visual_report_path = Some(next_path(&mut args, "--visual-report")?)
            }
            "--selection-suite" => selection_suite = true,
            "--selection-report" => {
                selection_report_path = Some(next_path(&mut args, "--selection-report")?)
            }
            "--sketch-entities-suite" => sketch_entities_suite = true,
            "--sketch-entities-report" => {
                sketch_entities_report_path =
                    Some(next_path(&mut args, "--sketch-entities-report")?)
            }
            "--security-suite" => security_suite = true,
            "--security-report" => {
                security_report_path = Some(next_path(&mut args, "--security-report")?)
            }
            "--import-matrix" => import_matrix = true,
            "--import-matrix-dir" => {
                import_matrix_dir = Some(next_path(&mut args, "--import-matrix-dir")?)
            }
            "--import-matrix-report" => {
                import_matrix_report = Some(next_path(&mut args, "--import-matrix-report")?)
            }
            "--allow-missing-import-samples" => allow_missing_import_samples = true,
            "--help" | "-h" => {
                print_usage();
                return Ok(true);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if drift_report_path.is_some() && baseline_path.is_none() {
        return Err("--drift-report requires --baseline".to_string());
    }
    if let Some(suite) = e2e_suite {
        return run_e2e_mode(
            &suite,
            e2e_baseline,
            e2e_report,
            e2e_update_baseline,
            e2e_repeats,
        );
    }
    if e2e_baseline.is_some() || e2e_report.is_some() || e2e_update_baseline.is_some() || e2e_repeats.is_some() {
        return Err("--e2e-baseline/--e2e-report/--e2e-update-baseline/--e2e-repeats require --e2e-suite".to_string());
    }
    if fault_suite {
        return run_fault_mode(fault_report_path);
    }
    if visual_suite {
        return run_visual_mode(visual_report_path);
    }
    if selection_suite {
        return run_selection_mode(selection_report_path);
    }
    if sketch_entities_suite {
        return run_sketch_entities_mode(sketch_entities_report_path);
    }
    if security_suite {
        return run_security_mode(security_report_path);
    }
    if import_matrix {
        return run_import_matrix_mode(
            import_matrix_dir,
            import_matrix_report,
            allow_missing_import_samples,
        );
    }
    let report = run_benchmark();
    print_report(&report);
    let report_path = report_path.unwrap_or_else(|| PathBuf::from("target").join("eval-report.json"));
    report.write(&report_path)?;
    println!("report: {}", report_path.display());
    if let Some(path) = update_baseline {
        report.write(&path)?;
        println!("baseline updated: {}", path.display());
    }
    let mut failed = report.failed > 0;
    if let Some(path) = baseline_path {
        let baseline = BenchmarkReport::load(&path)?;
        let comparison = compare_reports(&report, &baseline);
        if comparison.matches {
            println!("baseline: match ({})", path.display());
        } else {
            println!("baseline: mismatch ({})", path.display());
            for diff in &comparison.differences {
                println!("  - {diff}");
            }
            failed = true;
        }
        if let Some(drift_path) = drift_report_path {
            comparison.write(&drift_path)?;
            println!(
                "drift report: {} ({} metric(s), {} scenario(s))",
                drift_path.display(),
                comparison.metrics.len(),
                comparison.scenarios.len()
            );
        }
    }
    Ok(!failed)
}

fn run_e2e_mode(
    suite: &str,
    baseline_path: Option<PathBuf>,
    report_path: Option<PathBuf>,
    update_baseline: Option<PathBuf>,
    repeats: Option<u32>,
) -> Result<bool, String> {
    let baseline = match baseline_path.as_ref() {
        Some(path) => Some(E2eBaseline::load(path)?),
        None => None,
    };
    let report: E2eRunReport = match suite {
        E2E_SUITE_SCRIPTED => run_scripted_e2e(repeats.unwrap_or(1)),
        E2E_SUITE_LIVE => run_live_e2e(repeats, baseline.as_ref())?,
        other => {
            return Err(format!(
                "unknown --e2e-suite '{other}'; expected '{E2E_SUITE_SCRIPTED}' or '{E2E_SUITE_LIVE}'"
            ))
        }
    };
    print_e2e_report(&report);
    let default_report = PathBuf::from("target").join(format!("e2e-{suite}-report.json"));
    let report_path = report_path.unwrap_or(default_report);
    report.write(&report_path)?;
    println!("e2e report: {}", report_path.display());
    if let Some(path) = update_baseline {
        if report.skipped {
            return Err("cannot update an e2e baseline from a skipped report".to_string());
        }
        let tolerance = baseline
            .as_ref()
            .map(|item| item.flakiness_tolerance)
            .unwrap_or(report.flakiness_tolerance);
        let baseline = E2eBaseline::from_report(&report, tolerance);
        baseline.write(&path)?;
        println!("e2e baseline updated: {}", path.display());
        return Ok(true);
    }
    if report.skipped {
        println!(
            "e2e gate: skipped ({})",
            report.skip_reason.as_deref().unwrap_or("no reason recorded")
        );
        return Ok(true);
    }
    let mut failed = false;
    if let Some(baseline) = baseline.as_ref() {
        let comparison = compare_e2e_report(&report, baseline);
        if comparison.matches {
            println!(
                "e2e baseline: match ({})",
                baseline_path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default()
            );
        } else {
            println!("e2e baseline: mismatch");
            for diff in &comparison.differences {
                println!("  - {diff}");
            }
            failed = true;
        }
    }
    if report.metrics.failed > 0 && baseline.is_none() {
        failed = true;
    }
    Ok(!failed)
}

fn print_e2e_report(report: &E2eRunReport) {
    println!(
        "e2e suite={} non_scripted={} skipped={} model={} version={} temperature={} repeats={}",
        report.suite,
        report.non_scripted,
        report.skipped,
        report.model.model,
        report.model.version,
        report.model.temperature,
        report.repeats
    );
    for scenario in &report.scenarios {
        let status = if scenario.pass { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<28} pass_rate={:.2} calls={} failures={} evidence_rev={}",
            scenario.id,
            scenario.pass_rate,
            scenario.tool_calls,
            scenario.tool_failures,
            scenario
                .evidence_revision
                .map(|revision| revision.to_string())
                .unwrap_or_else(|| "-".to_string())
        );
        if let Some(category) = &scenario.failure_category {
            println!(
                "     category: {category} error: {}",
                scenario.error.as_deref().unwrap_or("-")
            );
        }
    }
    println!(
        "e2e summary: total={} passed={} failed={} skipped={} pass_rate={:.3} variance={:.3} evidence_stored={} evidence_recomputed={}",
        report.metrics.total,
        report.metrics.passed,
        report.metrics.failed,
        report.metrics.skipped,
        report.metrics.pass_rate,
        report.metrics.variance,
        report.metrics.evidence_stored,
        report.metrics.evidence_recomputed
    );
}

fn run_fault_mode(report_path: Option<PathBuf>) -> Result<bool, String> {
    let report: FaultReport = run_fault_suite();
    for scenario in &report.scenarios {
        let status = if scenario.passed { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<32} category={:<12} injected={} retries={} busy_after={} lock_released={} reproducible={}",
            scenario.id,
            scenario.category,
            scenario.injected,
            scenario.retries,
            scenario.busy_after,
            scenario.lock_released,
            scenario.reproducible
        );
        if let Some(error) = &scenario.error {
            println!("     error: {error}");
        }
    }
    println!(
        "fault summary: total={} passed={} failed={} injected={} reproducible={} lock_released={} bounded_retries={}",
        report.metrics.total,
        report.metrics.passed,
        report.metrics.failed,
        report.metrics.total_injected,
        report.metrics.scenarios_reproducible,
        report.metrics.scenarios_lock_released,
        report.metrics.scenarios_with_bounded_retries
    );
    let report_path = report_path.unwrap_or_else(|| PathBuf::from("target").join("fault-report.json"));
    report.write(&report_path)?;
    println!("fault report: {}", report_path.display());
    Ok(report.metrics.failed == 0)
}

fn run_visual_mode(report_path: Option<PathBuf>) -> Result<bool, String> {
    let report: VisualReport = run_visual_suite();
    for item in &report.items {
        let status = if item.pass { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<28} render_mode={:<10} real={} simulated={} size={}x{} bytes={} path={}",
            item.id,
            item.render_mode,
            item.real,
            item.simulated,
            item.width,
            item.height,
            item.bytes,
            item.capture_path
        );
        if !item.reason.is_empty() {
            println!("     reason: {}", item.reason);
        }
        if let Some(error) = &item.error {
            println!("     error: {error}");
        }
    }
    println!(
        "visual summary: total={} passed={} failed={} real={} simulated={}",
        report.metrics.total,
        report.metrics.passed,
        report.metrics.failed,
        report.metrics.real,
        report.metrics.simulated
    );
    let report_path = report_path.unwrap_or_else(|| PathBuf::from("target").join("visual-report.json"));
    report.write(&report_path)?;
    println!("visual report: {}", report_path.display());
    Ok(report.metrics.failed == 0)
}

fn run_sketch_entities_mode(report_path: Option<PathBuf>) -> Result<bool, String> {
    let report: SketchEntityReport = run_sketch_entities_suite();
    for scenario in &report.scenarios {
        let status = if scenario.passed { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<24} volume={} assertions={}",
            scenario.id,
            scenario
                .volume
                .map(|value| format!("{value:.3}"))
                .unwrap_or_else(|| "-".to_string()),
            scenario.assertions.len()
        );
        if let Some(error) = &scenario.error {
            println!("     error: {error}");
        }
    }
    println!(
        "sketch entities summary: total={} passed={} failed={} entity_scenarios={} frame_scenarios={}",
        report.metrics.total,
        report.metrics.passed,
        report.metrics.failed,
        report.metrics.entity_scenarios,
        report.metrics.frame_scenarios
    );
    let path = report_path.unwrap_or_else(|| PathBuf::from("target").join("sketch-entities-report.json"));
    report.write(&path)?;
    println!("sketch entities report: {}", path.display());
    Ok(report.metrics.failed == 0)
}

fn run_security_mode(report_path: Option<PathBuf>) -> Result<bool, String> {
    let report: SecurityReport = run_security_suite();
    for scenario in &report.scenarios {
        let status = if scenario.passed { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<34} assertions={}",
            scenario.id,
            scenario.assertions.len()
        );
        if let Some(error) = &scenario.error {
            println!("     error: {error}");
        }
    }
    println!(
        "security summary: total={} passed={} failed={} path={} capability={} injection={} audit={}",
        report.metrics.total,
        report.metrics.passed,
        report.metrics.failed,
        report.metrics.path_scenarios,
        report.metrics.capability_scenarios,
        report.metrics.injection_scenarios,
        report.metrics.audit_scenarios
    );
    let path =
        report_path.unwrap_or_else(|| PathBuf::from("target").join("security-report.json"));
    report.write(&path)?;
    println!("security report: {}", path.display());
    Ok(report.metrics.failed == 0)
}

fn run_selection_mode(report_path: Option<PathBuf>) -> Result<bool, String> {
    let report: SelectionReport = run_selection_suite();
    for scenario in &report.scenarios {
        let status = if scenario.passed { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<22} face_id={} revision={} evidence_target_face={} evidence_target_rev={} assertions={}",
            scenario.id,
            scenario
                .face_id
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            scenario
                .revision_id
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            scenario
                .evidence_target_face_id
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            scenario
                .evidence_target_revision
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            scenario.assertions.len()
        );
        if let Some(error) = &scenario.error {
            println!("     error: {error}");
        }
    }
    println!(
        "selection summary: total={} passed={} failed={} stale_rejections={} missing_rejections={}",
        report.metrics.total,
        report.metrics.passed,
        report.metrics.failed,
        report.metrics.stale_rejections,
        report.metrics.missing_rejections
    );
    let report_path =
        report_path.unwrap_or_else(|| PathBuf::from("target").join("selection-report.json"));
    report.write(&report_path)?;
    println!("selection report: {}", report_path.display());
    Ok(report.metrics.failed == 0)
}

fn run_import_matrix_mode(
    dir: Option<PathBuf>,
    report_path: Option<PathBuf>,
    allow_missing_import_samples: bool,
) -> Result<bool, String> {
    let dir = dir.unwrap_or_else(|| PathBuf::from("data").join("occ"));
    let report = run_import_matrix(&dir);
    print_import_matrix(&report);
    let report_path = report_path
        .unwrap_or_else(|| PathBuf::from("target").join("import-matrix.json"));
    report.write(&report_path)?;
    println!("import matrix report: {}", report_path.display());
    let mut failed = report.failed_any;
    if report.skipped_any {
        if allow_missing_import_samples {
            println!(
                "import matrix gate: skipped={} (explicit local dev override recorded)",
                report.skipped
            );
        } else {
            println!(
                "import matrix gate: fail-closed ({} sample(s) missing or LFS pointer unresolved; run git lfs pull or pass --allow-missing-import-samples for local dev)",
                report.skipped
            );
            failed = true;
        }
    }
    Ok(!failed)
}

fn print_import_matrix(report: &ImportMatrixReport) {
    println!(
        "reference machine: os={} arch={} cpu={} logical_cpus={} build={} ({})",
        report.reference_machine.os,
        report.reference_machine.arch,
        report.reference_machine.cpu_identifier,
        report.reference_machine.logical_cpus,
        report.reference_machine.build_version,
        report.reference_machine.build_profile
    );
    for sample in &report.samples {
        let stage = sample
            .stages
            .as_ref()
            .map(|value| format!("parse={}ms mesh+verify={}ms total={}ms", value.parse_ms, value.tessellate_verify_ms, value.total_ms))
            .unwrap_or_else(|| "-".to_string());
        println!(
            "{} {:<16} bytes={} sha256={} faces={} edges={} vertices={} triangles={} mesh_bytes={} volume={:.3} {}",
            sample.status.to_ascii_uppercase(),
            sample.name,
            sample.bytes,
            sample.sha256.as_deref().unwrap_or("-"),
            sample.faces,
            sample.edges,
            sample.vertices,
            sample.triangles,
            sample.mesh_memory_bytes,
            sample.volume,
            stage
        );
        if let Some(reason) = &sample.skip_reason {
            println!("     skipped: {reason}");
        }
        if let Some(category) = &sample.failure_category {
            println!(
                "     category: {category} error: {}",
                sample.error.as_deref().unwrap_or("-")
            );
        }
    }
    println!(
        "import matrix summary: passed={} failed={} skipped={}",
        report.passed, report.failed, report.skipped
    );
}

fn print_report(report: &BenchmarkReport) {
    for scenario in &report.scenarios {
        let status = if scenario.passed { "PASS" } else { "FAIL" };
        println!(
            "{status} {:<32} calls={} failures={} features={} volume={:.3} shape={}",
            scenario.id,
            scenario.tool_calls,
            scenario.tool_failures,
            scenario.feature_count,
            scenario.final_volume,
            scenario.final_shape
        );
        if let Some(error) = &scenario.error {
            println!("     error: {error}");
        }
    }
    println!(
        "summary: passed={}/{} verification_rate={:.3} recovery_rate={:.3} avg_tool_calls={:.3} total_tool_calls={} total_tool_failures={}",
        report.passed,
        report.total,
        report.verification_pass_rate,
        report.recovery_rate,
        report.avg_tool_calls,
        report.total_tool_calls,
        report.total_tool_failures
    );
}

fn next_path(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<PathBuf, String> {
    args.next()
        .map(PathBuf::from)
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn print_usage() {
    println!("Usage: harness-eval [--report PATH] [--baseline PATH] [--update-baseline PATH] [--drift-report PATH]");
    println!("       harness-eval --import-matrix [--import-matrix-dir PATH] [--import-matrix-report PATH] [--allow-missing-import-samples]");
    println!("  --report PATH                    Write the JSON benchmark report (default target/eval-report.json)");
    println!("  --baseline PATH                  Compare the current report with a stored baseline JSON");
    println!("  --update-baseline PATH           Write the current report as a baseline JSON");
    println!("  --drift-report PATH              Write a structured baseline drift report (requires --baseline)");
    println!("  --import-matrix                  Run the OCC import matrix profiling gate only");
    println!("  --import-matrix-dir PATH         Sample directory (default data/occ)");
    println!("  --import-matrix-report PATH      Matrix JSON output (default target/import-matrix.json)");
    println!("  --allow-missing-import-samples   Local dev override: allow missing/LFS-pointer samples (recorded as skipped)");
    println!("       harness-eval --e2e-suite scripted|live-llm [--e2e-baseline PATH] [--e2e-report PATH] [--e2e-update-baseline PATH] [--e2e-repeats N]");
    println!("  --e2e-suite SUITE                Independent E2E suite: scripted (offline) or live-llm (needs API key; skipped report without one)");
    println!("  --e2e-baseline PATH              Compare the E2E report with a stored E2E baseline JSON");
    println!("  --e2e-report PATH                Write the E2E report JSON (default target/e2e-<suite>-report.json)");
    println!("  --e2e-update-baseline PATH       Write the current E2E report as an E2E baseline JSON");
    println!("  --e2e-repeats N                  Repeat the E2E suite N times to record flakiness variance");
    println!("       harness-eval --fault-suite [--fault-report PATH]");
    println!("  --fault-suite                    Run the fault injection and recovery convergence suite");
    println!("  --fault-report PATH              Write the fault report JSON (default target/fault-report.json)");
    println!("       harness-eval --visual-suite [--visual-report PATH]");
    println!("  --visual-suite                   Run the independent visual capture suite with real/simulated provenance");
    println!("  --visual-report PATH             Write the visual report JSON (default target/visual-report.json)");
    println!("       harness-eval --selection-suite [--selection-report PATH]");
    println!("  --selection-suite                Run the face-level select->act E2E suite (pick, chip tools, stale/missing selection)");
    println!("  --selection-report PATH          Write the selection report JSON (default target/selection-report.json)");
    println!("       harness-eval --sketch-entities-suite [--sketch-entities-report PATH]");
    println!("  --sketch-entities-suite          Run the datum-plane, local-frame, arc/circle/spline sketch suite");
    println!("  --sketch-entities-report PATH    Write the sketch entities report JSON (default target/sketch-entities-report.json)");
    println!("       harness-eval --security-suite [--security-report PATH]");
    println!("  --security-suite                 Run the path/capability, injection, high-risk confirmation, and audit suite");
    println!("  --security-report PATH           Write the security report JSON (default target/security-report.json)");
}
