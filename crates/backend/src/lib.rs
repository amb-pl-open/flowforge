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
        if self.demo.is_none() {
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
                    state
                        .events
                        .push(RunEvent::Log("Starting demo solver: simpleFoam".into()));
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

    fn demo(_request: RunRequest) -> Self {
        let mut run = Self::wrap(RunKind::Demo);
        run.demo = Some(DemoState::default());
        run.state
            .lock()
            .expect("run state poisoned")
            .events
            .push(RunEvent::Log(
                "Demo mode: synthetic solver (install OpenFOAM for real runs).".into(),
            ));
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
    use super::{RunEvent, RunRequest, RunState};
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    pub fn run_command(state: Arc<Mutex<RunState>>, cancel: Arc<AtomicBool>, request: RunRequest) {
        let case = request.case_dir.trim();
        if case.is_empty() {
            finish(&state, false, "No case directory set.".into());
            return;
        }
        let solver = if request.solver.trim().is_empty() {
            "simpleFoam".to_owned()
        } else {
            request.solver.trim().to_owned()
        };
        let prefix = match super::find_foam_bashrc() {
            Some(path) => format!(
                "source '{}' && ",
                path.to_string_lossy().replace('\'', "'\\''")
            ),
            None => String::new(),
        };
        let script = format!(
            "{}cd '{}' && blockMesh && {}",
            prefix,
            case.replace('\'', "'\\''"),
            solver
        );
        push(&state, RunEvent::Log(format!("$ {script}")));

        let child = Command::new("bash")
            .arg("-lc")
            .arg(&script)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(err) => {
                finish(&state, false, format!("Could not start OpenFOAM: {err}"));
                return;
            }
        };

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut iteration = 0u64;
            for line in reader.lines().map_while(Result::ok) {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    finish(&state, false, "Run cancelled.".into());
                    return;
                }
                if let Some(rest) = line.split("Time = ").nth(1) {
                    if let Ok(value) = rest.split_whitespace().next().unwrap_or("").parse() {
                        iteration = value;
                    }
                }
                if let Some((field, value)) = super::parse_residual(&line) {
                    push(
                        &state,
                        RunEvent::Residual {
                            iteration: iteration.max(1),
                            field,
                            value,
                        },
                    );
                } else {
                    push(&state, RunEvent::Log(line));
                }
            }
        }
        match child.wait() {
            Ok(status) if status.success() => finish(&state, true, "Solver finished.".into()),
            Ok(status) => finish(&state, false, format!("Solver exited with {status}.")),
            Err(err) => finish(&state, false, format!("Could not wait for solver: {err}")),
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

    fn fail(state: &Arc<Mutex<RunState>>, message: String) {
        if let Ok(mut state) = state.lock() {
            state.events.push(RunEvent::Log(message));
            state.events.push(RunEvent::Done { success: false });
            state.done = true;
            state.success = false;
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
