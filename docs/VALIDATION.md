# Validation

FlowForge is a workbench, not a solver. Its validation target is **fidelity to a direct
OpenFOAM run**: if the same case is run by hand and through FlowForge, the iterations,
residuals and fields must agree.

## Current result

| Case | Solver | Direct | FlowForge | Fields | Result |
|---|---|---:|---:|---|---|
| Channel example | `simpleFoam` | 126 | 126 | byte-identical | pass |
| OpenFOAM `pitzDaily` tutorial | `simpleFoam` | 281 | 281 | byte-identical | pass |
| Lid-driven cavity, 128², Re 1000, 300 iterations | `simpleFoam` | 300 | 300 | byte-identical | pass |

The full comparison, checksums and exact commands are in
[`validation/REPORT.md`](../validation/REPORT.md).

## Method

1. Copy the case twice on a host with OpenFOAM, one copy per runner.
2. Run `blockMesh` and the solver directly in the first copy.
3. Run the same commands through `flowforge-server` in the second copy.
4. Compare the last iteration, the residual stream and the latest shared field files with
   SHA-256.

Because both copies use the same OpenFOAM build and dictionaries, a byte-identical field is the
strongest available statement: the workbench added nothing and dropped nothing.

## Workbench pipeline check

`crates/backend/examples/pipeline_e2e.rs` drives the same backend the app uses through
Generate mesh → Check mesh → Solve → Export VTK → results scan, and fails on the first stage
that does not succeed. Run on 2026-12-04 against OpenFOAM v2406 (16 cores) with the channel
example:

| Backend | Mesh (checkMesh) | Solve | Export VTK | Latest time | Fields summarised |
|---|---|---|---|---|---|
| Local | 6400 cells, Mesh OK | 126 iterations | ok | 126 | U, p, phi |
| Remote (`flowforge-server` on loopback, token set) | 6400 cells, Mesh OK | 126 iterations | ok | 126 | U, p, phi |

Both backends gave the same field summary (for example `p` mean 1.0204e-2, `|U|` max
1.0564). The same run confirmed that the server refuses a step with shell syntax, a results
scan outside the root, and a request without the token.

The two newer examples were run the same way on the Local backend, and through the app on the
Remote backend for the screenshots:

| Case | Mesh steps | checkMesh | Solve | Latest-time sanity check |
|---|---|---|---|---|
| `backward-step` | blockMesh | 6800 cells, Mesh OK | 323 iterations | `|U|` max 10.41 m/s, inlet 10 m/s |
| `sphere-snappy` | blockMesh → surfaceFeatureExtract → snappyHexMesh -overwrite | 14 668 cells, max non-orthogonality 37.6, Mesh OK | 130 iterations | `p` max 49.1 m²/s² against ½U² = 50; `|U|` max 14.0 m/s, about 1.4 U∞ |

## Physics check

`validation/cases/cavity` is a 128 × 128 lid-driven cavity at Re 1000, with the Ghia, Ghia &
Shin (1982) centreline data under `validation/reference/`. The case converges, but the current
run does not yet meet the target tolerance against that dataset, so it is recorded as an open
item, not a pass. It is intentionally excluded from the release gate until the setup or the
comparison is corrected.

## Running it

- Local OpenFOAM: copy a case, run `blockMesh && <solver>`, then run the same case through
  `flowforge-server` with `POST /runs`.
- CI: the fast jobs run the parser and backend tests. The OpenFOAM comparison is a separate
  nightly job because it needs a solver installation.

The cavity comparison helper is `validation/ghia_compare.py`; it reads a `U` time directory
from the uniform 128 × 128 mesh and prints the centreline table.
