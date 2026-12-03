# Changelog

All notable changes to FlowForge are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Desktop and browser front ends over one shared `flowforge-app` crate.
- Pure-Rust OpenFOAM case model: dictionaries, fields, block mesh and round-trip writers.
- Boundary-condition editing that persists to the `0/` fields.
- Local, demo and remote simulation backends.
- `flowforge-server`: a small HTTP runner for a machine with OpenFOAM, with a case root,
  bearer token and CORS.
- Live residual plotting and solver log in the Solve and Results workspaces.
- Example channel case and a lid-driven cavity validation case.
- Direct-versus-FlowForge validation on the channel, pitzDaily and cavity cases.
- Apache-2.0 licence, README, user, remote-server and validation documentation.
- CI (format, clippy, tests, desktop/server builds, wasm build) and a tag-driven release
  workflow.

### Known issues

- Post-processing (contours, slices, streamlines) and in-app VTK export are not implemented.
- The Ghia cavity comparison is an open physics item and is not counted as a pass.
- Mesh generation and quality checks are read-only summaries; running `blockMesh` and
  `checkMesh` from the UI is the next step.
