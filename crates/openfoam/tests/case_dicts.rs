//! Gate test: every dictionary FlowForge's Case model reads from a
//! snappyHexMesh + MRF case (a made-up axial fan in a duct) must
//! round-trip losslessly through parse -> write -> parse. If any of
//! these fail, the plan says to store that dict as raw text rather than
//! a parsed Dict rather than ship a lossy round-trip of a meshing
//! dictionary.

use flowforge_openfoam::{parse, write};

const FIXTURE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/axial-fan-mrf");

fn round_trip(rel_path: &str) {
    let path = format!("{FIXTURE_ROOT}/{rel_path}");
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {path}: {e}"));

    let first = parse(&source).unwrap_or_else(|e| panic!("first parse of {rel_path}: {e}"));
    let written = write(&first);
    let second = parse(&written).unwrap_or_else(|e| {
        panic!("re-parse of written {rel_path}: {e}\n--- written ---\n{written}")
    });

    assert_eq!(
        first, second,
        "{rel_path} did not round-trip losslessly through parse -> write -> parse"
    );
}

#[test]
fn turbulence_properties_round_trips() {
    round_trip("constant/turbulenceProperties");
}

#[test]
fn mrf_properties_round_trips() {
    round_trip("constant/MRFProperties");
}

#[test]
fn snappy_hex_mesh_dict_round_trips() {
    // Highest-risk parse in the codebase: nested dicts, lists of dicts,
    // quoted "rotor.eMesh" values, regex-shaped keys like
    // "(rotor|hub).*", a searchableCylinder zone.
    round_trip("system/snappyHexMeshDict");
}

#[test]
fn surface_feature_extract_dict_round_trips() {
    round_trip("system/surfaceFeatureExtractDict");
}

#[test]
fn decompose_par_dict_round_trips() {
    round_trip("system/decomposeParDict");
}
