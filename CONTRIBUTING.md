# Contributing to FlowForge

Thanks for helping. FlowForge is a small workbench around OpenFOAM, and the rules are simple.

## Before you start

- **Keep the OpenFOAM model pure Rust and wasm-safe.** `crates/openfoam` must not touch
  `std::fs`, `std::process` or OS paths; it parses, validates and writes dictionaries.
- **Keep UI in `crates/app`.** It is the only crate with egui code. Platform differences come
  in as injected services, never `#[cfg(target_arch)]` branches in the app.
- **Use the theme tokens.** No literal colours in UI code; the palette lives in
  `crates/theme`.
- **A parser or runner change needs a test.** Add it to the crate that owns the behaviour,
  not to a UI test.

## Workflow

```sh
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --release -p flowforge-desktop
```

For the web build:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk serve
```

For a real OpenFOAM run, install OpenFOAM and point the local backend at it, or run
`flowforge-server` on the solver host (see `docs/REMOTE_SERVER.md`).

## Pull requests

- Explain the problem and the approach.
- Include the commands you ran and, for UI work, a screenshot.
- Update the changelog for user-visible changes.
- One logical change per pull request.

## Reporting bugs

Open an issue with the version or commit, the OpenFOAM version, the backend (Demo / Local /
Remote), the case folder if it can be shared, and the relevant log tail.

## Licence

By contributing you agree that your contribution is licensed under Apache-2.0.
