//! Simulation backend: run OpenFOAM locally, on a remote host, or in demo mode.
//!
//! The browser cannot execute OpenFOAM, so the same UI talks to:
//! - [`BackendMode::Demo`] — a built-in synthetic solver, so the app is useful
//!   before OpenFOAM is installed;
//! - [`BackendMode::Local`] — a native process on this machine;
//! - [`BackendMode::Remote`] — a small HTTP service wrapping OpenFOAM.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackendMode {
    Demo,
    Local,
    Remote,
}

impl BackendMode {
    pub fn label(self) -> &'static str {
        match self {
            BackendMode::Demo => "Demo",
            BackendMode::Local => "Local",
            BackendMode::Remote => "Remote",
        }
    }
}

/// What to run. `case_dir` is native-path or a server-side identifier.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RunRequest {
    pub case_dir: String,
    pub solver: String,
    pub label: String,
    /// Programs to run in order (see `flowforge_openfoam::pipeline`). Empty means the
    /// original behaviour: `blockMesh` then the solver.
    #[serde(default)]
    pub steps: Vec<String>,
}

impl RunRequest {
    /// The steps this request runs, falling back to `blockMesh` + solver.
    pub fn effective_steps(&self) -> Vec<String> {
        if !self.steps.is_empty() {
            return self.steps.clone();
        }
        let solver = self.solver.trim();
        vec![
            "blockMesh".to_owned(),
            if solver.is_empty() {
                "simpleFoam".to_owned()
            } else {
                solver.to_owned()
            },
        ]
    }
}

/// Tracks the iteration number across a log. A steady solver's integer `Time = n` is used
/// as is; a transient time (`Time = 0.005`) advances a counter. A new FlowForge step
/// starts the count again.
#[derive(Debug, Default)]
pub struct IterationCounter {
    pub iteration: u64,
}

impl IterationCounter {
    pub fn observe(&mut self, line: &str) {
        if line.starts_with(flowforge_openfoam::pipeline::STEP_MARKER) {
            self.iteration = 0;
        } else if let Some(rest) = line.strip_prefix("Time = ") {
            match rest.split_whitespace().next().unwrap_or("").parse::<u64>() {
                Ok(value) => self.iteration = value,
                Err(_) => self.iteration += 1,
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RunEvent {
    Log(String),
    Residual {
        iteration: u64,
        field: String,
        value: f64,
    },
    Done {
        success: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind {
    Demo,
    Local,
    Remote,
}

#[derive(Debug, Default)]
pub struct RunState {
    pub events: Vec<RunEvent>,
    pub done: bool,
    pub success: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this backend is unavailable: {0}")]
    Unavailable(String),
    #[error("request failed: {0}")]
    Request(String),
    #[error("bad response: {0}")]
    Json(String),
}

/// Configuration shown in the UI and used by [`Backend::start`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackendConfig {
    pub mode: BackendMode,
    #[serde(default)]
    pub remote_url: String,
    #[serde(default)]
    pub remote_token: String,
}

impl Default for BackendConfig {
    fn default() -> Self {
        Self {
            mode: BackendMode::Demo,
            remote_url: "http://127.0.0.1:8080".into(),
            remote_token: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Backend {
    pub config: BackendConfig,
}

impl Backend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_mode(mode: BackendMode) -> Self {
        Self {
            config: BackendConfig {
                mode,
                ..BackendConfig::default()
            },
        }
    }

    /// Begin a run. The returned [`Run`] is polled by the UI every frame.
    pub fn start(&self, request: RunRequest) -> Result<Run, Error> {
        match self.config.mode {
            BackendMode::Demo => Ok(Run::demo(request)),
            BackendMode::Local => Run::local(request),
            BackendMode::Remote => Ok(Run::remote(
                self.config.remote_url.clone(),
                self.config.remote_token.clone(),
                request,
            )),
        }
    }
}

/// A live or finished run.
pub struct Run {
    kind: RunKind,
    state: Arc<Mutex<RunState>>,
    cancel: Arc<AtomicBool>,
    demo: Option<DemoState>,
}

#[derive(Default)]
struct DemoState {
    iteration: u64,
    step: u32,
    /// False when the request has no solver step (mesh, check, export only).
    solve: bool,
}

impl Run {
    fn wrap(kind: RunKind) -> Self {
        Self {
            kind,
            state: Arc::new(Mutex::new(RunState::default())),
            cancel: Arc::new(AtomicBool::new(false)),
            demo: None,
        }
    }

    /// Drain the events accumulated since the last call.
    pub fn drain(&self) -> Vec<RunEvent> {
        let mut state = self.state.lock().expect("run state poisoned");
        std::mem::take(&mut state.events)
    }

    pub fn is_done(&self) -> bool {
        self.state.lock().expect("run state poisoned").done
    }

    pub fn succeeded(&self) -> bool {
        self.state.lock().expect("run state poisoned").success
    }

    pub fn kind(&self) -> RunKind {
        self.kind
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Advance a demo or timer-driven run. Safe to call every frame.
    pub fn tick(&mut self) {
        if self.kind != RunKind::Demo {
            return;
        }
        if !self.demo.as_ref().is_some_and(|demo| demo.solve) {
            return;
        }
        if self.cancel.load(Ordering::Relaxed) {
            if let Ok(mut state) = self.state.lock() {
                if !state.done {
                    state.events.push(RunEvent::Log("Run cancelled.".into()));
                    state.events.push(RunEvent::Done { success: false });
                    state.done = true;
                }
            }
            self.demo = None;
            return;
        }

        let finished = {
            let demo = self.demo.as_mut().expect("checked above");
            demo.step += 1;
            if demo.step % 2 != 0 {
                return;
            }
            demo.iteration += 1;

            let iteration = demo.iteration;
            let mut state = self.state.lock().expect("run state poisoned");
            if state.done {
                true
            } else {
                if iteration == 1 {
                    state.events.push(RunEvent::Log(
                        "Starting demo solver (synthetic residuals).".into(),
                    ));
                }
                let fields = ["p", "Ux", "Uy", "Uz", "k", "epsilon"];
                for (i, field) in fields.iter().enumerate() {
                    let base = -(0.60 + iteration as f64 * 0.16);
                    let wobble = ((iteration * 7 + i as u64 * 13) % 11) as f64 * 0.004;
                    let value = 10f64.powf(base - i as f64 * 0.05) + wobble * 1e-3;
                    state.events.push(RunEvent::Residual {
                        iteration,
                        field: (*field).to_owned(),
                        value,
                    });
                }
                if iteration % 5 == 0 {
                    state.events.push(RunEvent::Log(format!(
                        "Time = {iteration}: continuity = {:.2e}",
                        10f64.powf(-(0.6 + iteration as f64 * 0.16))
                    )));
                }
                let converged = iteration >= 30;
                if converged {
                    state.events.push(RunEvent::Log(
                        "Simulation completed (demo): converged.".into(),
                    ));
                    state.events.push(RunEvent::Done { success: true });
                    state.done = true;
                    state.success = true;
                }
                converged
            }
        };
        if finished {
            self.demo = None;
        }
    }

    fn demo(request: RunRequest) -> Self {
        let mut run = Self::wrap(RunKind::Demo);
        let steps = request.effective_steps();
        let solve = steps
            .last()
            .map(|s| {
                flowforge_openfoam::pipeline::is_solver_name(
                    s.split_whitespace().next().unwrap_or(""),
                )
            })
            .unwrap_or(false);
        run.demo = Some(DemoState {
            solve,
            ..DemoState::default()
        });
        let mut state = run.state.lock().expect("run state poisoned");
        state.events.push(RunEvent::Log(
            "Demo mode: synthetic output, nothing is run (install OpenFOAM or use Remote for real runs).".into(),
        ));
        let total = steps.len();
        for (index, step) in steps.iter().enumerate() {
            let program = step.split_whitespace().next().unwrap_or("");
            if flowforge_openfoam::pipeline::is_solver_name(program) {
                continue;
            }
            state.events.push(RunEvent::Log(format!(
                "{} {}/{total}: {step}",
                flowforge_openfoam::pipeline::STEP_MARKER,
                index + 1
            )));
            for line in demo_utility_output(program) {
                state.events.push(RunEvent::Log((*line).to_owned()));
            }
        }
        if !solve {
            state
                .events
                .push(RunEvent::Log("Demo steps finished.".into()));
            state.events.push(RunEvent::Done { success: true });
            state.done = true;
            state.success = true;
        }
        drop(state);
        if !solve {
            run.demo = None;
        }
        run
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn local(request: RunRequest) -> Result<Self, Error> {
        let run = Self::wrap(RunKind::Local);
        let state = Arc::clone(&run.state);
        let cancel = Arc::clone(&run.cancel);
        std::thread::spawn(move || {
            local::run_command(state, cancel, request);
        });
        Ok(run)
    }

    #[cfg(target_arch = "wasm32")]
    fn local(_request: RunRequest) -> Result<Self, Error> {
        Err(Error::Unavailable(
            "Local OpenFOAM cannot run in the browser; use Remote or Demo.".into(),
        ))
    }

    fn remote(base_url: String, token: String, request: RunRequest) -> Self {
        let run = Self::wrap(RunKind::Remote);
        let state = Arc::clone(&run.state);
        remote::submit(base_url, token, request, state);
        run
    }
}

/// Canned output for utilities in demo mode. Marked so nobody mistakes it for a real mesh.
fn demo_utility_output(program: &str) -> &'static [&'static str] {
    match program {
        "blockMesh" => &["Creating block mesh (demo: nothing written)", "End"],
        "snappyHexMesh" => &["Snapping (demo: nothing written)", "End"],
        "checkMesh" => &[
            "Checking geometry... (demo: no mesh was read, figures are not real)",
            "",
            "Mesh OK.",
        ],
        "foamToVTK" => &["Writing VTK (demo: nothing written)", "End"],
        _ => &["(demo: nothing run)"],
    }
}

/// Find an OpenFOAM installation's `etc/bashrc` (env override first).
pub fn find_foam_bashrc() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("FLOWFORGE_FOAM_BASHRC") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for base in ["/usr/lib/openfoam", "/opt"] {
        let Ok(entries) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() && name.starts_with("openfoam") {
                let bashrc = path.join("etc/bashrc");
                if bashrc.is_file() {
                    candidates.push(bashrc);
                }
            }
        }
    }
    candidates.sort();
    candidates.pop()
}

/// Parse a residual from a line such as
/// `time step continuity errors : sum local = 1.2e-05, global = ...`
/// or `Solving for Ux, Initial residual = 0.01, Final residual = ...`.
pub fn parse_residual(line: &str) -> Option<(String, f64)> {
    let solve = line.split("Solving for ").nth(1)?;
    let field = solve.split(',').next()?.trim().to_owned();
    let rest = line.split("Initial residual =").nth(1)?;
    let value = rest.split(',').next()?.trim().parse::<f64>().ok()?;
    Some((field, value))
}

#[cfg(not(target_arch = "wasm32"))]
mod local {
    use super::{IterationCounter, RunEvent, RunRequest, RunState};
    use std::io::{BufRead, BufReader};
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    pub fn run_command(state: Arc<Mutex<RunState>>, cancel: Arc<AtomicBool>, request: RunRequest) {
        let case = request.case_dir.trim();
        if case.is_empty() {
            finish(&state, false, "No case directory set.".into());
            return;
        }
        let steps = match flowforge_openfoam::pipeline::script(&request.effective_steps()) {
            Ok(steps) => steps,
            Err(err) => {
                finish(&state, false, format!("Refused to run: {err}"));
                return;
            }
        };
        let prefix = match super::find_foam_bashrc() {
            Some(path) => format!(
                "source '{}' >/dev/null 2>&1; ",
                path.to_string_lossy().replace('\'', "'\\''")
            ),
            None => String::new(),
        };
        let script = format!(
            "{}cd '{}' && {}",
            prefix,
            case.replace('\'', "'\\''"),
            steps
        );
        push(&state, RunEvent::Log(format!("$ {script}")));

        // Own process group, so Stop reaches mpirun and the solver, not just bash.
        let child = Command::new("bash")
            .arg("-lc")
            .arg(&script)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(err) => {
                finish(&state, false, format!("Could not start OpenFOAM: {err}"));
                return;
            }
        };
        let pid = child.id();
        let finished = Arc::new(AtomicBool::new(false));
        {
            let cancel = Arc::clone(&cancel);
            let finished = Arc::clone(&finished);
            std::thread::spawn(move || {
                while !finished.load(Ordering::Relaxed) {
                    if cancel.load(Ordering::Relaxed) {
                        terminate_group(pid);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut counter = IterationCounter::default();
            for line in reader.lines().map_while(Result::ok) {
                counter.observe(&line);
                if let Some((field, value)) = super::parse_residual(&line) {
                    push(
                        &state,
                        RunEvent::Residual {
                            iteration: counter.iteration.max(1),
                            field,
                            value,
                        },
                    );
                } else {
                    push(&state, RunEvent::Log(line));
                }
            }
        }
        let status = child.wait();
        finished.store(true, Ordering::Relaxed);
        if cancel.load(Ordering::Relaxed) {
            finish(&state, false, "Run cancelled.".into());
            return;
        }
        match status {
            Ok(status) if status.success() => finish(&state, true, "All steps finished.".into()),
            Ok(status) => finish(
                &state,
                false,
                format!("A step failed ({status}); see the log above."),
            ),
            Err(err) => finish(&state, false, format!("Could not wait for OpenFOAM: {err}")),
        }
    }

    /// SIGTERM the step's process group (bash, the solver, mpirun and its ranks).
    fn terminate_group(pid: u32) {
        let Ok(pgid) = libc::pid_t::try_from(pid) else {
            return;
        };
        if pgid <= 1 {
            return;
        }
        // SAFETY: killpg only sends a signal; pgid is the group this runner created.
        unsafe {
            libc::killpg(pgid, libc::SIGTERM);
        }
    }

    fn push(state: &Arc<Mutex<RunState>>, event: RunEvent) {
        if let Ok(mut state) = state.lock() {
            state.events.push(event);
        }
    }

    fn finish(state: &Arc<Mutex<RunState>>, success: bool, message: String) {
        if let Ok(mut state) = state.lock() {
            state.events.push(RunEvent::Log(message));
            state.events.push(RunEvent::Done { success });
            state.done = true;
            state.success = success;
        }
    }
}

mod remote {
    use super::{RunEvent, RunRequest, RunState};
    use serde::Deserialize;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Deserialize)]
    struct RemoteResidual {
        iteration: u64,
        field: String,
        value: f64,
    }

    #[derive(Debug, Default, Deserialize)]
    struct RemoteReport {
        #[serde(default)]
        log: Vec<String>,
        #[serde(default)]
        residuals: Vec<RemoteResidual>,
        #[serde(default)]
        success: bool,
    }

    pub fn submit(
        base_url: String,
        token: String,
        request: RunRequest,
        state: Arc<Mutex<RunState>>,
    ) {
        let url = format!("{}/runs", base_url.trim_end_matches('/'));
        let body = match serde_json::to_vec(&request) {
            Ok(body) => body,
            Err(err) => {
                fail(&state, format!("Could not encode request: {err}"));
                return;
            }
        };
        let mut http = ehttp::Request::post(url, body);
        http.headers =
            ehttp::Headers::new(&[("Accept", "*/*"), ("Content-Type", "application/json")]);
        if !token.trim().is_empty() {
            http.headers
                .insert("Authorization", format!("Bearer {}", token.trim()));
        }
        ehttp::fetch(http, move |result| match result {
            Ok(response) if response.ok => {
                match serde_json::from_slice::<RemoteReport>(&response.bytes) {
                    Ok(report) => {
                        if let Ok(mut state) = state.lock() {
                            for line in report.log {
                                state.events.push(RunEvent::Log(line));
                            }
                            for residual in report.residuals {
                                state.events.push(RunEvent::Residual {
                                    iteration: residual.iteration,
                                    field: residual.field,
                                    value: residual.value,
                                });
                            }
                            state.events.push(RunEvent::Done {
                                success: report.success,
                            });
                            state.done = true;
                            state.success = report.success;
                        }
                    }
                    Err(err) => fail(&state, format!("Bad server response: {err}")),
                }
            }
            Ok(response) => fail(
                &state,
                format!(
                    "Server returned HTTP {} {}",
                    response.status, response.status_text
                ),
            ),
            Err(err) => fail(&state, format!("Request failed: {err}")),
        });
    }

    type Slot = Arc<Mutex<Option<Result<super::ResultsScan, String>>>>;

    /// `POST /results` with the server-side case folder.
    pub fn results(base_url: String, token: String, case_dir: String, slot: Slot) {
        let url = format!("{}/results", base_url.trim_end_matches('/'));
        let body =
            serde_json::to_vec(&serde_json::json!({ "case_dir": case_dir })).unwrap_or_default();
        let mut http = ehttp::Request::post(url, body);
        http.headers =
            ehttp::Headers::new(&[("Accept", "*/*"), ("Content-Type", "application/json")]);
        if !token.trim().is_empty() {
            http.headers
                .insert("Authorization", format!("Bearer {}", token.trim()));
        }
        ehttp::fetch(http, move |result| {
            let outcome = match result {
                Ok(response) if response.ok => {
                    serde_json::from_slice::<super::ResultsScan>(&response.bytes)
                        .map_err(|err| format!("Bad server response: {err}"))
                }
                Ok(response) => Err(format!(
                    "Server returned HTTP {} {}: {}",
                    response.status,
                    response.status_text,
                    String::from_utf8_lossy(&response.bytes)
                )),
                Err(err) => Err(format!("Request failed: {err}")),
            };
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(outcome);
            }
        });
    }

    fn fail(state: &Arc<Mutex<RunState>>, message: String) {
        if let Ok(mut state) = state.lock() {
            state.events.push(RunEvent::Log(message));
            state.events.push(RunEvent::Done { success: false });
            state.done = true;
            state.success = false;
        }
    }
}

/// A pending results scan; the UI polls [`ResultsJob::take`] every frame.
#[derive(Clone, Default)]
pub struct ResultsJob {
    slot: Arc<Mutex<Option<Result<ResultsScan, String>>>>,
}

impl ResultsJob {
    fn ready(result: Result<ResultsScan, String>) -> Self {
        let job = Self::default();
        *job.slot.lock().expect("results slot poisoned") = Some(result);
        job
    }

    /// The scan, once it has arrived.
    pub fn take(&self) -> Option<Result<ResultsScan, String>> {
        self.slot.lock().ok().and_then(|mut slot| slot.take())
    }
}

pub use flowforge_openfoam::results::{FieldStats, ResultsScan};

/// Largest field file summarised (bigger ones are listed as skipped).
pub const MAX_FIELD_BYTES: u64 = 256 * 1024 * 1024;

impl Backend {
    /// Read the time directories and summarise the latest fields.
    pub fn scan_results(&self, case_dir: &str) -> ResultsJob {
        match self.config.mode {
            BackendMode::Demo => ResultsJob::ready(Err(
                "Demo runs write no result files. Use Local or Remote for real results.".into(),
            )),
            BackendMode::Local => {
                let job = ResultsJob::default();
                let slot = Arc::clone(&job.slot);
                let case_dir = case_dir.to_owned();
                spawn_native(move || {
                    let result = files::scan_results(&case_dir);
                    if let Ok(mut slot) = slot.lock() {
                        *slot = Some(result);
                    }
                })
                .map(|()| job)
                .unwrap_or_else(|err| ResultsJob::ready(Err(err)))
            }
            BackendMode::Remote => {
                let job = ResultsJob::default();
                remote::results(
                    self.config.remote_url.clone(),
                    self.config.remote_token.clone(),
                    case_dir.to_owned(),
                    Arc::clone(&job.slot),
                );
                job
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_native(f: impl FnOnce() + Send + 'static) -> Result<(), String> {
    std::thread::spawn(f);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn spawn_native(_f: impl FnOnce() + Send + 'static) -> Result<(), String> {
    Err("Local files are not reachable from the browser; use Remote.".into())
}

/// Local case-folder helpers (desktop only; the browser gets an explanatory error).
pub mod files {
    use super::ResultsScan;

    /// `Some(true)` when `constant/polyMesh` holds a mesh, `None` when unknown.
    pub fn has_mesh(case_dir: &str) -> Option<bool> {
        imp::has_mesh(case_dir)
    }

    /// Copy an STL into `constant/triSurface`, checking that it parses. Returns the new path.
    pub fn import_stl(case_dir: &str, source: &str) -> Result<String, String> {
        imp::import_stl(case_dir, source)
    }

    /// Open the case in ParaView (creates `<case>.foam` if needed).
    pub fn open_in_paraview(case_dir: &str) -> Result<String, String> {
        imp::open_in_paraview(case_dir)
    }

    pub fn scan_results(case_dir: &str) -> Result<ResultsScan, String> {
        imp::scan_results(case_dir)
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod imp {
        use super::ResultsScan;
        use flowforge_openfoam::results::{field_stats, sort_times};
        use std::path::{Path, PathBuf};

        fn case_path(case_dir: &str) -> Result<PathBuf, String> {
            let case_dir = case_dir.trim();
            if case_dir.is_empty() || case_dir.starts_with('(') {
                return Err("Open or save the case to a folder first.".into());
            }
            let path = PathBuf::from(case_dir);
            if !path.is_dir() {
                return Err(format!("No case folder at {case_dir}"));
            }
            Ok(path)
        }

        pub fn has_mesh(case_dir: &str) -> Option<bool> {
            let path = case_path(case_dir).ok()?;
            let mesh = path.join("constant/polyMesh");
            Some(mesh.join("faces").is_file() || mesh.join("faces.gz").is_file())
        }

        pub fn import_stl(case_dir: &str, source: &str) -> Result<String, String> {
            let case = case_path(case_dir)?;
            let source = Path::new(source.trim());
            let bytes = std::fs::read(source)
                .map_err(|err| format!("Could not read {}: {err}", source.display()))?;
            let stem = source
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .ok_or("The STL file needs a name.")?;
            let name: String = stem
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let surface = flowforge_openfoam::stl::parse_surface(&name, &bytes)
                .ok_or("Not a readable STL (ASCII or binary).")?;
            let dir = case.join("constant/triSurface");
            std::fs::create_dir_all(&dir)
                .map_err(|err| format!("Could not create {}: {err}", dir.display()))?;
            let target = dir.join(format!("{name}.stl"));
            std::fs::write(&target, &bytes)
                .map_err(|err| format!("Could not write {}: {err}", target.display()))?;
            Ok(format!(
                "Imported {} ({} triangles) to {}",
                name,
                surface.triangles.len(),
                target.display()
            ))
        }

        fn on_path(program: &str) -> Option<PathBuf> {
            let paths = std::env::var_os("PATH")?;
            std::env::split_paths(&paths)
                .map(|dir| dir.join(program))
                .find(|candidate| candidate.is_file())
        }

        pub fn open_in_paraview(case_dir: &str) -> Result<String, String> {
            let case = case_path(case_dir)?;
            let name = case
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("case")
                .to_owned();
            let marker = case.join(format!("{name}.foam"));
            if !marker.exists() {
                std::fs::write(&marker, b"")
                    .map_err(|err| format!("Could not create {}: {err}", marker.display()))?;
            }
            let program = on_path("paraview")
                .ok_or("ParaView is not on PATH. Install it (e.g. sudo apt install paraview) or open the .foam file by hand.")?;
            std::process::Command::new(&program)
                .arg(&marker)
                .current_dir(&case)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|err| format!("Could not start ParaView: {err}"))?;
            Ok(format!("Opened {} in ParaView.", marker.display()))
        }

        pub fn scan_results(case_dir: &str) -> Result<ResultsScan, String> {
            let case = case_path(case_dir)?;
            scan_dir(&case, super::super::MAX_FIELD_BYTES)
        }

        /// Shared with tests: scan a case folder.
        pub(crate) fn scan_dir(case: &Path, max_bytes: u64) -> Result<ResultsScan, String> {
            let entries = std::fs::read_dir(case)
                .map_err(|err| format!("Could not read {}: {err}", case.display()))?;
            let names = entries
                .flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().into_string().ok());
            let times = sort_times(names);
            let mut scan = ResultsScan {
                latest: times.last().cloned(),
                times,
                vtk: case.join("VTK").is_dir(),
                ..ResultsScan::default()
            };
            let Some(latest) = scan.latest.clone() else {
                return Ok(scan);
            };
            let dir = case.join(&latest);
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .map_err(|err| format!("Could not read {}: {err}", dir.display()))?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect();
            files.sort();
            for path in files {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                if name.ends_with(".gz") || name.starts_with('.') {
                    scan.skipped.push(format!("{name}: compressed or hidden"));
                    continue;
                }
                let size = path.metadata().map(|m| m.len()).unwrap_or(0);
                if size > max_bytes {
                    scan.skipped.push(format!(
                        "{name}: {} MB, too large to summarise",
                        size / 1_000_000
                    ));
                    continue;
                }
                match std::fs::read_to_string(&path) {
                    Ok(text) => match field_stats(&name, &text) {
                        Ok(stats) => scan.fields.push(stats),
                        Err(reason) => scan.skipped.push(format!("{name}: {reason}")),
                    },
                    Err(_) => scan.skipped.push(format!("{name}: not text")),
                }
            }
            Ok(scan)
        }
    }

    #[cfg(target_arch = "wasm32")]
    mod imp {
        use super::ResultsScan;
        const MSG: &str = "Local case files are not reachable from the browser; use Remote.";
        pub fn has_mesh(_: &str) -> Option<bool> {
            None
        }
        pub fn import_stl(_: &str, _: &str) -> Result<String, String> {
            Err(MSG.into())
        }
        pub fn open_in_paraview(_: &str) -> Result<String, String> {
            Err(MSG.into())
        }
        pub fn scan_results(_: &str) -> Result<ResultsScan, String> {
            Err(MSG.into())
        }
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    mod tests {
        #[test]
        fn scans_the_latest_time_directory() {
            let root = std::env::temp_dir().join(format!("ff-scan-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for dir in ["0", "50", "100", "constant", "system"] {
                std::fs::create_dir_all(root.join(dir)).unwrap();
            }
            std::fs::write(
                root.join("100/p"),
                "FoamFile { format ascii; class volScalarField; }\ninternalField nonuniform List<scalar> 3 (1 2 3);\n",
            )
            .unwrap();
            std::fs::write(root.join("100/junk"), "hello").unwrap();
            let scan = super::imp::scan_dir(&root, 1 << 20).unwrap();
            assert_eq!(scan.times, ["0", "50", "100"]);
            assert_eq!(scan.latest.as_deref(), Some("100"));
            assert_eq!(scan.fields.len(), 1);
            assert_eq!(scan.fields[0].mean, 2.0);
            assert_eq!(scan.skipped.len(), 1);
            assert!(!scan.vtk);
            assert_eq!(super::has_mesh(root.to_str().unwrap()), Some(false));
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn residual_lines_are_parsed() {
        let line =
            "Solving for Ux, Initial residual = 0.0123, Final residual = 1e-06, No Iterations 3";
        assert_eq!(parse_residual(line), Some(("Ux".to_string(), 0.0123)));
        assert_eq!(parse_residual("Time = 5"), None);
    }

    #[test]
    fn empty_steps_keep_the_original_block_mesh_then_solver() {
        let request = RunRequest {
            solver: "icoFoam".into(),
            ..RunRequest::default()
        };
        assert_eq!(request.effective_steps(), ["blockMesh", "icoFoam"]);
    }

    #[test]
    fn iteration_counter_restarts_per_step() {
        let mut counter = IterationCounter::default();
        for line in ["Time = 7", "Time = 8"] {
            counter.observe(line);
        }
        assert_eq!(counter.iteration, 8);
        for line in [
            "==> FlowForge step 2/2: pimpleFoam",
            "Time = 0.005",
            "Time = 0.01",
        ] {
            counter.observe(line);
        }
        assert_eq!(counter.iteration, 2);
    }

    #[test]
    fn demo_check_mesh_finishes_without_residuals() {
        let backend = Backend::with_mode(BackendMode::Demo);
        let request = RunRequest {
            steps: vec!["blockMesh".into(), "checkMesh".into()],
            ..RunRequest::default()
        };
        let mut run = backend.start(request).unwrap();
        run.tick();
        let events = run.drain();
        assert!(run.is_done() && run.succeeded());
        assert!(events
            .iter()
            .any(|e| e == &RunEvent::Log("Mesh OK.".into())));
        assert!(!events
            .iter()
            .any(|e| matches!(e, RunEvent::Residual { .. })));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn local_runner_refuses_programs_outside_the_allow_list() {
        let backend = Backend::with_mode(BackendMode::Local);
        let request = RunRequest {
            case_dir: std::env::temp_dir().display().to_string(),
            steps: vec!["rm -rf /tmp/x".into()],
            ..RunRequest::default()
        };
        let run = backend.start(request).unwrap();
        for _ in 0..100 {
            if run.is_done() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(run.is_done() && !run.succeeded());
        let events = run.drain();
        assert!(events
            .iter()
            .any(|e| matches!(e, RunEvent::Log(l) if l.starts_with("Refused to run"))));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn local_runner_stop_kills_the_whole_process_group() {
        // potentialFoam is allow-listed; fake it with a script that sleeps in a child.
        let dir = std::env::temp_dir().join(format!("ff-stop-{}", std::process::id()));
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let marker = dir.join("survived");
        let fake = bin.join("potentialFoam");
        std::fs::write(
            &fake,
            format!(
                "#!/bin/sh\necho started\n(sleep 2; touch '{}') &\nwait\n",
                marker.display()
            ),
        )
        .unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&fake)
            .status()
            .unwrap();
        let old_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", format!("{}:{old_path}", bin.display()));
        std::env::set_var("FLOWFORGE_FOAM_BASHRC", "/nonexistent");

        let backend = Backend::with_mode(BackendMode::Local);
        let request = RunRequest {
            case_dir: dir.display().to_string(),
            steps: vec!["potentialFoam".into()],
            ..RunRequest::default()
        };
        let run = backend.start(request).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        run.cancel();
        for _ in 0..300 {
            if run.is_done() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(run.is_done() && !run.succeeded());
        std::thread::sleep(std::time::Duration::from_millis(2500));
        assert!(!marker.exists(), "a child of the step outlived Stop");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn demo_run_converges_and_emits_residuals() {
        let backend = Backend::with_mode(BackendMode::Demo);
        let mut run = backend.start(RunRequest::default()).unwrap();
        let mut residuals = 0;
        for _ in 0..200 {
            run.tick();
            for event in run.drain() {
                if matches!(event, RunEvent::Residual { .. }) {
                    residuals += 1;
                }
            }
            if run.is_done() {
                break;
            }
        }
        assert!(run.is_done());
        assert!(run.succeeded());
        assert!(residuals > 100, "expected many residuals, got {residuals}");
    }
}
