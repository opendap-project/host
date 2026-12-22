# host

`cli/` and `desktop/`, one folder per former repository, and the library crates they share.

<!-- >>> odapkit sync: managed block from the workspace templates; edit them, not this block -->
Part of [OpenDAP](https://github.com/opendap-project). This repository is Open Source.

Contributor rules (English, confirmed information only, REUSE licensing, the `docs/` layout and its skills): the [contributor guide](https://github.com/opendap-project/.github/blob/main/CONTRIBUTING.md).
<!-- <<< odapkit sync -->

## Working here

- `cli/` and `desktop/` have their own `CLAUDE.md` with their rules; read the one for the folder you change. The shared crates (`model/`, `core/`, `command/`, `platform/`, `transports/`) follow `cli/CLAUDE.md`.
- One Cargo workspace at the root builds `cli/` and the shared crates: run `cargo` from the root (`CARGO_BUILD_JOBS=4` on the shared machine); clippy and the tests run at pre-push (`pre-commit install --hook-type pre-push`).
- A crate's folder is its name below the workspace's `crate-prefix` (`opendap-host`; [RFC 0022](https://github.com/opendap-project/rfcs/blob/main/text/0022-crate-folders-are-crate-names.md)): a new crate `opendap-host-x-y` goes in `x/y/`, never under a `crates/` folder.
- Requirements are edited in each folder's `docs/requirements/requirements.toml`; its README is rendered with `odapkit req render` and never edited by hand.
