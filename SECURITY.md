# Security policy

FlowForge is a local workbench. `flowforge-server` is the only networked component, and it
executes OpenFOAM for anyone who can reach `POST /runs`.

## Reporting a vulnerability

Please do not open a public issue for a vulnerability. Send a private report to the maintainers
with the affected version, a description, and a minimal reproduction. We will acknowledge it
and coordinate a fix and disclosure.

## Server hardening

- Run `flowforge-server` as an unprivileged user that owns only `--root`.
- Set a strong token (`--token` or `FLOWFORGE_TOKEN`) and keep the port on loopback or behind a
  TLS reverse proxy; the service itself speaks HTTP.
- Do not put unrelated files under the case root.
- Treat access to `POST /runs` as code execution on the solver host.
- Keep OpenFOAM and the image up to date.

## Scope

- **In scope:** the FlowForge UI, the case model, the local runner, `flowforge-server`, and the
  release/build scripts.
- **Out of scope:** OpenFOAM itself, third-party solvers, and cases the user supplies.
