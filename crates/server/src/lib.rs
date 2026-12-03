//! A small HTTP service that runs OpenFOAM cases for FlowForge.
//!
//! The desktop app can run OpenFOAM locally. The browser cannot, so the same
//! case model is driven through this service instead: `POST /runs` with a case
//! directory on the server, and a JSON report with the log and residuals comes
//! back. `GET /health` and `GET /caps` describe the installation.

#![deny(unsafe_code)]

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no OpenFOAM installation found; set FLOWFORGE_FOAM_BASHRC")]
    NoOpenFoam,
    #[error("case directory is outside the allowed root")]
    OutsideRoot,
    #[error("case directory does not exist: {0}")]
    MissingCase(String),
    #[error("invalid solver name")]
    InvalidSolver,
    #[error("step refused: {0}")]
    InvalidStep(String),
    #[error("could not start OpenFOAM: {0}")]
    Spawn(String),
    #[error("could not read the run log: {0}")]
    Log(String),
}

#[derive(Clone, Debug)]
pub struct Config {
    pub root: PathBuf,
    pub foam_bashrc: PathBuf,
    pub token: Option<String>,
    pub timeout: Duration,
}

impl Config {
    /// Build a configuration, finding OpenFOAM and canonicalising the case root.
    pub fn discover(root: PathBuf, token: Option<String>) -> Result<Self, Error> {
        let root = root
            .canonicalize()
            .map_err(|_| Error::MissingCase(root.display().to_string()))?;
        let foam_bashrc = foam_bashrc_from_env()
            .or_else(find_foam_bashrc)
            .ok_or(Error::NoOpenFoam)?;
        Ok(Self {
            root,
            foam_bashrc,
            token,
            timeout: Duration::from_secs(60 * 30),
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RunRequest {
    #[serde(default)]
    pub case_dir: String,
    #[serde(default)]
    pub solver: String,
    #[serde(default)]
    pub label: String,
    /// Programs to run in order; each must pass `flowforge_openfoam::pipeline::validate_step`.
    /// Empty keeps the original `blockMesh` + solver behaviour.
    #[serde(default)]
    pub steps: Vec<String>,
}

/// Body of `POST /results`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ResultsRequest {
    #[serde(default)]
    pub case_dir: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Residual {
    pub iteration: u64,
    pub field: String,
    pub value: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub log: Vec<String>,
    pub residuals: Vec<Residual>,
    pub success: bool,
    #[serde(default)]
    pub iteration: u64,
    #[serde(default)]
    pub seconds: f64,
}

/// Locate the newest ESI/Foundation OpenFOAM `etc/bashrc` under the usual roots.
pub fn find_foam_bashrc() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for base in ["/usr/lib/openfoam", "/opt"] {
        let Ok(entries) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !name.starts_with("openfoam") {
                continue;
            }
            let bashrc = path.join("etc/bashrc");
            if bashrc.is_file() {
                candidates.push(bashrc);
            }
        }
    }
    candidates.sort();
    candidates.pop()
}

fn foam_bashrc_from_env() -> Option<PathBuf> {
    let value = std::env::var_os("FLOWFORGE_FOAM_BASHRC")?;
    let path = PathBuf::from(value);
    path.is_file().then_some(path)
}

/// Parse a residual from an OpenFOAM solver line.
pub fn parse_residual(line: &str) -> Option<Residual> {
    if let Some(rest) = line.split("Time = ").nth(1) {
        if let Ok(iteration) = rest.split_whitespace().next()?.parse() {
            return Some(Residual {
                iteration,
                field: String::new(),
                value: f64::NAN,
            });
        }
    }
    let field = line
        .split("Solving for ")
        .nth(1)?
        .split(',')
        .next()?
        .trim()
        .to_owned();
    let value = line
        .split("Initial residual =")
        .nth(1)?
        .split(',')
        .next()?
        .trim()
        .parse::<f64>()
        .ok()?;
    Some(Residual {
        iteration: 0,
        field,
        value,
    })
}

/// Run one case with the configured OpenFOAM installation.
pub fn run_case(config: &Config, request: &RunRequest) -> Result<Report, Error> {
    let case = resolve_case(&config.root, &request.case_dir)?;
    let solver = if request.solver.trim().is_empty() {
        "simpleFoam".to_owned()
    } else {
        request.solver.trim().to_owned()
    };
    if !solver
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(Error::InvalidSolver);
    }

    let log_path = std::env::temp_dir().join(format!(
        "flowforge-run-{}-{}.log",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let log_file = std::fs::File::create(&log_path).map_err(|e| Error::Log(e.to_string()))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|e| Error::Log(e.to_string()))?;

    let steps = if request.steps.is_empty() {
        vec!["blockMesh".to_owned(), solver]
    } else {
        request.steps.clone()
    };
    let steps = flowforge_openfoam::pipeline::script(&steps).map_err(Error::InvalidStep)?;
    let script = format!(
        "source {} >/dev/null 2>&1; cd {} && {}",
        shell_quote(&config.foam_bashrc.to_string_lossy()),
        shell_quote(&case.to_string_lossy()),
        steps
    );

    let started = Instant::now();
    let mut child = Command::new("bash")
        .arg("-lc")
        .arg(&script)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr_file))
        .spawn()
        .map_err(|e| Error::Spawn(e.to_string()))?;

    let mut success = false;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| Error::Spawn(e.to_string()))? {
            success = status.success();
            break;
        }
        if started.elapsed() > config.timeout {
            terminate_group(child.id());
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let text = std::fs::read_to_string(&log_path).map_err(|e| Error::Log(e.to_string()))?;
    let _ = std::fs::remove_file(&log_path);
    let (log, residuals, iteration) = parse_log(&text);
    Ok(Report {
        log,
        residuals,
        success,
        iteration,
        seconds: started.elapsed().as_secs_f64(),
    })
}

/// SIGTERM a run's process group (bash, solver, mpirun ranks) on timeout.
#[allow(unsafe_code)]
fn terminate_group(pid: u32) {
    let Ok(pgid) = libc::pid_t::try_from(pid) else {
        return;
    };
    if pgid > 1 {
        // SAFETY: killpg only sends a signal to the group this server created.
        unsafe {
            libc::killpg(pgid, libc::SIGTERM);
        }
    }
}

/// Summarise the time directories and latest fields of a case under the root.
pub fn scan_results(
    config: &Config,
    request: &ResultsRequest,
) -> Result<flowforge_openfoam::ResultsScan, Error> {
    use flowforge_openfoam::results::{field_stats, sort_times};
    const MAX_FIELD_BYTES: u64 = 256 * 1024 * 1024;
    let case = resolve_case(&config.root, &request.case_dir)?;
    let names = std::fs::read_dir(&case)
        .map_err(|e| Error::Log(e.to_string()))?
        .flatten()
        // No symlinked time directories: they could lead outside the root.
        .filter(|e| {
            e.path()
                .symlink_metadata()
                .map(|m| m.is_dir())
                .unwrap_or(false)
        })
        .filter_map(|e| e.file_name().into_string().ok());
    let times = sort_times(names);
    let mut scan = flowforge_openfoam::ResultsScan {
        latest: times.last().cloned(),
        times,
        vtk: case.join("VTK").is_dir(),
        ..Default::default()
    };
    let Some(latest) = scan.latest.clone() else {
        return Ok(scan);
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(case.join(&latest))
        .map_err(|e| Error::Log(e.to_string()))?
        .flatten()
        .map(|e| e.path())
        // No symlinks: a link could point outside the case root.
        .filter(|p| p.symlink_metadata().map(|m| m.is_file()).unwrap_or(false))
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
        if size > MAX_FIELD_BYTES {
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

fn resolve_case(root: &Path, requested: &str) -> Result<PathBuf, Error> {
    let requested = requested.trim();
    if requested.is_empty() {
        return Err(Error::MissingCase("(empty)".into()));
    }
    let path = if Path::new(requested).is_absolute() {
        PathBuf::from(requested)
    } else {
        root.join(requested)
    };
    let path = path
        .canonicalize()
        .map_err(|_| Error::MissingCase(requested.to_owned()))?;
    if !path.starts_with(root) {
        return Err(Error::OutsideRoot);
    }
    if !path.is_dir() {
        return Err(Error::MissingCase(requested.to_owned()));
    }
    Ok(path)
}

/// Split a solver log into display lines, residuals and the last iteration.
/// Integer `Time = n` lines set the iteration; transient times advance a counter;
/// a FlowForge step marker starts the count again.
pub fn parse_log(text: &str) -> (Vec<String>, Vec<Residual>, u64) {
    let mut log = Vec::new();
    let mut residuals = Vec::new();
    let mut iteration = 0u64;
    for line in text.lines() {
        let line = line.trim_end();
        if line.starts_with(flowforge_openfoam::pipeline::STEP_MARKER) {
            iteration = 0;
        } else if let Some(rest) = line.strip_prefix("Time = ") {
            match rest.split_whitespace().next().unwrap_or("").parse::<u64>() {
                Ok(value) => iteration = value,
                Err(_) => iteration += 1,
            }
        }
        if let Some(mut residual) = parse_residual(line) {
            if residual.field.is_empty() {
                continue;
            }
            residual.iteration = iteration.max(1);
            residuals.push(residual);
        }
        if log.len() < 5000 {
            log.push(line.to_owned());
        }
    }
    (log, residuals, iteration)
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Probe the OpenFOAM version, dialect and core count (best effort).
pub fn caps(config: &Config) -> serde_json::Value {
    let version = probe(config, "printf %s \"$WM_PROJECT_VERSION\"");
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    serde_json::json!({
        "openfoam": version.unwrap_or_else(|| "unknown".into()),
        "cores": cores,
        "solvers": ["simpleFoam", "pimpleFoam", "icoFoam", "potentialFoam"],
        "utilities": flowforge_openfoam::pipeline::UTILITIES,
        "flags": flowforge_openfoam::pipeline::FLAGS,
    })
}

fn probe(config: &Config, command: &str) -> Option<String> {
    let script = format!(
        "source {} >/dev/null 2>&1; {}",
        shell_quote(&config.foam_bashrc.to_string_lossy()),
        command
    );
    let output = Command::new("bash").arg("-lc").arg(script).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Read at most `limit` bytes from a request body.
pub fn read_body(reader: &mut dyn Read, limit: usize) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    reader.take(limit as u64).read_to_end(&mut body)?;
    Ok(body)
}

/// A tiny helper used by the binary and tests: write a JSON response body.
pub fn write_json(writer: &mut dyn Write, value: &serde_json::Value) -> std::io::Result<()> {
    writer.write_all(&serde_json::to_vec(value).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_time_and_residuals() {
        let text = "Time = 12\nsmoothSolver:  Solving for Ux, Initial residual = 0.0123, Final residual = 1e-06, No Iterations 3\n";
        let (_, residuals, iteration) = parse_log(text);
        assert_eq!(iteration, 12);
        assert_eq!(residuals.len(), 1);
        assert_eq!(residuals[0].field, "Ux");
        assert_eq!(residuals[0].iteration, 12);
        assert!((residuals[0].value - 0.0123).abs() < 1e-12);
    }

    #[test]
    fn transient_times_count_iterations_and_steps_reset_them() {
        let text = "Time = 40\n==> FlowForge step 2/2: pimpleFoam\nTime = 0.005\nsmoothSolver:  Solving for Ux, Initial residual = 0.5, Final residual = 1e-06, No Iterations 3\nTime = 0.01\n";
        let (_, residuals, iteration) = parse_log(text);
        assert_eq!(iteration, 2);
        assert_eq!(residuals[0].iteration, 1);
    }

    #[test]
    fn refuses_steps_outside_the_allow_list() {
        let root = std::env::temp_dir().canonicalize().unwrap();
        let case = root.join(format!("ff-server-step-{}", std::process::id()));
        std::fs::create_dir_all(&case).unwrap();
        let config = Config {
            root: root.clone(),
            foam_bashrc: PathBuf::from("/nonexistent"),
            token: None,
            timeout: Duration::from_secs(5),
        };
        let request = RunRequest {
            case_dir: case.display().to_string(),
            steps: vec!["blockMesh; touch pwned".into()],
            ..RunRequest::default()
        };
        assert!(matches!(
            run_case(&config, &request),
            Err(Error::InvalidStep(_))
        ));
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn results_scan_stays_inside_the_root() {
        let root = std::env::temp_dir().canonicalize().unwrap();
        let config = Config {
            root,
            foam_bashrc: PathBuf::from("/nonexistent"),
            token: None,
            timeout: Duration::from_secs(5),
        };
        let request = ResultsRequest {
            case_dir: "/etc".into(),
        };
        assert!(scan_results(&config, &request).is_err());
    }

    #[test]
    fn quotes_shell_paths() {
        assert_eq!(shell_quote("/a b"), "'/a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn rejects_paths_outside_the_root() {
        let root = std::env::temp_dir();
        assert!(matches!(
            resolve_case(&root, "/etc"),
            Err(Error::OutsideRoot) | Err(Error::MissingCase(_))
        ));
    }
}
