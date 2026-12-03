//! OpenFOAM case model and dictionary engine.
//!
//! The crate is pure Rust and compiles for native and `wasm32`: the GUI can use
//! it to inspect and edit a case in the browser, while the actual solver runs on
//! a native host (see `flowforge-backend`).

#![forbid(unsafe_code)]

pub mod ast;
pub mod blockmesh;
pub mod case;
pub mod error;
pub mod fields;
pub mod lexer;
pub mod parser;
pub mod pipeline;
pub mod results;
pub mod stl;
pub mod writer;

pub use ast::{Dict, Entry, Value};
pub use blockmesh::{Block, BlockMeshDict, BoundaryPatch, MeshSummary};
pub use case::{Case, ControlDict, FvSchemes, FvSolution, TurbulenceProperties};
pub use error::Error;
pub use fields::{FieldFile, Patch};
pub use parser::parse;
pub use pipeline::{CheckMeshReport, MeshLayout, Task};
pub use results::{FieldStats, ResultsScan};
pub use stl::Surface;
pub use writer::write;

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(source: &str) -> Dict {
        let parsed = parse(source).expect("parse");
        let written = write(&parsed);
        let reparsed = parse(&written).expect("reparse");
        assert_eq!(parsed, reparsed, "round trip changed the AST:\n{written}");
        parsed
    }

    #[test]
    fn parses_and_round_trips_simple_entries() {
        let dict = round_trip("application simpleFoam;\n\nstartTime 0;\nendTime 1000;\n");
        assert_eq!(dict.get_str("application"), Some("simpleFoam"));
        assert_eq!(dict.get_f64("endTime"), Some(1000.0));
    }

    #[test]
    fn skips_comments_and_keeps_quoting() {
        let source = r#"
// line comment
a "hello world";
/* block
   comment */
b 1.5e-3;
"#;
        let dict = round_trip(source);
        assert_eq!(dict.get("a"), Some(&Value::Quoted("hello world".into())));
        match dict.get("b") {
            Some(Value::Number(v, text)) => {
                assert!((v - 0.0015).abs() < 1e-12);
                assert_eq!(text, "1.5e-3");
            }
            other => panic!("unexpected b: {other:?}"),
        }
    }

    #[test]
    fn parses_nested_dicts_lists_and_brackets() {
        let source = r#"
solvers
{
    p
    {
        solver PCG;
        tolerance 1e-06;
    }
}
dimensions [ 0 1 -1 0 0 0 0 ];
libs ( "libA.so" "libB.so" );
"#;
        let dict = round_trip(source);
        assert_eq!(
            dict.get_dict("solvers")
                .and_then(|s| s.get_dict("p"))
                .and_then(|p| p.get_str("solver")),
            Some("PCG")
        );
        assert_eq!(
            dict.get("dimensions")
                .and_then(Value::as_list)
                .map(|l| l.len()),
            Some(7)
        );
        assert_eq!(
            dict.get("libs").and_then(Value::as_list).map(|l| l.len()),
            Some(2)
        );
    }

    #[test]
    fn preserves_directives() {
        let source = "#include \"initialConditions\"\napplication simpleFoam;\n";
        let dict = round_trip(source);
        assert!(dict.entries[0].key.starts_with("#include"));
    }

    #[test]
    fn keeps_multi_token_values_as_a_sequence() {
        let dict = round_trip("internalField uniform 0;\n");
        match dict.get("internalField") {
            Some(Value::Sequence(items)) => {
                assert_eq!(items.len(), 2);
                assert_eq!(items[0], Value::Word("uniform".into()));
            }
            other => panic!("unexpected internalField: {other:?}"),
        }
    }

    #[test]
    fn field_patch_type_can_be_read_and_changed() {
        let source = r#"
class volScalarField;
dimensions [0 0 0 0 0 0 0];
internalField uniform 0;
boundaryField
{
    inlet { type fixedValue; value uniform 1; }
    outlet { type zeroGradient; }
}
"#;
        let mut field = FieldFile::new("p", parse(source).unwrap());
        assert_eq!(field.patch_type("inlet"), Some("fixedValue"));
        assert_eq!(field.patches().len(), 2);
        assert!(field.set_patch_type("inlet", "zeroGradient"));
        assert_eq!(field.patch_type("inlet"), Some("zeroGradient"));
        assert!(field.set_patch_uniform("inlet", "value", Value::Number(0.0, "0".into())));
        // The edit survives a write and reparse.
        let text = write(&field.raw);
        let field2 = FieldFile::new("p", parse(&text).unwrap());
        assert_eq!(field2.patch_type("inlet"), Some("zeroGradient"));
    }

    #[test]
    fn block_mesh_counts_cells_and_patches() {
        let source = r#"
convertToMeters 1;
vertices ( (0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) );
blocks
(
    hex (0 1 2 3 4 5 6 7) (20 20 1) simpleGrading (1 1 1)
);
boundary
(
    inlet  { type patch; faces ( (0 1 2 3) ); }
    outlet { type patch; faces ( (4 5 6 7) ); }
);
"#;
        let dict = round_trip(source);
        let mesh = BlockMeshDict::new(dict);
        assert_eq!(mesh.vertices().len(), 8);
        assert_eq!(mesh.blocks().len(), 1);
        assert_eq!(mesh.cell_count(), 400);
        assert_eq!(mesh.boundary().len(), 2);
        assert_eq!(mesh.summary().patches[0].name, "inlet");
    }

    #[test]
    fn control_dict_reads_typed_values() {
        let source = r#"
application simpleFoam;
startFrom startTime;
startTime 0;
endTime 2000;
deltaT 1;
writeControl timeStep;
writeInterval 100;
functions
{
    residuals { type residuals; }
}
"#;
        let control = ControlDict {
            raw: parse(source).unwrap(),
        };
        assert_eq!(control.application(), Some("simpleFoam"));
        assert_eq!(control.end_time(), Some(2000.0));
        assert_eq!(control.delta_t(), Some(1.0));
        assert_eq!(control.functions(), vec!["residuals".to_string()]);
    }

    #[test]
    fn fv_solution_lists_solvers_and_algorithm() {
        let source = r#"
solvers
{
    p { solver GAMG; tolerance 1e-06; }
    U { solver smoothSolver; }
}
SIMPLE { nCorrectors 2; }
"#;
        let solution = FvSolution {
            raw: parse(source).unwrap(),
        };
        assert_eq!(solution.solvers(), vec!["p".to_string(), "U".to_string()]);
        assert_eq!(solution.algorithm(), Some("SIMPLE"));
        assert_eq!(solution.n_correctors(), Some(2.0));
    }

    #[test]
    fn case_load_edit_save_round_trips() {
        let dir = temp_dir("case-round-trip");
        std::fs::create_dir_all(dir.join("system")).unwrap();
        std::fs::create_dir_all(dir.join("0")).unwrap();
        std::fs::write(
            dir.join("system/controlDict"),
            "application simpleFoam;\nendTime 100;\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("0/p"),
            "class volScalarField;\nboundaryField\n{\n    inlet { type fixedValue; value uniform 1; }\n}\n",
        )
        .unwrap();

        let mut case = Case::load(&dir).unwrap();
        assert_eq!(case.control_dict.as_ref().unwrap().end_time(), Some(100.0));
        assert_eq!(case.patch_names(), vec!["inlet".to_string()]);

        case.control_dict.as_mut().unwrap().set_end_time(250.0);
        case.field_mut("p")
            .unwrap()
            .set_patch_type("inlet", "zeroGradient");

        let out = temp_dir("case-round-trip-out");
        case.save(&out).unwrap();

        let reloaded = Case::load(&out).unwrap();
        assert_eq!(
            reloaded.control_dict.as_ref().unwrap().end_time(),
            Some(250.0)
        );
        assert_eq!(
            reloaded.field("p").unwrap().patch_type("inlet"),
            Some("zeroGradient")
        );

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("flowforge-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn turbulence_properties_reads_ras_model() {
        let mut raw = Dict::new();
        let ras = raw.ensure_dict("RAS");
        ras.set_str("RASModel", "kOmegaSST");
        ras.set("turbulence", Value::Bool(true));
        raw.set_str("simulationType", "RAS");
        let props = case::TurbulenceProperties { raw };
        assert_eq!(props.simulation_type(), Some("RAS"));
        assert_eq!(props.model(), Some("kOmegaSST"));
    }

    #[test]
    fn turbulence_properties_set_model_writes_ras_block() {
        let mut props = case::TurbulenceProperties { raw: Dict::new() };
        props.set_model("kEpsilon");
        assert_eq!(props.simulation_type(), Some("RAS"));
        assert_eq!(props.model(), Some("kEpsilon"));
        let ras = props.raw.get_dict("RAS").expect("RAS sub-dict");
        assert_eq!(ras.get("turbulence"), Some(&Value::Bool(true)));
    }

    #[test]
    fn turbulence_properties_set_model_laminar_clears_ras() {
        let mut props = case::TurbulenceProperties { raw: Dict::new() };
        props.set_model("kOmegaSST");
        props.set_model("laminar");
        assert_eq!(props.simulation_type(), Some("laminar"));
        assert_eq!(props.model(), None);
    }

    #[test]
    fn case_load_without_new_dicts_leaves_them_none() {
        let dir = temp_dir("case-no-extra-dicts");
        std::fs::create_dir_all(dir.join("system")).unwrap();
        std::fs::create_dir_all(dir.join("0")).unwrap();
        std::fs::write(dir.join("system/controlDict"), "application simpleFoam;\n").unwrap();

        let case = Case::load(&dir).unwrap();
        assert!(case.turbulence.is_none());
        assert!(case.mrf.is_none());
        assert!(case.snappy.is_none());
        assert!(case.surface_features.is_none());
        assert!(case.decompose_par.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn case_round_trip_includes_new_dictionaries() {
        let dir = temp_dir("case-with-extra-dicts");
        std::fs::create_dir_all(dir.join("system")).unwrap();
        std::fs::create_dir_all(dir.join("constant")).unwrap();
        std::fs::create_dir_all(dir.join("0")).unwrap();
        std::fs::write(dir.join("system/controlDict"), "application simpleFoam;\n").unwrap();
        std::fs::write(
            dir.join("constant/turbulenceProperties"),
            "simulationType RAS;\nRAS\n{\n    RASModel kOmegaSST;\n    turbulence on;\n    printCoeffs on;\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("constant/MRFProperties"),
            "rotorZone\n{\n    cellZone rotorZone;\n    active true;\n    origin (0 0 0);\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("system/snappyHexMeshDict"),
            "castellatedMesh true;\nsnap true;\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("system/surfaceFeatureExtractDict"),
            "blades.stl\n{\n    extractionMethod extractFromSurface;\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("system/decomposeParDict"),
            "numberOfSubdomains 16;\nmethod scotch;\n",
        )
        .unwrap();

        let mut case = Case::load(&dir).unwrap();
        assert_eq!(case.turbulence.as_ref().unwrap().model(), Some("kOmegaSST"));
        assert!(case.mrf.is_some());
        assert!(case.snappy.is_some());
        assert!(case.surface_features.is_some());
        assert_eq!(
            case.decompose_par
                .as_ref()
                .unwrap()
                .get_f64("numberOfSubdomains"),
            Some(16.0)
        );

        case.turbulence.as_mut().unwrap().set_model("kEpsilon");

        let out = temp_dir("case-with-extra-dicts-out");
        case.save(&out).unwrap();
        let reloaded = Case::load(&out).unwrap();
        assert_eq!(
            reloaded.turbulence.as_ref().unwrap().model(),
            Some("kEpsilon")
        );
        assert!(reloaded.mrf.is_some());
        assert!(reloaded.snappy.is_some());
        assert!(reloaded.surface_features.is_some());
        assert_eq!(
            reloaded
                .decompose_par
                .as_ref()
                .unwrap()
                .get_f64("numberOfSubdomains"),
            Some(16.0)
        );

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
    }
}
