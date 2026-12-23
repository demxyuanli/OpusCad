fn main() {
    if let Err(err) = harness_cad::worker::run_worker_stdio() {
        eprintln!("opuscad kernel worker failed: {err}");
        std::process::exit(2);
    }
}
