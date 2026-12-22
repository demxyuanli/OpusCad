//! Command line runner for the 3DExplorer CAD agent benchmark.

use std::env;
use std::path::PathBuf;

use harness_eval::{compare_reports, run_benchmark, BenchmarkReport};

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
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--report" => report_path = Some(next_path(&mut args, "--report")?),
            "--baseline" => baseline_path = Some(next_path(&mut args, "--baseline")?),
            "--update-baseline" => update_baseline = Some(next_path(&mut args, "--update-baseline")?),
            "--drift-report" => {
                drift_report_path = Some(next_path(&mut args, "--drift-report")?)
            }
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
    println!("  --report PATH           Write the JSON benchmark report (default target/eval-report.json)");
    println!("  --baseline PATH         Compare the current report with a stored baseline JSON");
    println!("  --update-baseline PATH  Write the current report as a baseline JSON");
    println!("  --drift-report PATH     Write a structured baseline drift report (requires --baseline)");
}
