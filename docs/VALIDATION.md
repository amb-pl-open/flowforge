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
