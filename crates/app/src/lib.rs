//! FlowForge: an OpenFOAM desktop + web interface in the SolidCraft family.

#![forbid(unsafe_code)]

mod browser;
mod icons;
mod panels;
mod shell;
mod viewport;

use std::path::PathBuf;

use flowforge_backend::{files, Backend, BackendMode, ResultsJob, Run, RunEvent, RunRequest};
use flowforge_openfoam::pipeline::{self, CheckMeshReport, MeshLayout, Task};
use flowforge_openfoam::{
    parse, BlockMeshDict, Case, ControlDict, FieldFile, FvSchemes, FvSolution, ResultsScan, Surface,
};
use flowforge_theme as theme;

pub use icons::Icon;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workspace {
    Geometry,
    Mesh,
    Physics,
    Boundaries,
    Solve,
    Results,
}

impl Workspace {
    pub const ALL: [Workspace; 6] = [
        Workspace::Geometry,
        Workspace::Mesh,
        Workspace::Physics,
        Workspace::Boundaries,
        Workspace::Solve,
        Workspace::Results,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Workspace::Geometry => "Geometry",
            Workspace::Mesh => "Mesh",
            Workspace::Physics => "Physics",
            Workspace::Boundaries => "Boundaries",
            Workspace::Solve => "Solve",
            Workspace::Results => "Results",
        }
    }
}

/// Residual histories, one series per field, in first-seen order.
#[derive(Clone, Debug, Default)]
pub struct Residuals {
    pub series: Vec<(String, Vec<(u64, f64)>)>,
    pub last_iteration: u64,
}

impl Residuals {
    pub fn push(&mut self, iteration: u64, field: String, value: f64) {
        self.last_iteration = iteration;
        if let Some((_, points)) = self.series.iter_mut().find(|(name, _)| *name == field) {
            points.push((iteration, value));
        } else {
            self.series.push((field, vec![(iteration, value)]));
        }
    }

    pub fn clear(&mut self) {
        self.series.clear();
        self.last_iteration = 0;
    }
}

/// Options for starting the app in a known state (screenshots, demos, tests).
#[derive(Clone, Debug, Default)]
pub struct Startup {
    pub workspace: Option<Workspace>,
    pub backend: Option<BackendMode>,
    pub remote_url: Option<String>,
    pub remote_case: Option<String>,
    pub remote_token: Option<String>,
    pub case_dir: Option<PathBuf>,
    pub dark: Option<bool>,
    /// A task to start once the case is open (`FLOWFORGE_AUTORUN`).
    pub run: Option<Task>,
    /// Keep the existing mesh when the autorun task is a solve (`FLOWFORGE_MESH_FIRST=0`).
    pub mesh_first: Option<bool>,
}

impl Startup {
    pub fn from_env() -> Self {
        let mut startup = Self::default();
        if let Ok(value) = std::env::var("FLOWFORGE_WORKSPACE") {
            startup.workspace = Workspace::ALL
                .iter()
                .copied()
                .find(|workspace| workspace.label().eq_ignore_ascii_case(&value));
        }
        if let Ok(value) = std::env::var("FLOWFORGE_BACKEND") {
            startup.backend = match value.to_ascii_lowercase().as_str() {
                "demo" => Some(BackendMode::Demo),
                "local" => Some(BackendMode::Local),
                "remote" => Some(BackendMode::Remote),
                _ => None,
            };
        }
        startup.remote_url = std::env::var("FLOWFORGE_REMOTE_URL").ok();
        startup.remote_case = std::env::var("FLOWFORGE_REMOTE_CASE").ok();
        startup.remote_token = std::env::var("FLOWFORGE_REMOTE_TOKEN").ok();
        startup.case_dir = std::env::var_os("FLOWFORGE_CASE").map(PathBuf::from);
        startup.dark = std::env::var("FLOWFORGE_THEME")
            .ok()
            .map(|value| !value.eq_ignore_ascii_case("light"));
        startup.run = std::env::var("FLOWFORGE_AUTORUN").ok().and_then(|value| {
            match value.to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "solve" => Some(Task::Solve),
                "mesh" => Some(Task::Mesh),
                "check" | "checkmesh" => Some(Task::CheckMesh),
                "export" | "vtk" => Some(Task::ExportVtk),
                _ => None,
            }
        });
        startup.mesh_first = std::env::var("FLOWFORGE_MESH_FIRST")
            .ok()
            .map(|value| matches!(value.as_str(), "1" | "true" | "yes"));
        startup
    }
}

pub struct FlowForgeApp {
    pub workspace: Workspace,
    pub dark: bool,
    pub case: Case,
    pub case_name: String,
    pub case_path: String,
    pub backend: Backend,
    pub remote_url: String,
    pub remote_case: String,
    pub remote_token: String,
    pub run: Option<Run>,
    pub last_success: Option<bool>,
    pub residuals: Residuals,
    pub surfaces: Vec<Surface>,
    pub show_surfaces: bool,
    /// Surfaces the viewport leaves out, by name (zone surfaces start hidden).
    pub hidden_surfaces: std::collections::BTreeSet<String>,
    pub logo: Option<egui::TextureHandle>,
    pub log: Vec<String>,
    pub status: String,
    pub selected_patch: Option<String>,
    pub bc_field: String,
    pub bc_value: String,
    pub application: String,
    pub end_time: String,
    pub turbulence: String,
    pub nu: String,
    pub rho: String,
    pub show_grid: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub command: String,
    /// The task the current run belongs to.
    pub task: Option<Task>,
    /// Log lines of the current task (checkMesh is parsed from these).
    pub task_log: Vec<String>,
    pub mesh_report: Option<CheckMeshReport>,
    pub mesh_before_solve: bool,
    pub results: Option<ResultsScan>,
    pub results_job: Option<ResultsJob>,
    pub results_error: Option<String>,
    pub stl_path: String,
}

impl FlowForgeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_startup(cc, Startup::from_env())
    }

    pub fn with_startup(cc: &eframe::CreationContext<'_>, startup: Startup) -> Self {
        theme::set_dark(true);
        theme::apply(&cc.egui_ctx);

        let case = demo_case();
        let application = case
            .control_dict
            .as_ref()
            .and_then(|c| c.application())
            .unwrap_or("simpleFoam")
            .to_owned();
        let end_time = case
            .control_dict
            .as_ref()
            .and_then(|c| c.end_time())
            .map(flowforge_openfoam::ast::format_number)
            .unwrap_or_else(|| "2000".into());
        let selected_patch = case.patch_names().first().cloned();
        let bc_field = case
            .fields
            .first()
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "p".into());

        let mut app = Self {
            workspace: Workspace::Mesh,
            dark: true,
            case_name: "Channel (demo)".into(),
            case_path: "(demo case)".into(),
            backend: Backend::new(),
            remote_url: "http://127.0.0.1:8080".into(),
            remote_case: String::new(),
            remote_token: String::new(),
            run: None,
            last_success: None,
            residuals: Residuals::default(),
            surfaces: Vec::new(),
            show_surfaces: true,
            hidden_surfaces: Default::default(),
            logo: load_logo_texture(&cc.egui_ctx),
            log: vec!["Loaded demo case: channel with inlet, outlet and walls.".into()],
            status: "Ready. Demo backend — no OpenFOAM required.".into(),
            selected_patch,
            bc_field,
            bc_value: "1".into(),
            application,
            end_time,
            turbulence: "laminar".into(),
            nu: "1e-05".into(),
            rho: "1.225".into(),
            show_grid: true,
            yaw: 0.62,
            pitch: 0.52,
            zoom: 1.0,
            command: String::new(),
            task: None,
            task_log: Vec::new(),
            mesh_report: None,
            mesh_before_solve: true,
            results: None,
            results_job: None,
            results_error: None,
            stl_path: String::new(),
            case,
        };
        app.apply_startup(startup);
        // FLOWFORGE_THEME may have switched the palette; install the matching egui visuals.
        theme::apply(&cc.egui_ctx);
        app
    }

    fn apply_startup(&mut self, startup: Startup) {
        if let Some(workspace) = startup.workspace {
            self.workspace = workspace;
        }
        if let Some(backend) = startup.backend {
            self.backend.config.mode = backend;
        }
        if let Some(url) = startup.remote_url {
            self.remote_url = url;
            self.backend.config.remote_url = self.remote_url.clone();
        }
        if let Some(case) = startup.remote_case {
            self.remote_case = case;
        }
        if let Some(token) = startup.remote_token {
            self.remote_token = token;
            self.backend.config.remote_token = self.remote_token.clone();
        }
        if let Some(dark) = startup.dark {
            self.dark = dark;
            theme::set_dark(dark);
        }
        if let Some(path) = startup.case_dir {
            self.open_case(path);
        }
        if let Some(mesh_first) = startup.mesh_first {
            self.mesh_before_solve = mesh_first;
        }
        if let Some(task) = startup.run {
            self.start_task(task);
        }
    }

    /// Load an OpenFOAM case from a directory.
    pub fn open_case(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        match Case::load(&path) {
            Ok(case) => {
                self.case = case;
                self.case_name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("OpenFOAM case")
                    .to_owned();
                self.case_path = path.display().to_string();
                self.sync_from_case();
                self.log.push(format!("Opened case {}", path.display()));
                self.status = format!("Opened {}", self.case_name);
                self.residuals.clear();
                self.last_success = None;
                self.surfaces = load_surfaces(&path);
                self.show_surfaces = !self.surfaces.is_empty();
                self.hidden_surfaces = zone_surfaces(&self.case).into_iter().collect();
                self.mesh_before_solve = files::has_mesh(&self.case_path)
                    .map(|has| !has)
                    .unwrap_or(true);
                // Show what is already on disk, whatever backend is selected.
                self.results_error = None;
                self.results_job =
                    Some(Backend::with_mode(BackendMode::Local).scan_results(&self.case_path));
            }
            Err(err) => {
                self.status = format!("Could not open case: {err}");
                self.log.push(self.status.clone());
            }
        }
    }

    /// Save the current case to `case_path` (or a new directory).
    pub fn save_case(&mut self, path: Option<PathBuf>) {
        let path = path.unwrap_or_else(|| PathBuf::from(&self.case_path));
        if path.starts_with("(") {
            self.status = "Choose a case folder before saving.".into();
            return;
        }
        match self.case.save(&path) {
            Ok(warnings) => {
                self.case_path = path.display().to_string();
                self.status = format!("Saved case to {}", path.display());
                self.log.push(self.status.clone());
                for warning in warnings {
                    self.log.push(format!("Warning: {warning}"));
                }
            }
            Err(err) => {
                self.status = format!("Could not save case: {err}");
                self.log.push(self.status.clone());
            }
        }
    }

    /// Replace the current case with the built-in channel demo.
    pub fn load_demo(&mut self) {
        self.case = demo_case();
        self.case_name = "Channel (demo)".into();
        self.case_path = "(demo case)".into();
        self.sync_from_case();
        self.residuals.clear();
        self.surfaces.clear();
        self.hidden_surfaces.clear();
        self.last_success = None;
        self.mesh_before_solve = true;
        self.log.push("Loaded the built-in channel demo.".into());
        self.status = "Demo case loaded.".into();
    }

    fn sync_from_case(&mut self) {
        self.application = self
            .case
            .control_dict
            .as_ref()
            .and_then(|c| c.application())
            .unwrap_or("simpleFoam")
            .to_owned();
        self.end_time = self
            .case
            .control_dict
            .as_ref()
            .and_then(|c| c.end_time())
            .map(flowforge_openfoam::ast::format_number)
            .unwrap_or_else(|| "2000".into());
        self.turbulence = self
            .case
            .turbulence
            .as_ref()
            .and_then(|t| t.model())
            .unwrap_or("laminar")
            .to_owned();
        if let Some(nu) = self
            .case
            .transport
            .as_ref()
            .and_then(|t| t.get("nu"))
            .and_then(last_number)
        {
            self.nu = nu;
        }
        if let Some(rho) = self
            .case
            .transport
            .as_ref()
            .and_then(|t| t.get("rho"))
            .and_then(last_number)
        {
            self.rho = rho;
        }
        self.mesh_report = None;
        self.results = None;
        self.results_error = None;
        self.selected_patch = self.case.patch_names().first().cloned();
        self.bc_field = self
            .case
            .fields
            .first()
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "p".into());
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn reset_view(&mut self) {
        self.yaw = 0.62;
        self.pitch = 0.52;
        self.zoom = 1.0;
    }

    /// Which meshing dictionaries the open case has.
    pub fn mesh_layout(&self) -> MeshLayout {
        MeshLayout {
            block_mesh: self.case.block_mesh.is_some(),
            snappy: self.case.snappy.is_some(),
            feature_extract: self.case.surface_features.is_some(),
            features: false,
        }
    }

    /// The steps a task would run on the open case.
    pub fn task_steps(&self, task: Task) -> Vec<String> {
        pipeline::steps(
            task,
            &self.mesh_layout(),
            &self.application,
            self.mesh_before_solve,
        )
    }

    /// The case folder the selected backend runs in (empty for demo).
    pub fn run_case_dir(&self) -> String {
        match self.backend.config.mode {
            BackendMode::Demo => String::new(),
            BackendMode::Remote => self.remote_case.clone(),
            BackendMode::Local => {
                if self.case_path.starts_with('(') {
                    String::new()
                } else {
                    self.case_path.clone()
                }
            }
        }
    }

    pub fn start_run(&mut self) {
        self.start_task(Task::Solve);
    }

    /// Run a workbench task (mesh, check, solve, export) on the selected backend.
    pub fn start_task(&mut self, task: Task) {
        if self.is_running() {
            self.status = "A run is already in progress.".into();
            return;
        }
        if task == Task::Mesh && self.mesh_layout().mesh_steps().is_empty() {
            self.status =
                "This case has no blockMeshDict or snappyHexMeshDict to mesh with.".into();
            self.log.push(self.status.clone());
            return;
        }
        // Local runs read the case from disk: write the edits first, as a CFD GUI should.
        // Only when something changed, so an untouched case is run exactly as it is on disk.
        if self.backend.config.mode == BackendMode::Local && !self.case_path.starts_with('(') {
            let on_disk = Case::load(&self.case_path).ok();
            if on_disk.as_ref() != Some(&self.case) {
                self.log
                    .push("Saving your edits to the case before running.".into());
                self.save_case(None);
            }
        }
        let steps = self.task_steps(task);
        let request = RunRequest {
            case_dir: self.run_case_dir(),
            solver: self.application.clone(),
            label: self.case_name.clone(),
            steps: steps.clone(),
        };
        match self.backend.start(request) {
            Ok(run) => {
                if task == Task::Solve {
                    self.residuals.clear();
                }
                self.task_log.clear();
                self.log.push(format!(
                    "{} on the {} backend: {}",
                    task.label(),
                    self.backend.config.mode.label(),
                    steps.join(" → ")
                ));
                self.status = format!("{}…", task.label());
                self.task = Some(task);
                self.run = Some(run);
            }
            Err(err) => {
                self.log.push(format!("{err}"));
                self.status = format!("{err}");
            }
        }
    }

    /// Ask the backend for the time directories and field summaries.
    pub fn refresh_results(&mut self) {
        let case_dir = self.run_case_dir();
        if case_dir.is_empty() && self.backend.config.mode != BackendMode::Demo {
            self.results_error =
                Some("Open a case folder (Local) or set the server case (Remote).".into());
            return;
        }
        self.results_error = None;
        self.results_job = Some(self.backend.scan_results(&case_dir));
    }

    fn poll_results(&mut self) {
        let Some(job) = &self.results_job else {
            return;
        };
        if let Some(result) = job.take() {
            self.results_job = None;
            match result {
                Ok(scan) => {
                    self.results = Some(scan);
                    self.results_error = None;
                }
                Err(err) => self.results_error = Some(err),
            }
        }
    }

    fn task_finished(&mut self, success: bool) {
        let task = self.task.take();
        match task {
            Some(Task::Mesh) | Some(Task::CheckMesh) => {
                let report = pipeline::parse_check_mesh(self.task_log.iter().map(String::as_str));
                let verdict = match report.ok {
                    Some(true) => "Mesh OK".to_owned(),
                    Some(false) => format!("mesh check failed ({} issues)", report.failures.len()),
                    None => "no checkMesh verdict".to_owned(),
                };
                self.status = format!(
                    "{}: {}{}.",
                    task.map(Task::label).unwrap_or("Mesh"),
                    if success { "" } else { "a step failed; " },
                    verdict
                );
                if !report.is_empty() {
                    self.mesh_report = Some(report);
                }
                if success && self.backend.config.mode == BackendMode::Local {
                    self.mesh_before_solve = false;
                }
            }
            Some(Task::Solve) => {
                self.last_success = Some(success);
                self.status = if success {
                    "Run complete.".into()
                } else {
                    "Run finished with errors; see the log.".into()
                };
                if success {
                    self.mesh_before_solve = false;
                }
                self.refresh_results();
            }
            Some(Task::ExportVtk) => {
                self.status = if success {
                    "VTK written to the case's VTK/ folder.".into()
                } else {
                    "foamToVTK failed; see the log.".into()
                };
                self.refresh_results();
            }
            None => {}
        }
    }

    pub fn cancel_run(&mut self) {
        if let Some(run) = &self.run {
            run.cancel();
        }
        self.status = "Cancelling…".into();
    }

    fn poll_run(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        let mut done = false;
        if let Some(run) = self.run.as_mut() {
            run.tick();
            events = run.drain();
            done = run.is_done();
        }
        if !events.is_empty() {
            ctx.request_repaint();
        }
        for event in events {
            match event {
                RunEvent::Log(line) => {
                    if self.task_log.len() < 20_000 {
                        self.task_log.push(line.clone());
                    }
                    self.log.push(line);
                    if self.log.len() > 500 {
                        self.log.remove(0);
                    }
                }
                RunEvent::Residual {
                    iteration,
                    field,
                    value,
                } => self.residuals.push(iteration, field, value),
                RunEvent::Done { success } => self.task_finished(success),
            }
        }
        if done {
            self.run = None;
        } else if self.run.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }
}

impl eframe::App for FlowForgeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_run(ui.ctx());
        self.poll_results();
        if self.results_job.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        shell::app_bar(self, ui);
        shell::ribbon(self, ui);
        shell::status_bar(self, ui);
        browser::panel(self, ui);
        panels::task_panel(self, ui);
        viewport::central(self, ui);
    }
}

/// A small channel case embedded so the app has something to show on first run.
fn demo_case() -> Case {
    let control = parse(CONTROL_DICT).expect("embedded controlDict");
    let schemes = parse(FV_SCHEMES).expect("embedded fvSchemes");
    let solution = parse(FV_SOLUTION).expect("embedded fvSolution");
    let transport = parse(TRANSPORT).expect("embedded transportProperties");
    let block = parse(BLOCK_MESH).expect("embedded blockMeshDict");

    Case {
        root: PathBuf::from("(demo)"),
        control_dict: Some(ControlDict { raw: control }),
        fv_schemes: Some(FvSchemes { raw: schemes }),
        fv_solution: Some(FvSolution { raw: solution }),
        transport: Some(transport),
        block_mesh: Some(BlockMeshDict::new(block)),
        turbulence: None,
        mrf: None,
        snappy: None,
        surface_features: None,
        decompose_par: None,
        fields: vec![
            FieldFile::new("p", parse(P_FIELD).expect("p")),
            FieldFile::new("U", parse(U_FIELD).expect("U")),
        ],
        missing: Vec::new(),
    }
}

const _HEADER: &str = r#"
FoamFile
{
    version 2.0;
    format ascii;
    class dictionary;
    object controlDict;
}
"#;

const CONTROL_DICT: &str = r#"
FoamFile { version 2.0; format ascii; class dictionary; object controlDict; }
application simpleFoam;
startFrom startTime;
startTime 0;
stopAt endTime;
endTime 2000;
deltaT 1;
writeControl timeStep;
writeInterval 100;
purgeWrite 0;
writeFormat ascii;
writePrecision 6;
writeCompression off;
timeFormat general;
timePrecision 6;
runTimeModifiable true;
functions
{
    residuals { type residuals; fields (p U); }
}
"#;

const FV_SCHEMES: &str = r#"
FoamFile { version 2.0; format ascii; class dictionary; object fvSchemes; }
ddtSchemes { default steadyState; }
gradSchemes { default Gauss linear; }
divSchemes
{
    default none;
    div(phi,U) Gauss linearUpwind grad(U);
    div(phi,k) Gauss upwind;
    div(phi,epsilon) Gauss upwind;
    div((nuEff*dev2(T(grad(U))))) Gauss linear;
}
laplacianSchemes { default Gauss linear corrected; }
interpolationSchemes { default linear; }
snGradSchemes { default corrected; }
"#;

const FV_SOLUTION: &str = r#"
FoamFile { version 2.0; format ascii; class dictionary; object fvSolution; }
solvers
{
    p
    {
        solver GAMG;
        tolerance 1e-06;
        relTol 0.01;
    }
    U
    {
        solver smoothSolver;
        smoother symGaussSeidel;
        tolerance 1e-06;
        relTol 0.1;
    }
}
SIMPLE
{
    nNonOrthogonalCorrectors 0;
    residualControl { p 1e-4; U 1e-5; }
}
relaxationFactors
{
    fields { p 0.3; }
    equations { U 0.7; }
}
"#;

const TRANSPORT: &str = r#"
FoamFile { version 2.0; format ascii; class dictionary; object transportProperties; }
nu 1e-05;
rho 1.225;
"#;

const BLOCK_MESH: &str = r#"
FoamFile { version 2.0; format ascii; class dictionary; object blockMeshDict; }
convertToMeters 1;
vertices
(
    (0 0 0) (4 0 0) (4 1 0) (0 1 0)
    (0 0 0.2) (4 0 0.2) (4 1 0.2) (0 1 0.2)
);
blocks
(
    hex (0 1 2 3 4 5 6 7) (80 20 1) simpleGrading (1 1 1)
);
boundary
(
    inlet  { type patch; faces ((0 4 7 3)); }
    outlet { type patch; faces ((1 2 6 5)); }
    walls  { type wall;  faces ((0 1 5 4) (3 7 6 2) (0 3 2 1) (4 5 6 7)); }
);
"#;

const P_FIELD: &str = r#"
FoamFile { version 2.0; format ascii; class volScalarField; object p; }
dimensions [0 2 -2 0 0 0 0];
internalField uniform 0;
boundaryField
{
    inlet  { type zeroGradient; }
    outlet { type fixedValue; value uniform 0; }
    walls  { type zeroGradient; }
}
"#;

const U_FIELD: &str = r#"
FoamFile { version 2.0; format ascii; class volVectorField; object U; }
dimensions [0 1 -1 0 0 0 0];
internalField uniform (0 0 0);
boundaryField
{
    inlet  { type fixedValue; value uniform (1 0 0); }
    outlet { type zeroGradient; }
    walls  { type noSlip; }
}
"#;

/// Shared UI helpers.
pub(crate) fn panel_frame(fill: egui::Color32) -> egui::Frame {
    egui::Frame::NONE
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(12, 8))
}

/// The last number in a dictionary value such as `[0 2 -1 0 0 0 0] 1e-05`.
fn last_number(value: &flowforge_openfoam::Value) -> Option<String> {
    flowforge_openfoam::writer::value_string(value)
        .split(|c: char| c.is_whitespace() || c == '[' || c == ']')
        .rev()
        .find(|word| word.parse::<f64>().is_ok())
        .map(str::to_owned)
}

pub(crate) fn muted(text: &str) -> egui::RichText {
    let t = theme::Tokens::get();
    egui::RichText::new(text).color(t.text_dim)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_surfaces(root: &std::path::Path) -> Vec<Surface> {
    let dir = root.join("constant/triSurface");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("stl"))
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    let mut surfaces: Vec<Surface> = paths
        .into_iter()
        .filter_map(|path| {
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("surface");
            let bytes = std::fs::read(&path).ok()?;
            flowforge_openfoam::stl::parse_surface(name, &bytes)
        })
        .collect();
    refine_for_depth_sort(&mut surfaces);
    surfaces
}

/// The viewport has no depth buffer: it sorts triangles far to near by their centres.
/// A few very large triangles (a hub cap fanned from its centre, a flat plate) sort
/// wrongly against the small triangles around them and paint over parts that are in
/// front. Splitting every triangle longer than 1/30 of the scene's size, by halving the
/// longest edge, keeps the sort right at a small cost (roughly area / edge² new faces).
#[cfg(not(target_arch = "wasm32"))]
fn refine_for_depth_sort(surfaces: &mut [Surface]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for surface in surfaces.iter() {
        for axis in 0..3 {
            min[axis] = min[axis].min(surface.min[axis]);
            max[axis] = max[axis].max(surface.max[axis]);
        }
    }
    let diagonal =
        ((max[0] - min[0]).powi(2) + (max[1] - min[1]).powi(2) + (max[2] - min[2]).powi(2)).sqrt();
    if !diagonal.is_finite() || diagonal <= 0.0 {
        return;
    }
    let limit = diagonal / 30.0;
    for surface in surfaces.iter_mut() {
        let mut out = Vec::with_capacity(surface.triangles.len());
        let mut stack: Vec<[[f32; 3]; 3]> = std::mem::take(&mut surface.triangles);
        while let Some(t) = stack.pop() {
            let len = |a: [f32; 3], b: [f32; 3]| {
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
            };
            let edges = [len(t[0], t[1]), len(t[1], t[2]), len(t[2], t[0])];
            let (i, longest) =
                edges
                    .iter()
                    .copied()
                    .enumerate()
                    .fold(
                        (0, 0.0f32),
                        |best, (i, e)| if e > best.1 { (i, e) } else { best },
                    );
            // The cap on the output keeps a pathological file from exhausting memory.
            if longest <= limit || out.len() + stack.len() > 400_000 {
                out.push(t);
                continue;
            }
            let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            let mid = [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ];
            stack.push([a, mid, c]);
            stack.push([mid, b, c]);
        }
        surface.triangles = out;
    }
}

/// The triSurface file stems that snappyHexMesh uses only to mark a cell or face zone
/// (`cellZone`/`faceZone` under `refinementSurfaces`), such as an MRF rotating region.
/// They are not walls, so the viewport starts with them hidden; drawn, they cover the
/// geometry inside them.
pub(crate) fn zone_surfaces(case: &Case) -> Vec<String> {
    let Some(snappy) = &case.snappy else {
        return Vec::new();
    };
    let Some(refinement) = snappy
        .get_dict("castellatedMeshControls")
        .and_then(|controls| controls.get_dict("refinementSurfaces"))
    else {
        return Vec::new();
    };
    let geometry = snappy.get_dict("geometry");
    let mut stems = Vec::new();
    for entry in &refinement.entries {
        let flowforge_openfoam::Value::Dict(spec) = &entry.value else {
            continue;
        };
        if spec.get("cellZone").is_none() && spec.get("faceZone").is_none() {
            continue;
        }
        // A geometry entry `file.stl { name region; }` maps the region back to its file.
        let file = geometry.and_then(|geometry| {
            geometry.entries.iter().find(|g| match &g.value {
                flowforge_openfoam::Value::Dict(d) => d.get_str("name") == Some(entry.key.as_str()),
                _ => false,
            })
        });
        let stem = file
            .map(|g| {
                g.key
                    .rsplit_once('.')
                    .map(|(s, _)| s)
                    .unwrap_or(&g.key)
                    .to_owned()
            })
            .unwrap_or_else(|| entry.key.clone());
        stems.push(stem);
    }
    stems
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn load_surfaces(_root: &std::path::Path) -> Vec<Surface> {
    Vec::new()
}

/// Returns the side length of a square RGBA (4 bytes/pixel) buffer of
/// `byte_len` bytes, or `None` if `byte_len` is not an exact `side*side*4`.
///
/// The app-bar logo asset has previously been swapped for a differently
/// sized export without anyone noticing (a 512x512 PNG got named
/// `flowforge-mark-64.png`); loading it with a hardcoded `[64, 64]` caused
/// `ColorImage::from_rgba_unmultiplied` to hard-panic at startup. Deriving
/// the dimensions from the actual buffer, instead of assuming them, turns
/// that class of mismatch into a loud, recoverable `None` here rather than
/// a panic inside egui.
fn square_rgba_side(byte_len: usize) -> Option<usize> {
    let pixels = byte_len / 4;
    if pixels * 4 != byte_len {
        return None;
    }
    let side = (pixels as f64).sqrt().round() as usize;
    (side * side == pixels).then_some(side)
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes: &[u8] = include_bytes!("../../../packaging/flowforge-mark-64.rgba");
    let side = square_rgba_side(bytes.len())?;
    Some(ctx.load_texture(
        "flowforge-logo",
        egui::ColorImage::from_rgba_unmultiplied([side, side], bytes),
        egui::TextureOptions::LINEAR,
    ))
}

#[cfg(test)]
mod logo_tests {
    use super::square_rgba_side;

    #[test]
    fn accepts_true_64x64_rgba() {
        assert_eq!(square_rgba_side(64 * 64 * 4), Some(64));
    }

    #[test]
    fn rejects_non_square_byte_count() {
        // One byte short of a square RGBA buffer must not be accepted as 64x64.
        assert_eq!(square_rgba_side(64 * 64 * 4 - 1), None);
    }

    #[test]
    fn derives_side_from_actual_length_not_a_hardcoded_guess() {
        // This is the exact shape of the regression: an asset that is square RGBA
        // but at the wrong resolution (512x512, not 64x64) must be reported as its
        // own true size rather than silently treated as 64x64.
        assert_eq!(square_rgba_side(512 * 512 * 4), Some(512));
    }
}
