<p align="center">
  <img src="packaging/flowforge-256.png" width="96" height="96" alt="FlowForge" />
</p>

<h1 align="center">FlowForge</h1>

<p align="center">
  <strong>A focused OpenFOAM workbench: open a case, edit it, run it, watch it converge.</strong><br />
  Desktop and browser front ends over one Rust core, styled like the rest of the
  SolidCraft family. OpenFOAM runs locally or on a remote simulation host.
</p>

<div align="center">

[![CI](https://github.com/amb-pl-open/flowforge/actions/workflows/ci.yml/badge.svg)](https://github.com/amb-pl-open/flowforge/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/amb-pl-open/flowforge?label=release)](https://github.com/amb-pl-open/flowforge/releases/latest)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)

</div>

<p align="center">
  <a href="docs/USER_GUIDE.md">User guide</a> ·
  <a href="docs/REMOTE_SERVER.md">Remote server</a> ·
  <a href="docs/VALIDATION.md">Validation</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="docs/ARCHITECTURE.md">Architecture</a>
</p>

![FlowForge, Solve workspace with a real OpenFOAM run](docs/screenshots/solve-remote.png)

## What it is

FlowForge is a small, fast CFD workbench for OpenFOAM cases. It does not try to hide
OpenFOAM behind a black box: every panel edits the real dictionaries, and the run output is
the real solver log. You get a case tree, typed boundary-condition editing, solver controls,
live residuals and a clear separation between the UI and the machine that solves.

- **One UI, two targets.** The same Rust/egui application runs natively and in the browser.
- **Real dictionaries.** `controlDict`, `fvSchemes`, `fvSolution`, `transportProperties`,
  `turbulenceProperties`, `blockMeshDict` and every `0/` field round-trip with comments and
  unknown entries intact.
- **Local or remote.** Run OpenFOAM on the same machine, or point the app at
  `flowforge-server` on a workstation or cloud instance. The browser always uses remote.
- **Visible progress.** Iteration, residuals per field and the solver log stream into the
  status strip while the case runs.
- **No hidden solver.** FlowForge is a separate Apache-2.0 workbench. OpenFOAM remains its
  own GPL installation and is invoked as an external program.

## Status

Early but working end to end: open a case or import an STL, generate the mesh (blockMesh and
snappyHexMesh) and read checkMesh's quality report, edit materials, boundaries and solver
settings, run it locally or remotely, then read the convergence and a per-field summary of the
latest results, export VTK and open ParaView. Contours, slices and streamlines inside the app
are the next milestone; ParaView covers them today.

See [ROADMAP.md](ROADMAP.md) for the sequence and [docs/VALIDATION.md](docs/VALIDATION.md)
for the reference cases and the current agreement numbers.

## Screenshots

| Geometry | Mesh |
|---|---|
| ![Geometry](docs/screenshots/geometry.png) | ![Mesh](docs/screenshots/mesh.png) |
| **Boundaries** | **Results** |
| ![Boundaries](docs/screenshots/boundaries.png) | ![Results](docs/screenshots/results.png) |
| **Results, light theme** | **Physics** |
| ![Light theme](docs/screenshots/light.png) | ![Physics](docs/screenshots/physics.png) |

A short clip of a real remote run: [MP4](docs/media/flowforge-demo.mp4) ·
[animated GIF](docs/media/flowforge-demo.gif).

![FlowForge demo](docs/media/flowforge-demo.gif)

## Getting it

### Build from source

You need a recent stable Rust toolchain and an OpenFOAM installation for real runs (the app
starts in Demo mode without one).

```sh
git clone https://github.com/amb-pl-open/flowforge
cd flowforge

cargo build --release -p flowforge-desktop
./target/release/flowforge
```

The desktop binary is `target/release/flowforge` (`flowforge.exe` on Windows).

### Run in a browser

The browser build talks to a remote `flowforge-server`; it cannot execute OpenFOAM itself.

```sh
# one-time
cargo install trunk --locked

# build and serve
trunk serve
# open http://127.0.0.1:8081
```

### Run a remote simulation server

On the machine with OpenFOAM:

```sh
cargo build --release -p flowforge-server
./target/release/flowforge-server --root ~/flowforge-cases --addr 0.0.0.0:8080
```

Then choose **Remote** in the Solve panel and enter the server URL and the server-side case
folder. Full setup, TLS and systemd notes are in [docs/REMOTE_SERVER.md](docs/REMOTE_SERVER.md).

## Using it

1. **Open a case.** Geometry → Case → paste a case folder and press *Open*, or press
   *Demo case* to explore the built-in channel.
2. **Mesh it.** *Generate mesh* runs blockMesh, then surfaceFeatureExtract and snappyHexMesh
   when the case has them, then checkMesh; the Quality section shows the verdict and metrics.
3. **Edit the physics.** Choose the solver, end time, turbulence model and a material.
4. **Set boundaries.** Pick a patch, choose a field, pick the condition and set the value.
   The edit is written back to the `0/` field.
5. **Run.** Demo runs a synthetic solver; Local runs the solver on this machine (meshing
   first if needed); Remote sends the run to `flowforge-server`.
6. **Read the results.** Residuals and the log stream live; Results lists the time steps and
   each field's min, max and mean, exports VTK and opens ParaView.

## Example cases

Generic demo cases, free to use, all checked with OpenFOAM v2406:

| Case | What it shows | Mesh | Converges |
|---|---|---|---|
| [`examples/channel`](examples/channel) | 4 × 1 × 0.2 m duct, laminar | blockMesh, 6400 cells | 126 iterations |
| [`examples/backward-step`](examples/backward-step) | 2D turbulent backward-facing step, kEpsilon | blockMesh, 6800 cells | 323 iterations |
| [`examples/sphere-snappy`](examples/sphere-snappy) | sphere in a wind tunnel, kOmegaSST, drag coefficient | blockMesh + snappyHexMesh, 14 668 cells | 130 iterations |

## Validation

FlowForge ships a reference check rather than a claim. It runs a case directly with OpenFOAM
and again through FlowForge's server, then compares iteration counts, residual histories and
the field files byte for byte. The channel example, the OpenFOAM pitzDaily tutorial and a
cavity runner check all agree exactly. The Ghia lid-driven cavity physics comparison is an
open item and is not counted as a pass. See [docs/VALIDATION.md](docs/VALIDATION.md) and
[`validation/REPORT.md`](validation/REPORT.md).

## Repository layout

```text
apps/desktop      native entry point (eframe)
apps/web          wasm entry point + Trunk page
crates/app        the shared egui application and workspaces
crates/openfoam   pure-Rust OpenFOAM dictionary/case model (native + wasm)
crates/backend    local process runner, demo solver, HTTP remote client
crates/server     flowforge-server: HTTP runner for a machine with OpenFOAM
crates/theme      the SolidCraft colour/token system
examples/         ready-to-run demo cases (channel, backward step, snappyHexMesh sphere)
validation/       reference cases, data and the comparison harness
docs/             user, architecture, remote and validation documentation
```

## Contributing

Issues and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md); the
short version is: keep the OpenFOAM model pure Rust and wasm-safe, keep UI in `crates/app`,
add a test for every parser or runner change, and run `cargo fmt`, `cargo clippy` and
`cargo test` before opening a PR.

## Licence

FlowForge is licensed under the Apache License 2.0. See [LICENSE](LICENSE).
OpenFOAM is a separate project under its own licence and is not distributed with FlowForge.
