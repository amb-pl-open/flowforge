//! A complete OpenFOAM case: load typed views, edit, and write back.

use std::path::{Path, PathBuf};

use crate::ast::{Dict, Value};
use crate::blockmesh::BlockMeshDict;
use crate::error::Error;
use crate::fields::FieldFile;
use crate::parser::parse;
use crate::writer::write;

/// `system/controlDict`.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlDict {
    pub raw: Dict,
}

impl ControlDict {
    pub fn application(&self) -> Option<&str> {
        self.raw.get_str("application")
    }

    pub fn set_application(&mut self, app: &str) {
        self.raw.set_str("application", app);
    }

    pub fn start_from(&self) -> Option<&str> {
        self.raw.get_str("startFrom")
    }

    pub fn start_time(&self) -> Option<f64> {
        self.raw.get_f64("startTime")
    }

    pub fn end_time(&self) -> Option<f64> {
        self.raw.get_f64("endTime")
    }

    pub fn set_end_time(&mut self, value: f64) {
        self.raw.set_number("endTime", value);
    }

    pub fn delta_t(&self) -> Option<f64> {
        self.raw.get_f64("deltaT")
    }

    pub fn set_delta_t(&mut self, value: f64) {
        self.raw.set_number("deltaT", value);
    }

    pub fn write_interval(&self) -> Option<f64> {
        self.raw.get_f64("writeInterval")
    }

    pub fn write_control(&self) -> Option<&str> {
        self.raw.get_str("writeControl")
    }

    /// Names of the function objects enabled by `functions`.
    pub fn functions(&self) -> Vec<String> {
        match self.raw.get("functions") {
            Some(Value::Dict(d)) => d.entries.iter().map(|e| e.key.clone()).collect(),
            Some(Value::List(items)) => items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// `system/fvSchemes`.
#[derive(Clone, Debug, PartialEq)]
pub struct FvSchemes {
    pub raw: Dict,
}

impl FvSchemes {
    pub fn categories(&self) -> Vec<String> {
        self.raw
            .entries
            .iter()
            .filter(|e| matches!(e.value, Value::Dict(_)))
            .map(|e| e.key.clone())
            .collect()
    }

    pub fn schemes(&self, category: &str) -> Vec<(String, String)> {
        match self.raw.get_dict(category) {
            Some(d) => d
                .entries
                .iter()
                .map(|e| (e.key.clone(), e.value.summary()))
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn set_scheme(&mut self, category: &str, name: &str, scheme: &str) {
        self.raw.ensure_dict(category).set_str(name, scheme);
    }
}

/// `system/fvSolution`.
#[derive(Clone, Debug, PartialEq)]
pub struct FvSolution {
    pub raw: Dict,
}

impl FvSolution {
    pub fn solvers(&self) -> Vec<String> {
        match self.raw.get_dict("solvers") {
            Some(d) => d.entries.iter().map(|e| e.key.clone()).collect(),
            None => Vec::new(),
        }
    }

    pub fn solver(&self, field: &str) -> Option<&Dict> {
        self.raw.get_dict("solvers").and_then(|d| d.get_dict(field))
    }

    pub fn algorithm(&self) -> Option<&str> {
        ["SIMPLE", "PIMPLE", "PISO"]
            .into_iter()
            .find(|name| self.raw.get_dict(name).is_some())
    }

    pub fn n_correctors(&self) -> Option<f64> {
        self.raw
            .get_dict("SIMPLE")
            .and_then(|d| d.get_f64("nCorrectors"))
    }
}

/// `constant/turbulenceProperties`.
#[derive(Clone, Debug, PartialEq)]
pub struct TurbulenceProperties {
    pub raw: Dict,
}

impl TurbulenceProperties {
    pub fn simulation_type(&self) -> Option<&str> {
        self.raw.get_str("simulationType")
    }

    /// The RAS or LES turbulence model name, e.g. `kOmegaSST`. `None` for a
    /// laminar case, or one with neither block present.
    pub fn model(&self) -> Option<&str> {
        self.raw
            .get_dict("RAS")
            .and_then(|d| d.get_str("RASModel"))
            .or_else(|| self.raw.get_dict("LES").and_then(|d| d.get_str("LESModel")))
    }

    /// Sets the turbulence model, writing both `simulationType` and the
    /// matching `RAS { RASModel <model>; turbulence on; printCoeffs on; }`
    /// block. `"laminar"` clears `simulationType` to `laminar` and drops any
    /// existing RAS block instead.
    pub fn set_model(&mut self, model: &str) {
        if model.eq_ignore_ascii_case("laminar") {
            self.raw.set_str("simulationType", "laminar");
            self.raw.remove("RAS");
            self.raw.remove("LES");
            return;
        }
        self.raw.set_str("simulationType", "RAS");
        let ras = self.raw.ensure_dict("RAS");
        ras.set_str("RASModel", model);
        ras.set("turbulence", Value::Bool(true));
        ras.set("printCoeffs", Value::Bool(true));
    }
}

/// The whole case on disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub root: PathBuf,
    pub control_dict: Option<ControlDict>,
    pub fv_schemes: Option<FvSchemes>,
    pub fv_solution: Option<FvSolution>,
    pub transport: Option<Dict>,
    pub block_mesh: Option<BlockMeshDict>,
    /// `constant/turbulenceProperties`.
    pub turbulence: Option<TurbulenceProperties>,
    /// `constant/MRFProperties` — raw; FlowForge round-trips it but does
    /// not yet offer typed editing of rotor zones.
    pub mrf: Option<Dict>,
    /// `system/snappyHexMeshDict` — raw.
    pub snappy: Option<Dict>,
    /// `system/surfaceFeatureExtractDict` — raw.
    pub surface_features: Option<Dict>,
    /// `system/decomposeParDict` — raw.
    pub decompose_par: Option<Dict>,
    pub fields: Vec<FieldFile>,
    /// Paths (relative to the case root) that were absent when loading.
    pub missing: Vec<String>,
}

impl Case {
    pub fn load(root: impl AsRef<Path>) -> Result<Case, Error> {
        let root = root.as_ref().to_path_buf();
        let mut missing = Vec::new();

        let control_dict =
            read_dict(&root, "system/controlDict", &mut missing)?.map(|raw| ControlDict { raw });
        let fv_schemes =
            read_dict(&root, "system/fvSchemes", &mut missing)?.map(|raw| FvSchemes { raw });
        let fv_solution =
            read_dict(&root, "system/fvSolution", &mut missing)?.map(|raw| FvSolution { raw });
        let transport = read_dict(&root, "constant/transportProperties", &mut missing)?;
        let block_mesh = read_dict(&root, "system/blockMeshDict", &mut missing)?
            .or_else(|| {
                read_dict(&root, "constant/blockMeshDict", &mut missing)
                    .ok()
                    .flatten()
            })
            .map(BlockMeshDict::new);
        let turbulence = read_dict(&root, "constant/turbulenceProperties", &mut missing)?
            .map(|raw| TurbulenceProperties { raw });
        let mrf = read_dict(&root, "constant/MRFProperties", &mut missing)?;
        let snappy = read_dict(&root, "system/snappyHexMeshDict", &mut missing)?;
        let surface_features =
            read_dict(&root, "system/surfaceFeatureExtractDict", &mut missing)?;
        let decompose_par = read_dict(&root, "system/decomposeParDict", &mut missing)?;

        let mut fields = Vec::new();
        let zero = root.join("0");
        match std::fs::read_dir(&zero) {
            Ok(dir) => {
                let mut paths: Vec<PathBuf> = dir
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_file())
                    .collect();
                paths.sort();
                for path in paths {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let source = std::fs::read_to_string(&path)
                        .map_err(|e| Error::io(path.display().to_string(), e))?;
                    fields.push(FieldFile::new(name, parse(&source)?));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => missing.push("0/".into()),
            Err(e) => return Err(Error::io(zero.display().to_string(), e)),
        }

        Ok(Case {
            root,
            control_dict,
            fv_schemes,
            fv_solution,
            transport,
            block_mesh,
            turbulence,
            mrf,
            snappy,
            surface_features,
            decompose_par,
            fields,
            missing,
        })
    }

    /// Write every loaded file back under `root`, creating directories.
    ///
    /// Returns any non-fatal warnings about the save (e.g. a meshing case
    /// saved without its `constant/triSurface/` geometry) rather than
    /// failing outright — the files that were written are still valid, the
    /// case is just incomplete at the new location.
    pub fn save(&self, root: impl AsRef<Path>) -> Result<Vec<String>, Error> {
        let root = root.as_ref();
        let mut warnings = Vec::new();
        if let Some(file) = &self.control_dict {
            write_file(root, "system/controlDict", &file.raw)?;
        }
        if let Some(file) = &self.fv_schemes {
            write_file(root, "system/fvSchemes", &file.raw)?;
        }
        if let Some(file) = &self.fv_solution {
            write_file(root, "system/fvSolution", &file.raw)?;
        }
        if let Some(dict) = &self.transport {
            write_file(root, "constant/transportProperties", dict)?;
        }
        if let Some(file) = &self.block_mesh {
            write_file(root, "system/blockMeshDict", &file.raw)?;
        }
        if let Some(props) = &self.turbulence {
            write_file(root, "constant/turbulenceProperties", &props.raw)?;
        }
        if let Some(dict) = &self.mrf {
            write_file(root, "constant/MRFProperties", dict)?;
        }
        if let Some(dict) = &self.snappy {
            write_file(root, "system/snappyHexMeshDict", dict)?;
        }
        if let Some(dict) = &self.surface_features {
            write_file(root, "system/surfaceFeatureExtractDict", dict)?;
        }
        if let Some(dict) = &self.decompose_par {
            write_file(root, "system/decomposeParDict", dict)?;
        }
        for field in &self.fields {
            write_file(root, &format!("0/{}", field.name), &field.raw)?;
        }
        if self.snappy.is_some() && !root.join("constant/triSurface").exists() {
            warnings.push(format!(
                "{} has a snappyHexMeshDict but no constant/triSurface/ — the \
                 geometry STLs were not copied, so the case will not mesh \
                 correctly until they are added",
                root.display()
            ));
        }
        Ok(warnings)
    }

    pub fn field(&self, name: &str) -> Option<&FieldFile> {
        self.fields.iter().find(|f| f.name == name)
    }

    pub fn field_mut(&mut self, name: &str) -> Option<&mut FieldFile> {
        self.fields.iter_mut().find(|f| f.name == name)
    }

    /// Every patch name across all fields, deduplicated in first-seen order.
    pub fn patch_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for field in &self.fields {
            for patch in field.patches() {
                if !out.contains(&patch.name) {
                    out.push(patch.name);
                }
            }
        }
        out
    }
}

fn read_dict(root: &Path, rel: &str, missing: &mut Vec<String>) -> Result<Option<Dict>, Error> {
    let path = root.join(rel);
    match std::fs::read_to_string(&path) {
        Ok(source) => parse(&source).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            missing.push(rel.to_owned());
            Ok(None)
        }
        Err(e) => Err(Error::io(path.display().to_string(), e)),
    }
}

fn write_file(root: &Path, rel: &str, dict: &Dict) -> Result<(), Error> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent.display().to_string(), e))?;
    }
    std::fs::write(&path, write(dict)).map_err(|e| Error::io(path.display().to_string(), e))
}
