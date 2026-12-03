# FlowForge user guide

FlowForge is a workbench around an OpenFOAM case directory. It edits the real dictionaries,
runs the real solver (locally or on a remote host) and plots the real residuals.

## Requirements

- A desktop build runs on Linux, macOS and Windows.
- Real simulations need an OpenFOAM installation. Both the ESI (`openfoam.com`, v2406 tested)
  and Foundation layouts are supported by the local runner; `flowforge-server` finds an
  installation under `/usr/lib/openfoam` or `/opt`.
- The browser build needs a reachable `flowforge-server`; it cannot run OpenFOAM in wasm.

Without OpenFOAM the app still starts in **Demo** mode, which generates a synthetic run so
you can explore the interface.

## Opening a case

A case is a normal OpenFOAM directory:

```text
my-case/
  system/controlDict
  system/fvSchemes
  system/fvSolution
  system/blockMeshDict
  constant/transportProperties
  constant/turbulenceProperties
  0/U
  0/p
```

Open it from **Geometry → Case → folder**, then press **Open**. The case name and path appear
in the app bar and browser. **Save** writes the in-memory case back to the same folder, keeping
comments and unknown entries.

**Demo case** replaces the current case with the built-in channel. It is the quickest way to
see the interface without a case on disk.

## Workspaces

### Geometry

The domain size and vertex count come from `blockMeshDict`, plus the case folder controls and
a short units reminder.

**Import geometry** copies an STL (ASCII or binary) into `constant/triSurface/` after checking
that it parses, and draws it in the viewport. That is where `snappyHexMesh` looks for it; the
case still needs a `system/snappyHexMeshDict` that names the surface. STEP and other CAD formats
are exported to STL first, one file per surface region you want as a separate patch.

### Mesh

Shows the `blockMesh` summary (cells, blocks, vertices, every patch with its type and face
count) and the meshing method the case supports:

- `blockMeshDict` only: `blockMesh`.
- with `snappyHexMeshDict`: `blockMesh` → `surfaceFeatureExtract` (when its dictionary exists)
  → `snappyHexMesh -overwrite`.

**Generate mesh** runs those steps and then `checkMesh` on the selected backend (Local or
Remote; Demo only simulates them). **Check mesh** runs `checkMesh` alone. The **Quality**
section shows checkMesh's verdict (Mesh OK / failed checks), cell, face and point counts, maximum
non-orthogonality, skewness and aspect ratio against the usual guide values, and every `***`
failure line in checkMesh's own words. The ribbon's blockMesh, Snappy and Quality buttons do the
same.

### Physics

- **Solver**: `simpleFoam`, `pimpleFoam`, `icoFoam`, `potentialFoam`.
- **End time**: written to `controlDict`.
- **Turbulence**: `laminar`, `kEpsilon`, `kOmegaSST`, `SpalartAllmaras` (the choice is shown;
  writing the matching `turbulenceProperties` and fields is in progress).
- **Materials**: a small library (air and water at common temperatures) fills `nu` and `rho`.
- **Fluid properties**: `nu` and `rho`, read from and written to `transportProperties`.
- **Discretisation**: the first entry of each scheme category is shown read-only.

### Boundaries

Pick a patch, pick a field, choose the condition (`fixedValue`, `zeroGradient`, `noSlip`,
`slip`, `inletOutlet`, wall functions and the rest), then **Set uniform** to write the value.
The edit survives a save and reopen.

### Solve

- **Backend**: Demo, Local or Remote.
- **Local**: runs the solver in the case folder, sourcing an OpenFOAM `etc/bashrc` (newest
  installation, or `FLOWFORGE_FOAM_BASHRC`). If the case was edited in the app, it is saved
  first; an unchanged case is run exactly as it is on disk.
- **Generate mesh before solving**: ticked when the case has no `constant/polyMesh` yet; untick
  it to keep an existing (for example snappyHexMesh) mesh. The steps that will run are listed
  under the checkbox.
- **Remote**: sends the run to `flowforge-server`. Set the URL, the server-side case folder and
  an optional bearer token. The server runs the case folder it already has; edits made in the
  app are not uploaded.
- **Run / Stop**: starts and cancels the run. On the local runner Stop sends SIGTERM to the
  whole process group (bash, the solver and any `mpirun` ranks). A remote run cannot be
  stopped from the app yet; the server applies its own 30-minute timeout.
- **Residuals**: one line per field, log scale, updated live.
- **Log**: the tail of the solver output.

### Results

- **Last run**: status, last iteration and the final residual of each field.
- **Solution data**: the time directories and, for the latest one, each field's min, max and
  mean (vectors as magnitude) read from the ASCII field files. Opening a case shows what is
  already on disk; a finished run or export refreshes it. Binary or compressed fields are listed
  as not summarised, with the reason.
- **Export VTK**: `foamToVTK -latestTime` on the selected backend, writing `VTK/` in the case.
- **Open in ParaView**: creates `<case>.foam` and starts `paraview` from `PATH`. Contours,
  slices and streamlines are done there for now; the ribbon's Contour, Slice and Streamlines
  buttons open it too.
- **Residuals**: the convergence chart.

## Backends

| Mode | What it does | When to use it |
|---|---|---|
| Demo | Built-in synthetic solver, no install | First look, UI testing, screenshots |
| Local | Runs OpenFOAM on this machine | Desktop with OpenFOAM installed |
| Remote | `POST /runs` to `flowforge-server` | Browser, cloud, or a dedicated solver box |

The backend chip in the app bar always shows which one is active.

## Starting in a known state

For demos, screenshots and automated checks the desktop app reads a few environment variables:

| Variable | Meaning |
|---|---|
| `FLOWFORGE_WORKSPACE` | `geometry`, `mesh`, `physics`, `boundaries`, `solve`, `results` |
| `FLOWFORGE_BACKEND` | `demo`, `local`, `remote` |
| `FLOWFORGE_REMOTE_URL` | server URL, for example `http://127.0.0.1:8080` |
| `FLOWFORGE_REMOTE_CASE` | case folder on the server |
| `FLOWFORGE_REMOTE_TOKEN` | optional bearer token |
| `FLOWFORGE_CASE` | local case folder to open at startup |
| `FLOWFORGE_AUTORUN` | start a task at once: `1`/`solve`, `mesh`, `check` or `export` |
| `FLOWFORGE_MESH_FIRST` | `0` keeps the existing mesh for an autorun solve, `1` meshes first |
| `FLOWFORGE_THEME` | `dark` (default) or `light` |

Example:

```sh
FLOWFORGE_BACKEND=remote \
FLOWFORGE_REMOTE_URL=http://127.0.0.1:8080 \
FLOWFORGE_REMOTE_CASE=channel \
FLOWFORGE_AUTORUN=1 \
FLOWFORGE_WORKSPACE=solve \
./target/release/flowforge
```

## Troubleshooting

- **"No OpenFOAM installation found"**: install OpenFOAM or set `FLOWFORGE_FOAM_BASHRC` to its
  `etc/bashrc`.
- **Remote 401**: the server has a token; enter the same token in the Solve panel.
- **Remote 400 "outside the allowed root"**: the case folder must be inside the server's
  `--root`.
- **Browser shows nothing**: `trunk serve` must finish the wasm build; check the browser
  console and that the page is served from the Trunk port.
- **A run never finishes**: cancellation is cooperative on the local runner and timeout-based
  on the server; check the log tail and the server's `flowforge-server.log`.
