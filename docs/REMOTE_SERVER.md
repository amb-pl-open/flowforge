# Running FlowForge on a simulation host

`flowforge-server` turns a machine with OpenFOAM into a small HTTP runner for FlowForge. It is
deliberately boring: one JSON endpoint, one case root, one token.

## Build and run

```sh
cargo build --release -p flowforge-server

mkdir -p ~/flowforge-cases
./target/release/flowforge-server \
  --root ~/flowforge-cases \
  --addr 0.0.0.0:8080 \
  --token "$(cat ~/.config/flowforge/server-token)"
```

Options:

| Flag | Meaning |
|---|---|
| `--root` | Only cases inside this directory may be run |
| `--addr` | Listen address (default `0.0.0.0:8080`) |
| `--token` | Bearer token required on `POST /runs` (also `FLOWFORGE_TOKEN`) |
| `--help` | Usage |

OpenFOAM discovery uses `FLOWFORGE_FOAM_BASHRC` when set, otherwise the newest
`/usr/lib/openfoam/*` or `/opt/openfoam*` with an `etc/bashrc`.

## API

### `GET /health`

```json
{"status":"ok","openfoam":"v2406","root":"/home/ubuntu/flowforge-cases"}
```

### `GET /caps`

```json
{"openfoam":"v2406","cores":16,"solvers":["simpleFoam","pimpleFoam","icoFoam","potentialFoam"]}
```

### `POST /runs`

Request:

```json
{"case_dir":"channel","solver":"simpleFoam","label":"Channel"}
```

`case_dir` is relative to `--root` or an absolute path inside it. The server runs
`blockMesh` and then the solver, captures stdout and stderr, and returns:

```json
{
  "log": ["...solver output..."],
  "residuals": [{"iteration":126,"field":"Ux","value":4.1e-05}],
  "success": true,
  "iteration": 126,
  "seconds": 1.7
}
```

A non-zero solver exit and a timeout (30 minutes) both return `success: false`; the log is
always included so the failure is visible.

## Security

- Run it as an unprivileged user that owns only the case root.
- Set a token and put the service behind TLS (a reverse proxy or an SSH tunnel). The service
  itself speaks plain HTTP.
- Do not point `--root` at a directory containing anything you would not let a solver read.
- The server executes OpenFOAM, so treat access to `POST /runs` as access to code execution on
  that host.
- CORS is open (`*`) so the browser build can call it; the bearer token is the access control.

### SSH tunnel (no public port)

```sh
ssh -N -L 8080:127.0.0.1:8080 you@sim-host
```

Then use `http://127.0.0.1:8080` in FlowForge. This is the safest default for a laptop.

## systemd

```ini
[Unit]
Description=FlowForge simulation server
After=network.target

[Service]
User=ubuntu
ExecStart=/home/ubuntu/flowforge-server --root /home/ubuntu/flowforge-cases --addr 127.0.0.1:8080
Restart=on-failure
Environment=FLOWFORGE_TOKEN=change-me

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now flowforge-server
```

## AWS notes

- A `c6i.4xlarge` (16 vCPU) runs a medium channel case in about two seconds; larger cases need
  more RAM than cores.
- Open the port only to your address, or keep it on loopback and use the SSH tunnel.
- Install the ESI build (for example OpenFOAM v2406) under `/usr/lib/openfoam`; the discovery
  code prefers the newest install.
- The case root can be a separate volume so results survive instance replacement.

## Cases

Copy a case to the root with `rsync`:

```sh
rsync -az examples/channel sim-host:~/flowforge-cases/
```

Then set the case folder in the Solve panel to `channel` (relative) or the absolute path.
