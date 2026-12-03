# Roadmap

FlowForge is deliberately small. The sequence below is the shortest path to a complete
workbench that does not hide OpenFOAM.

## Now

- **Case model:** cover `momentumTransport` / `turbulenceProperties` for the common models and
  write the matching fields and coefficients, not just the solver name.
- **Mesh workflow:** run `blockMesh` and `checkMesh` from the Mesh panel, with the quality
  report shown per metric.
- **Case discovery:** a recent-cases list, drag-and-drop, and a proper folder picker.
- **Validation:** finish the Ghia cavity comparison, or replace it with a case whose setup is
  unambiguous; add the OpenFOAM tutorial cavity as a second quick runner check.

## Next

- **Results:** read the latest time directory and render contours, slices and streamlines in
  the viewport; export VTK from inside the app.
- **Remote cases:** upload a case to `flowforge-server`, not only reference a server-side path.
- **Web persistence:** keep cases in the browser between reloads and reconnect to a running
  remote job.
- **Packaging:** signed installers (deb/AppImage, MSI, dmg) from the release workflow.

## Later

- Transient solvers and time-step browsing.
- Multi-case comparison and run history.
- A plugin boundary for post-processing readers (VTK, CGNS, OpenFOAM function objects).
- Optional MCP surface so agents can drive the same commands as the UI.

## Non-goals

- Implementing a CFD solver. FlowForge runs OpenFOAM as an external program.
- Hiding the dictionaries. The point is to edit the real case.
- Commercial-solver parity.
