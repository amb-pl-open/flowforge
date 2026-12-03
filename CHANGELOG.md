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
- Mesh workflow: **Generate mesh** runs `blockMesh`, `surfaceFeatureExtract` and
  `snappyHexMesh -overwrite` as the case requires, then `checkMesh`; **Check mesh** runs
  `checkMesh` alone. The Quality section shows the parsed checkMesh report.
- Run pipelines: `RunRequest.steps` (app, local runner and `flowforge-server`) with an
  allow-list of OpenFOAM programs and flags shared by both runners.
- Solve can mesh first or keep the existing mesh; local runs save edits before starting.
- Results: time directories and per-field min/max/mean of the latest time (local and
  `POST /results` on the server), **Export VTK** (`foamToVTK -latestTime`) and **Open in
  ParaView**.
- STL import into `constant/triSurface`; a materials library for `nu` and `rho`.
- Ribbon buttons for mesh, quality, run/stop and ParaView now act.
- Example cases `backward-step` (2D turbulent, kEpsilon) and `sphere-snappy`
  (snappyHexMesh, kOmegaSST, drag coefficient); every example is load-tested. Screenshots now
  use these demo cases.
- `FLOWFORGE_AUTORUN` accepts `mesh`, `check` and `export`; `FLOWFORGE_MESH_FIRST`.
- `pipeline_e2e` example: mesh → check → solve → export → results against a real OpenFOAM.

### Fixed

- Stop on the local runner killed only `bash`; the solver and `mpirun` kept running. Each run
  now gets its own process group and Stop terminates the group. The server does the same on
  timeout.
- The local runner piped stderr without reading it, so a chatty solver could block; stderr is
  now folded into the log.
- Every run re-ran `blockMesh` first, which would wipe a snappyHexMesh mesh.
- STL surfaces in the viewport were drawn with stray spike lines; they are now one plain
  triangle mesh.
- `FLOWFORGE_THEME=light` switched the palette but kept dark widget visuals, so tables and
  chips were unreadable; the Help label was invisible on the light theme.
- The residual chart's axis no longer stretches to 1e-13 when a field reports a zero residual.
- Transient solver times (`Time = 0.005`) no longer stall the residual chart's iteration count.

### Known issues

- Contours, slices and streamlines are not drawn in the app; they open in ParaView.
- A remote run cannot be stopped from the app; a remote case is not uploaded from the app.
- The Ghia cavity comparison is an open physics item and is not counted as a pass.
