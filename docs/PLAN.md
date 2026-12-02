# FlowForge Plan

Each milestone ends with a demonstrable build and tests that need no OpenFOAM installation.
OpenFOAM-dependent checks run only in the M3+ nightly job on a machine with a sourced install.

## M0 — Shell and design system
- Compile `flowforge-theme` with the SolidCraft token set (dark/light) plus FlowForge accents.
- Build the shared shell: app bar and case tabs, ribbon with labelled groups, left BROWSER,
  viewport with nav cube and view controls, bottom command/status bar.
- Wire `apps/desktop` and `apps/web` to the same `FlowForgeApp`; add Trunk build.
- Acceptance: both targets launch and show the identical shell; theme snapshot tests pass;
  `trunk build --release` and `cargo build -p flowforge` succeed in CI; no `cfg(target_arch)` in
  `crates/app`.

## M1 — Case model
- Parse and write `controlDict`, `fvSchemes`, `fvSolution`, transport/physical properties,
  `blockMeshDict` and `0/` fields, preserving comments and unknown entries.
- Add validation: every patch in every solved field, solver/algorithms match, turbulence fields
  present, dialect keyword matches.
- Acceptance: a tutorial case opens, edits one value, saves, and re-reads with semantic equality;
  golden tests cover cavity and backward-facing-step dictionaries; a missing patch produces a
  field-and-patch error, not a panic.

## M2 — First vertical slice (remote stub)
- Implement `SimulationBackend` with an in-process/HTTP stub that emits realistic log lines,
  residuals and a finished status.
- Open a case directory (native) or import one (web); show `checkMesh`-derived summary (cells,
  faces, patches, bbox).
- Boundaries: edit one patch role/velocity and see the generated field entry. Solve: switch
  between two solvers with the matching SIMPLE/PISO block. Run: stream log, plot residuals,
  stop cleanly.
- Acceptance: end-to-end in the browser against the stub and on desktop locally; edited BC
  survives save/reopen; switching solver rewrites the algorithm block; residual chart updates
  live and stop cancels within one second; run history shows the completed run.

## M3 — Real backends
- Native runner: resolve installation, read `WM_PROJECT_VERSION` dialect, source `bashrc`, run
  with case cwd, tee `<case>/logs`, kill the process group, map FOAM errors to hints.
- Remote service: same core behind HTTP/JSON with chunked log/residual stream, CORS allow-list,
  bearer token, job manager, orphan reconciliation on startup.
- Acceptance: tutorial `simpleFoam` completes locally and over the remote service; a broken case
  shows the mapped hint; cancel leaves no solver/`mpirun` children; the chooser follows `probe()`.

## M4 — Geometry and mesh
- `blockMesh` editor: vertices/blocks/patches/grading with a live generated dict and preview.
- `checkMesh` report panel; failed quality gates name the offending metric.
- Viewport mesh rendering: patch groups, shaded/wireframe, patch selection synced with BROWSER,
  fit-to-bbox camera, nav cube and section plane.
- Acceptance: generate and mesh a box/pipe case, see it in the viewport, select a patch and see
  it highlighted; a coarse mesh loads without blocking the UI; STL import path exists behind a
  feature flag.

## M5 — Physics, boundaries and solver controls
- Full patch-role table (velocity inlet, pressure outlet, wall, symmetry) deriving every field
  condition; turbulence inlet values computed from velocity, intensity and length scale.
- Editors for transport properties, schemes, solution controls, relaxation and residuals;
  solver catalogue filtered by dialect and backend capabilities.
- Acceptance: build a complete cavity case through the UI only and run it on both backends;
  every generated dictionary validates; an unknown patch or missing property is blocked before
  Run with a link to the exact section.

## M6 — Results, web hardening, polish
- Results: time-step browser, surface contours with legend, slices, streamlines; residual and
  force plots; ParaView/VTK export.
- Web deployment: case persistence/import-export story, auth on the remote service, upload
  limits, session recovery, versioned API.
- Acceptance: open a finished run, scrub time steps, change contour field, export VTK and open it
  in ParaView; browser reload reconnects to a running remote job; a 5M-cell case renders
  interactively after decimation; user docs cover local, remote and browser setup.
