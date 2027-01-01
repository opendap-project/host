# CLI

The `opendap` command-line tool: OpenDAP's adb, agentic-first, for advanced users and package developers working with OpenDAP devices, real or virtual. Written in Rust; it sits next to OpenDAP Desktop, not in the Developer Toolkit.

## Working here

- Rust style is the standard rustfmt style; clippy runs with `-D warnings` (pre-push hook, `pre-commit install --hook-type pre-push`, and the root's `check.toml`). The Cargo workspace is at the root of `host`; the shared library crates are its folders beside `cli/` (`../model/`, `../core/`, `../develop/`, `../command/`, `../platform/`, `../transports/`). The developer plugins (`opendap-<tool>`) are binaries of this crate (`src/plugins/`); their logic is in `../develop/`. Build with `CARGO_BUILD_JOBS=4` on the shared machine.
- `docs/reference/commands.md` is generated from the binaries' help: after changing a command, `REFERENCE_WRITE=1 cargo test -p opendap-host-cli --test reference`.
- Requirements are edited in `docs/requirements/requirements.toml`; `docs/requirements/README.md` is rendered from it with `odw req render` and never edited by hand.
- This is the user-side CLI (like adb), not the Developer Toolkit: maintainer tooling belongs in the toolkit repositories. Use other repositories (blackbird's emulator `opendap emulator`, toolkit tools) through their documented interfaces, not their internals.
