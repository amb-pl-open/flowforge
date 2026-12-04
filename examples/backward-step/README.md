# Backward-facing step

A 2D turbulent backward-facing step, the classic separated-flow benchmark found in most CFD
tutorials. Generic geometry made for FlowForge's examples and screenshots.

- Inlet channel 0.025 m high, step 0.025 m (expansion ratio 2), 0.5 m downstream.
- Air (nu = 1.5e-5 m²/s), 10 m/s inlet, Re about 17 000 on the step height.
- `simpleFoam` with `kEpsilon` and wall functions; 6800 cells from `blockMesh`.

Open it in FlowForge (Geometry → Case → Open), then Mesh → Generate mesh, Solve → Run, Results.
Or run `./Allrun` with OpenFOAM sourced.
