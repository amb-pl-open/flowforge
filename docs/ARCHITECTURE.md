# FlowForge Architecture

FlowForge is an OpenFOAM CFD workbench with one egui UI that runs natively (eframe) and in the
browser (wasm via Trunk), styled after SolidCraft and FanForge. OpenFOAM itself never runs in
wasm; the UI always talks to a `SimulationBackend`.

## Crates and dependency direction

```
apps/desktop ─┐
apps/web ─────┴──> crates/app ──> crates/backend ──> crates/openfoam
                      │                  │
                      └──> crates/theme  └──> (native: std::process, ehttp; wasm: ehttp)
```

Rules:
- `theme` depends only on `egui`; it owns every colour used by the UI (SolidCraft `Tokens` shape
  plus FlowForge flow/heat accents). No app logic.
- `openfoam` is pure Rust and wasm-safe: no `std::fs`, no `std::process`, no OS paths. It parses,
  validates and writes case dictionaries and holds the case model.
- `backend` owns I/O. Native: local OpenFOAM process runner (sourced `bashrc`, case cwd, log tee,
  process-group kill). Wasm: remote HTTP runner; desktop may also select remote.
- `app` is the only crate with UI. It depends on theme, openfoam and backend; it contains no
  `#[cfg(target_arch)]`. Platform differences arrive as injected services, not conditionals.
- `apps/*` are thin entry points: desktop wires the native backend, web the HTTP backend and canvas.

## One UI, two targets

`FlowForgeApp` implements `eframe::App` once and is constructed by both runners:
desktop via `eframe::run_native`, web via `eframe::WebRunner::start` on `#flowforge_canvas`.
The per-frame update, panels, tabs and command handling are identical. Everything platform-bound
lives behind three small services injected at startup:

- `CaseStore` – open/save/list case directories (native filesystem; browser: import/export or
  backend-held cases, since the browser has no durable case folder).
- `SimulationBackend` – probe, mesh, run, poll, cancel.
- `Clipboard/FileDialog` – thin wrappers; web uses `<input type=file>` and downloads, native uses
  `rfd`-style dialogs.

Trunk builds `apps/web` to wasm with `index.html`; the desktop app is a normal binary. The same
`egui` version and `flowforge-theme` palette make both look identical apart from fonts.

## Reaching OpenFOAM

- **Desktop / local:** the backend resolves an installation with `etc/bashrc`, reads
  `WM_PROJECT_VERSION` to pick ESI vs Foundation dialect, then executes every command as
  `bash -c 'source <bashrc> && exec <cmd>'` with cwd set to the case. Stdout/stderr are read on
  threads and pushed as `RunEvent`s into a channel; the process group is killed on cancel.
- **Browser / remote:** OpenFOAM cannot execute in wasm. A small FlowForge companion service (the
  same backend logic, HTTP/JSON + chunked log stream) runs on the workstation or EC2 host. The
  browser sends the case (or a case id already on that host), starts a run, and polls events.
  CORS allow-list, bearer token, and a single-worker job manager are required from day one.
- **Local vs remote is a setting, not a separate UI.** The backend chooser is a segmented control
  in the Solve ribbon; capabilities (parallel cores, available solvers, meshing tools) come from
  `probe()` and disable controls the target cannot honour.

## OpenFOAM case model (`crates/openfoam`)

A case is a directory. The crate models it as typed sections plus a raw fallback so user comments
and unknown keywords survive a round trip:

- `ControlDict` – application/solver, start/end time (or iterations), deltaT, writeInterval,
  functions, `runTimeModifiable`, `stopAt`.
- `FvSchemes` – ddt, grad, div, laplacian, interpolation, flux schemes.
- `FvSolution` – solver blocks (p, U, k, epsilon/omega), SIMPLE/PISO/PIMPLE sub-blocks,
  relaxation factors, residual controls.
- `TransportProperties` / `PhysicalProperties` – viscosity, density, phase models, selected by
  dialect.
- `BlockMeshDict` – vertices, blocks, edges, boundary patches, grading, simple-grading.
- `0/` fields – `U`, `p`, and turbulence fields per model; each patch entry is a boundary
  condition chosen from the patch's *role* (inlet, outlet, wall, symmetry).
- `polyMesh` metadata – patch names, cell/face counts, bounding box, `checkMesh` summary.

Parsing is line/word based, not a general grammar: dictionaries are named sections with entries
and sub-dictionaries. Validation encodes the invariants that make a case runnable: every patch
appears in every solved field, the algorithm block matches the solver family, required turbulence
fields exist, and the dialect keyword matches the installation.

## `SimulationBackend` shape

Deliberately small, synchronous to call, polled by the UI once per frame:

- `probe() -> BackendCaps` (available, version, dialect, solvers, cores, meshing tools, limits)
- `open_case(&CaseRef) -> CaseSnapshot` / `save_case(&CaseSnapshot)` / `list_cases()`
- `mesh(&MeshRequest) -> JobId` (blockMesh / snappyHexMesh; returns a job like a run)
- `check_mesh(&CaseRef) -> MeshReport` (cells, faces, patches, non-orthogonality, skewness)
- `run(&RunRequest) -> RunId` (`solver`, `parallel`, `end_time`, `delta_t`, `write_interval`)
- `poll(&RunId) -> Vec<RunEvent>` where events are `Log(level, line)`, `Residual {time, field,
  value}`, `Progress`, `FoamError {raw, hint}`, `Finished {status, wall_time}`
- `cancel(&RunId)`, `logs(&RunId)`, `results(&RunId)` (time directories, field ranges)

No async runtime in the UI. Native producers are threads feeding `mpsc`; the remote runner uses
`ehttp` callbacks feeding the same channel. Job handles are retained in app state, never dropped
mid-run. Errors always carry a concrete hint (`Cannot find patchField entry` → "open
Boundaries; patch X has no U entry").

## UI information architecture

Adopted from the SolidCraft sample (labelled ribbon, left browser tree, viewport chrome, bottom
bar) and FanForge's tab-per-task model:

- **App bar:** product mark, open/save/undo, centered case tabs (one per open case), backend
  status pill (Local / Remote host / Offline), theme toggle.
- **Case tabs:** `Geometry`, `Mesh`, `Physics`, `Boundaries`, `Solve`, `Results`; a case is one
  tab, the six sections are the workflow inside it, plus `Compare` (optional, FanForge-style).
- **Ribbon:** named groups with a group label under each cluster, exactly as the sample plate:
  `Geometry` (Import, Repair, Enclose), `Mesh` (BlockMesh, Refine, Check), `Physics` (Material,
  Turbulence, Gravity), `Boundaries` (Roles, Inlet, Outlet, Wall), `Solve` (Backend, Schemes,
  Controls, Run/Stop), `Results` (Contour, Slice, Streamlines, Export).
- **Left BROWSER:** case tree — Case, Geometry, Mesh (patches with role chips), Physics,
  Boundary conditions, Solvers, Runs; visibility toggles and patch selection highlight the
  viewport. Same panel/panel_header tokens as SolidCraft.
- **Viewport:** gradient `viewport_top/bottom`, grid, navigation cube top-right, view controls
  floating bottom-center (fit, orbit, pan, zoom, section, screenshot). Mesh surfaces, patch
  colours and residual overlays are drawn here; selection uses the SolidCraft sel/hover tokens.
- **Bottom bar:** command palette line (`Type a command, e.g. Run`) plus a status strip: solver,
  iteration/time, max Courant, residual sparkline, backend latency. A collapsible run log /
  residual timeline sits above it, mirroring SolidCraft's timeline strip.
- **Run surface:** the same bottom strip expands into Console + residual plot; failed runs show
  the raw FOAM error with the mapped hint, never only the raw text.

## Risks and non-goals

Risks: dictionary fidelity across ESI/Foundation forks; browser case persistence; long-running
remote jobs and cancelled-process orphans; mesh sizes that freeze egui rendering; CORS/auth for
the remote service; blocking the UI thread with process reads.

Non-goals for v1: in-browser OpenFOAM, full CAD modelling/repair, commercial-solver parity,
solver implementations, multi-user tenancy, volume rendering and iso-surfaces beyond ParaView
hand-off, Windows-specific OpenFOAM packaging. Post-processing starts with surface contours,
slices and residuals; ParaView export is the escape hatch.
