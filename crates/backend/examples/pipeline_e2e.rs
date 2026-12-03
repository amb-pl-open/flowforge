//! End-to-end check of the mesh → check → solve → export → results pipeline against a
//! real OpenFOAM, through the same backend the app uses.
//!
//!   cargo run --release -p flowforge-backend --example pipeline_e2e -- local <case dir>
//!   cargo run --release -p flowforge-backend --example pipeline_e2e -- remote <server case> <url> [token]
//!
//! For local mode the case's meshing dictionaries decide the mesh steps; remote mode
//! assumes a blockMesh case. Exits non-zero on the first failed stage.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use flowforge_backend::{Backend, BackendMode, RunEvent, RunRequest};
use flowforge_openfoam::pipeline::{self, MeshLayout, Task};

fn run(backend: &Backend, case_dir: &str, steps: Vec<String>) -> (bool, Vec<String>, usize) {
    let request = RunRequest {
        case_dir: case_dir.to_owned(),
        steps,
        ..RunRequest::default()
    };
    let mut run = backend.start(request).expect("backend start");
    let mut log = Vec::new();
    let mut residuals = 0;
    let started = Instant::now();
    while !run.is_done() {
        run.tick();
        for event in run.drain() {
            match event {
                RunEvent::Log(line) => log.push(line),
                RunEvent::Residual { .. } => residuals += 1,
                RunEvent::Done { .. } => {}
            }
        }
        if started.elapsed() > Duration::from_secs(1800) {
            run.cancel();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    for event in run.drain() {
        match event {
            RunEvent::Log(line) => log.push(line),
            RunEvent::Residual { .. } => residuals += 1,
            RunEvent::Done { .. } => {}
        }
    }
    (run.succeeded(), log, residuals)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, case_dir) = match (args.first().map(String::as_str), args.get(1)) {
        (Some("local"), Some(case)) => (BackendMode::Local, case.clone()),
        (Some("remote"), Some(case)) if args.len() >= 3 => (BackendMode::Remote, case.clone()),
        _ => {
            eprintln!("usage: pipeline_e2e local <case> | remote <case> <url> [token]");
            return ExitCode::FAILURE;
        }
    };
    let mut backend = Backend::with_mode(mode);
    if mode == BackendMode::Remote {
        backend.config.remote_url = args[2].clone();
        backend.config.remote_token = args.get(3).cloned().unwrap_or_default();
    }
    let (layout, solver) = match flowforge_openfoam::Case::load(&case_dir) {
        Ok(case) if mode == BackendMode::Local => (
            MeshLayout {
                block_mesh: case.block_mesh.is_some(),
                snappy: case.snappy.is_some(),
                feature_extract: case.surface_features.is_some(),
                features: false,
            },
            case.control_dict
                .as_ref()
                .and_then(|c| c.application())
                .unwrap_or("simpleFoam")
                .to_owned(),
        ),
        _ => (
            MeshLayout {
                block_mesh: true,
                ..MeshLayout::default()
            },
            std::env::var("FLOWFORGE_SOLVER").unwrap_or_else(|_| "simpleFoam".into()),
        ),
    };

    for task in [Task::Mesh, Task::CheckMesh, Task::Solve, Task::ExportVtk] {
        let steps = pipeline::steps(task, &layout, &solver, false);
        let started = Instant::now();
        let (ok, log, residuals) = run(&backend, &case_dir, steps.clone());
        println!(
            "{:<12} {:<5} {:>6.1}s  steps: {}  log lines: {}  residuals: {}",
            task.label(),
            if ok { "ok" } else { "FAIL" },
            started.elapsed().as_secs_f64(),
            steps.join(" → "),
            log.len(),
            residuals
        );
        if matches!(task, Task::Mesh | Task::CheckMesh) {
            let report = pipeline::parse_check_mesh(log.iter().map(String::as_str));
            println!("             checkMesh: {report:?}");
        }
        if !ok {
            for line in log.iter().rev().take(25).rev() {
                println!("    | {line}");
            }
            return ExitCode::FAILURE;
        }
    }

    let job = backend.scan_results(&case_dir);
    let started = Instant::now();
    let scan = loop {
        if let Some(result) = job.take() {
            break result;
        }
        if started.elapsed() > Duration::from_secs(120) {
            eprintln!("results scan timed out");
            return ExitCode::FAILURE;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    match scan {
        Ok(scan) => {
            println!(
                "Results      times: {:?}  latest: {:?}  VTK: {}",
                scan.times, scan.latest, scan.vtk
            );
            for field in &scan.fields {
                println!(
                    "             {:<10} {:<7} n={:<7} min={:.4e} max={:.4e} mean={:.4e}",
                    field.name, field.kind, field.count, field.min, field.max, field.mean
                );
            }
            for skipped in &scan.skipped {
                println!("             skipped {skipped}");
            }
            if scan.fields.is_empty() || !scan.vtk {
                return ExitCode::FAILURE;
            }
        }
        Err(err) => {
            eprintln!("results scan failed: {err}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
