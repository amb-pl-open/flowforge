# Validation report

FlowForge does not implement a solver. It edits, launches and reads OpenFOAM cases. The
validation question is therefore: **does a run started through FlowForge produce the same
result as the same case run directly with OpenFOAM?**

The test copies each case twice on the simulation host, runs one copy directly and the other
through `flowforge-server`, and compares the iteration count, the residual stream and the
latest field files byte for byte.

Host: AWS EC2, Ubuntu 24.04, 16 vCPU. OpenFOAM v2406 (ESI), `simpleFoam`/`icoFoam` as noted.
The case root was `~/flowforge-cases`; the server ran on loopback and was reached through an
SSH tunnel.

| Case | Solver | Direct iterations | FlowForge iterations | U checksum | p checksum | Result |
|---|---|---:|---:|---|---|---|
| `examples/channel` | `simpleFoam` | 126 | 126 | identical | identical | **pass** |
| OpenFOAM `pitzDaily` tutorial | `simpleFoam` | 281 | 281 | identical | identical | **pass** |
| Lid-driven cavity, 128², Re 1000, 300 iterations | `simpleFoam` | 300 | 300 | identical | identical | **pass** |

SHA-256 values from the comparison (the same file in both copies):

```text
channel   time 100  U 0e10b482dc907227c9b01227fa68dd256bade4ad6ab7220728848f85eb359031
channel   time 100  p 030178967a4589158cec55fdf4cd2fc6091237e1f5b56a8b84f5557ad40aee41
pitzDaily time 200  U 6b4d489f1a444ca4042c84879a4b235a84de4b61e761ba04f76a4531d49f6d8a
pitzDaily time 200  p 3f2e3fc105614531dbc0e35a29a6d11539bf3df5db9b5f9fcd0960a5842004ec
cavity    time 300  U 8c4678510af6297840a0e3187c55c60948ee3ca176200ce62003b807ab8e401e
cavity    time 300  p 19a0a40c2bec5bbacacd83ca7582830a8121d931afc7541967208011a433f535
```

A byte-identical field at the same time means the mesh, the dictionaries and the solver run
were identical; FlowForge added no perturbation and dropped no setting.

## What this proves, and what it does not

It proves the runner, the case loader, the dictionary round trip and the remote transport are
faithful to a direct OpenFOAM run. It does not by itself prove the *physics* of any particular
case, because both sides use the same OpenFOAM build and the same dictionaries.

For a physics check the repository includes a lid-driven cavity case and the Ghia, Ghia & Shin
(1982) reference profiles. The current 128² Re 1000 run reaches a steady state (converged in
4,593 iterations) but its centreline profile does not yet meet the target tolerance
(max absolute error about 0.29 in u and 0.36 in v against the reported data). That comparison
is therefore **not counted as a pass** and is not part of the release gate. The case is kept
as an open validation item rather than presented as a result.

## Reproducing

The host needs OpenFOAM and `flowforge-server`. On the laptop:

```sh
# the server root contains the case copies
rsync -az examples/channel/ sim-host:~/flowforge-cases/validation-channel-ref/
rsync -az examples/channel/ sim-host:~/flowforge-cases/validation-channel-ff/

# direct run (reference)
ssh sim-host 'source /usr/lib/openfoam/openfoam2406/etc/bashrc && \
  cd ~/flowforge-cases/validation-channel-ref && blockMesh && simpleFoam'

# FlowForge run
curl -s -X POST http://127.0.0.1:8080/runs \
  -H 'Content-Type: application/json' \
  -d '{"case_dir":"validation-channel-ff","solver":"simpleFoam"}'

# compare the latest shared time
ssh sim-host 'sha256sum ~/flowforge-cases/validation-channel-{ref,ff}/100/{U,p}'
```

Repeat with `pitzDaily` (copy it from `$FOAM_TUTORIALS`) and with the cavity case under
`validation/cases/cavity`.
