# Sphere in a wind tunnel (snappyHexMesh)

External flow over a 0.5 m sphere in a 4 × 2 × 2 m tunnel: the usual first snappyHexMesh
exercise, with a generic geometry made for FlowForge's examples. The STL
(`constant/triSurface/sphere.stl`) is a generated icosphere.

- Background `blockMesh` with 0.125 m cells, refined to level 2–3 on the sphere and level 1 in
  the wake box.
- Air (nu = 1.5e-5 m²/s), 10 m/s, Re about 330 000; `simpleFoam` with `kOmegaSST`, slip tunnel
  walls, and a `forceCoeffs` function object writing the drag coefficient.

In FlowForge: Mesh → Generate mesh runs blockMesh → surfaceFeatureExtract →
snappyHexMesh -overwrite → checkMesh; then Solve → Run (untick "Generate mesh before solving").
