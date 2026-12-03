//! Command pipelines for the workbench tasks.
//!
//! A task (generate mesh, check mesh, solve, export) becomes an ordered list of
//! OpenFOAM programs. Both runners (the local backend and `flowforge-server`)
//! accept only steps that pass [`validate_step`], so a request can never smuggle
//! shell syntax or an arbitrary program onto the solver host.
//!
//! The module is pure string logic and stays wasm-safe.

use serde::{Deserialize, Serialize};

/// What the user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    /// Build the mesh (blockMesh, then snappyHexMesh when the case has one), then check it.
    Mesh,
    /// Run checkMesh on the current mesh.
    CheckMesh,
    /// Run the solver, optionally meshing first.
    Solve,
    /// Write VTK files for ParaView from the latest time.
    ExportVtk,
}

impl Task {
    pub fn label(self) -> &'static str {
        match self {
            Task::Mesh => "Generate mesh",
            Task::CheckMesh => "Check mesh",
            Task::Solve => "Solve",
            Task::ExportVtk => "Export VTK",
        }
    }
}

/// Which meshing dictionaries a case carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshLayout {
    pub block_mesh: bool,
    pub snappy: bool,
    /// `system/surfaceFeatureExtractDict` (ESI OpenFOAM).
    pub feature_extract: bool,
    /// `system/surfaceFeaturesDict` (Foundation OpenFOAM).
    pub features: bool,
}

impl MeshLayout {
    /// A short description for the Mesh panel.
    pub fn method(&self) -> &'static str {
        match (self.block_mesh, self.snappy) {
            (true, true) => "blockMesh + snappyHexMesh",
            (true, false) => "blockMesh",
            (false, true) => "snappyHexMesh (no background blockMeshDict)",
            (false, false) => "none: add a blockMeshDict",
        }
    }

    /// The meshing steps, in order. Empty when the case has no meshing dictionary.
    pub fn mesh_steps(&self) -> Vec<String> {
        let mut steps = Vec::new();
        if self.block_mesh {
            steps.push("blockMesh".to_owned());
        }
        if self.snappy {
            if self.feature_extract {
                steps.push("surfaceFeatureExtract".to_owned());
            } else if self.features {
                steps.push("surfaceFeatures".to_owned());
            }
            steps.push("snappyHexMesh -overwrite".to_owned());
        }
        steps
    }
}

/// The ordered steps for a task.
pub fn steps(task: Task, layout: &MeshLayout, solver: &str, mesh_first: bool) -> Vec<String> {
    match task {
        Task::Mesh => {
            let mut steps = layout.mesh_steps();
            steps.push("checkMesh".to_owned());
            steps
        }
        Task::CheckMesh => vec!["checkMesh".to_owned()],
        Task::Solve => {
            let mut steps = if mesh_first {
                layout.mesh_steps()
            } else {
                Vec::new()
            };
            let solver = solver.trim();
            steps.push(if solver.is_empty() {
                "simpleFoam".to_owned()
            } else {
                solver.to_owned()
            });
            steps
        }
        Task::ExportVtk => vec!["foamToVTK -latestTime".to_owned()],
    }
}

/// Utilities a runner may start besides the solvers.
pub const UTILITIES: &[&str] = &[
    "blockMesh",
    "surfaceFeatureExtract",
    "surfaceFeatures",
    "snappyHexMesh",
    "checkMesh",
    "foamToVTK",
    "decomposePar",
    "reconstructPar",
    "renumberMesh",
    "potentialFoam",
];

/// Flags a step may carry.
pub const FLAGS: &[&str] = &["-overwrite", "-latestTime", "-constant"];

/// True for a solver-like program name: letters and digits ending in `Foam`.
pub fn is_solver_name(name: &str) -> bool {
    name.len() > 4
        && name.ends_with("Foam")
        && name.chars().all(|c| c.is_ascii_alphanumeric())
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
}

/// Check one step and return its words. Rejects anything outside the allow-lists.
pub fn validate_step(step: &str) -> Result<Vec<String>, String> {
    let words: Vec<String> = step.split_whitespace().map(str::to_owned).collect();
    let Some(program) = words.first() else {
        return Err("empty step".into());
    };
    if !(UTILITIES.contains(&program.as_str()) || is_solver_name(program)) {
        return Err(format!("program not allowed: {program}"));
    }
    for flag in &words[1..] {
        if !FLAGS.contains(&flag.as_str()) {
            return Err(format!("flag not allowed for {program}: {flag}"));
        }
    }
    Ok(words)
}

/// Turn validated steps into one shell fragment: each step announced with a
/// marker line, stopped at the first failure, stderr folded into stdout.
pub fn script(steps: &[String]) -> Result<String, String> {
    if steps.is_empty() {
        return Err("no steps to run".into());
    }
    let total = steps.len();
    let mut parts = Vec::with_capacity(total);
    for (index, step) in steps.iter().enumerate() {
        let words = validate_step(step)?;
        let line = words.join(" ");
        parts.push(format!(
            "echo '{STEP_MARKER} {}/{total}: {line}' && {line}",
            index + 1
        ));
    }
    Ok(format!("exec 2>&1; {}", parts.join(" && ")))
}

/// Prefix of the line each runner prints before a step.
pub const STEP_MARKER: &str = "==> FlowForge step";

/// What checkMesh reported.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckMeshReport {
    pub points: Option<u64>,
    pub faces: Option<u64>,
    pub cells: Option<u64>,
    pub max_aspect_ratio: Option<f64>,
    pub max_non_orthogonality: Option<f64>,
    pub average_non_orthogonality: Option<f64>,
    pub max_skewness: Option<f64>,
    pub min_volume: Option<f64>,
    /// `***` lines: the checks that failed, in checkMesh's own words.
    pub failures: Vec<String>,
    /// `Some(true)` for "Mesh OK.", `Some(false)` for "Failed n mesh checks.".
    pub ok: Option<bool>,
}

impl CheckMeshReport {
    pub fn is_empty(&self) -> bool {
        *self == CheckMeshReport::default()
    }
}

fn first_number(text: &str) -> Option<f64> {
    text.split(|c: char| c.is_whitespace() || c == '=' || c == ',' || c == ':')
        .find_map(|word| word.trim_end_matches('.').parse::<f64>().ok())
}

/// Read checkMesh output. Unknown lines are ignored, so any OpenFOAM version works.
pub fn parse_check_mesh<'a>(lines: impl IntoIterator<Item = &'a str>) -> CheckMeshReport {
    let mut report = CheckMeshReport::default();
    for raw in lines {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("points:") {
            report.points = first_number(rest).map(|v| v as u64);
        } else if let Some(rest) = line.strip_prefix("faces:") {
            report.faces = first_number(rest).map(|v| v as u64);
        } else if let Some(rest) = line.strip_prefix("cells:") {
            report.cells = first_number(rest).map(|v| v as u64);
        } else if line.starts_with("***") {
            report
                .failures
                .push(line.trim_start_matches('*').trim().to_owned());
        }
        if let Some(rest) = line.split("Max aspect ratio =").nth(1) {
            report.max_aspect_ratio = first_number(rest);
        }
        if let Some(rest) = line.split("non-orthogonality Max:").nth(1) {
            report.max_non_orthogonality = first_number(rest);
            if let Some(avg) = rest.split("average:").nth(1) {
                report.average_non_orthogonality = first_number(avg);
            }
        }
        if let Some(rest) = line.split("Max skewness =").nth(1) {
            report.max_skewness = first_number(rest);
        }
        if let Some(rest) = line.split("Min volume =").nth(1) {
            report.min_volume = first_number(rest);
        }
        if line == "Mesh OK." {
            report.ok = Some(true);
        } else if line.starts_with("Failed ") && line.contains("mesh check") {
            report.ok = Some(false);
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHECK_MESH: &str = r#"
Mesh stats
    points:           25012
    faces:            49180
    internal faces:   24170
    cells:            12225
Checking geometry...
    Overall domain bounding box (-0.0206 -0.0254 -0.0005) (0.29 0.0254 0.0005)
    Mesh has 2 geometric (non-empty/wedge) directions (1 1 0)
    Max cell openness = 2.2e-16 OK.
    Max aspect ratio = 6.27 OK.
    Minimum face area = 3.3e-08. Maximum face area = 1.9e-05.  Face area magnitudes OK.
    Min volume = 1.6e-11. Max volume = 1.5e-08.  Total volume = 2.1e-06.  Cell volumes OK.
    Mesh non-orthogonality Max: 5.95 average: 1.53
    Non-orthogonality check OK.
    Face pyramids OK.
    Max skewness = 0.24 OK.
    Coupled point location match (average 0) OK.

Mesh OK.
"#;

    #[test]
    fn reads_a_clean_check_mesh() {
        let report = parse_check_mesh(CHECK_MESH.lines());
        assert_eq!(report.points, Some(25012));
        assert_eq!(report.faces, Some(49180));
        assert_eq!(report.cells, Some(12225));
        assert_eq!(report.max_aspect_ratio, Some(6.27));
        assert_eq!(report.max_non_orthogonality, Some(5.95));
        assert_eq!(report.average_non_orthogonality, Some(1.53));
        assert_eq!(report.max_skewness, Some(0.24));
        assert_eq!(report.min_volume, Some(1.6e-11));
        assert!(report.failures.is_empty());
        assert_eq!(report.ok, Some(true));
    }

    #[test]
    fn reads_failed_checks() {
        let text = "    cells:  10\n ***Max skewness = 5.1, 12 highly skew faces detected which may impair the quality of the results\n\nFailed 1 mesh checks.\n";
        let report = parse_check_mesh(text.lines());
        assert_eq!(report.cells, Some(10));
        assert_eq!(report.max_skewness, Some(5.1));
        assert_eq!(report.failures.len(), 1);
        assert!(report.failures[0].starts_with("Max skewness"));
        assert_eq!(report.ok, Some(false));
    }

    #[test]
    fn mesh_steps_follow_the_case_layout() {
        let block = MeshLayout {
            block_mesh: true,
            ..Default::default()
        };
        assert_eq!(
            steps(Task::Mesh, &block, "", false),
            ["blockMesh", "checkMesh"]
        );
        let snappy = MeshLayout {
            block_mesh: true,
            snappy: true,
            feature_extract: true,
            features: false,
        };
        assert_eq!(
            steps(Task::Solve, &snappy, "simpleFoam", true),
            [
                "blockMesh",
                "surfaceFeatureExtract",
                "snappyHexMesh -overwrite",
                "simpleFoam"
            ]
        );
        assert_eq!(
            steps(Task::Solve, &snappy, "pimpleFoam", false),
            ["pimpleFoam"]
        );
        assert_eq!(
            steps(Task::ExportVtk, &snappy, "", false),
            ["foamToVTK -latestTime"]
        );
    }

    #[test]
    fn rejects_programs_and_shell_syntax_outside_the_allow_list() {
        assert!(validate_step("simpleFoam").is_ok());
        assert!(validate_step("snappyHexMesh -overwrite").is_ok());
        assert!(validate_step("rm -rf /").is_err());
        assert!(validate_step("simpleFoam; rm -rf ~").is_err());
        assert!(validate_step("blockMesh && curl x").is_err());
        assert!(validate_step("foamToVTK -case /etc").is_err());
        assert!(validate_step("$(id)Foam").is_err());
        assert!(validate_step("Foam").is_err());
        assert!(validate_step("").is_err());
    }

    #[test]
    fn script_marks_each_step_and_stops_on_failure() {
        let text = script(&["blockMesh".into(), "simpleFoam".into()]).unwrap();
        assert_eq!(
            text,
            "exec 2>&1; echo '==> FlowForge step 1/2: blockMesh' && blockMesh && echo '==> FlowForge step 2/2: simpleFoam' && simpleFoam"
        );
        assert!(script(&["ls".into()]).is_err());
        assert!(script(&[]).is_err());
    }
}
