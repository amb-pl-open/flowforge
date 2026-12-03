//! Every shipped example case must load, and every patch its mesh dictionaries create must
//! have a condition in every field.

use flowforge_openfoam::Case;

fn example(name: &str) -> Case {
    let root = format!("{}/../../examples/{name}", env!("CARGO_MANIFEST_DIR"));
    Case::load(&root).unwrap_or_else(|e| panic!("loading {name}: {e}"))
}

fn assert_patches(case: &Case, patches: &[&str]) {
    assert!(!case.fields.is_empty());
    for field in &case.fields {
        let names: Vec<String> = field.patches().into_iter().map(|p| p.name).collect();
        for patch in patches {
            assert!(
                names.iter().any(|n| n == patch),
                "field {} has no condition for patch {patch}",
                field.name
            );
        }
    }
}

#[test]
fn channel_loads() {
    let case = example("channel");
    assert!(case.block_mesh.is_some());
}

#[test]
fn backward_step_loads_with_every_patch_set() {
    let case = example("backward-step");
    let mesh = case.block_mesh.as_ref().expect("blockMeshDict");
    let summary = mesh.summary();
    assert_eq!(summary.cells, 6800);
    let patches: Vec<String> = summary.patches.iter().map(|p| p.name.clone()).collect();
    let refs: Vec<&str> = patches.iter().map(String::as_str).collect();
    assert_patches(&case, &refs);
    assert_eq!(
        case.turbulence.as_ref().and_then(|t| t.model()),
        Some("kEpsilon")
    );
}

#[test]
fn sphere_snappy_loads_with_meshing_dicts() {
    let case = example("sphere-snappy");
    assert!(case.block_mesh.is_some());
    assert!(case.snappy.is_some());
    assert!(case.surface_features.is_some());
    assert!(case.decompose_par.is_some());
    assert_patches(&case, &["inlet", "outlet", "tunnelWalls", "sphere"]);
    assert_eq!(
        case.turbulence.as_ref().and_then(|t| t.model()),
        Some("kOmegaSST")
    );
}
