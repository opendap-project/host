# CLI

The `opendap` command-line tool: OpenDAP's adb, agentic-first, for advanced users and package developers working with OpenDAP devices, real or virtual. Written in Rust; it sits next to OpenDAP Desktop, not in the Developer Toolkit.

Part of [OpenDAP](https://github.com/opendap-project).

## Status

A first slice of the [CLI spec](docs/specs/opendap-cli.md) is implemented. It works against the virtual T1 only:

| Command | What it does |
|---|---|
| `version` | Version, commit, build target and model schema IDs |
| `doctor` | Checks the host platform, `ssh` and `python3`, QEMU, the blackbird checkout (its emulator), the development SSH key and the virtual device's image. Exits 1 when any check is an error |
| `schema [<command>]` | Command metadata as JSON: arguments, flags, category, idempotency, output schema, error codes, examples |
| `vm list`, `vm get [<name>]` | The virtual T1 instance, its state (`stopped`, `booting`, `running`) and endpoints |
| `vm start [<name>]`, `vm stop [<name>]` | Boots the virtual T1 and waits until SSH answers (`--detach` returns at once, `--wait-timeout` defaults to `180s`); stops it. Both are idempotent |
| `device list` | Every known T1 with its transport, state and mode. Today only `vm:default` |
| `device reboot [--mode normal\|debug\|recovery\|maskrom]`, `device poweroff` | Restarts the device into a boot mode, or shuts it down in order: a direct request, never an imitation of the button combinations. A mode the device lacks exits 11 |
| `exec [-- cmd…]` | Runs a command on the target over SSH, or opens a shell when none is given |
| `screen capture [file]` | Saves the display as a 320 × 480 PNG |
| `input send key <role>` | Presses a control by its role, on the T1 `action`, `volume-up`, `volume-down` or `main` (`--hold-ms`, default 100) |
| `input send key-down <role>`, `input send key-up <role>` | Puts a control down and leaves it there, then releases it: holds and combinations of any length |
| `input send tap <x> <y>` | Touches the display at a pixel |
| `hardware get` | What is attached to the target by hand (`microsd`, `usb-storage`, `usb-audio`, `charger`) and its battery's charge. The hardware's state, not the system's: a card is attached from the moment it is in its socket, mounted or not |
| `hardware update --attach <what>`, `--detach <what>`, `--battery <percent>` | Attaches or detaches one of those, or sets the charge (virtual devices). Idempotent: attaching what is attached changes nothing |

The developer plugins, which `opendap <tool>` runs (`opendap-<tool>` binaries built from this crate, spec §5 "Developer plugins"):

| Command | What it does |
|---|---|
| `cross <cargo args…>` | Cross-builds the current Cargo workspace for aarch64 against the Blackbird OS sysroot and the image's glibc (cargo-zigbuild) |
| `deploy [--extension NAME] [--debug] [crate…]` | Cross-builds the workspace's deployable crates and installs their binaries on the running device as a development extension, `opendap-dev-<extension>` |
| `dev-key get`, `dev-key create` | The development SSH key that images built for the virtual board accept, and the image tree that carries its public half |
| `image build [PROFILE] [--dir DIR] [--keep-vm]` | Builds Blackbird OS's image definition, or a derivative that includes it, with mkosi in a Debian build VM (Lima, `OPENDAP_BUILD_VM`, default `opendap-build`), passing each profile the inputs the blackbird checkout's `os/image/profiles.toml` lists |
| `sysroot get`, `sysroot install --from PATH\|URL [--sha256 HEX]` | The cross-compilation sysroot; `install` unpacks a sysroot archive (releases do not publish one yet, so `--from` is required) |

Their help is in the generated [command reference](docs/reference/commands.md). Every other command in the spec is not implemented yet.

`input send tap` goes through the virtual device's tablet, which the composer treats as one finger.

## Build

```sh
cargo build            # target/debug/opendap and the opendap-<tool> plugins, at the root of host
cargo test --workspace
cargo install --locked --path cli   # opendap and its plugins, side by side in ~/.cargo/bin
```

`docs/reference/commands.md` is generated from the binaries' help and checked by `cli/tests/reference.rs`; after a change to a command, `REFERENCE_WRITE=1 cargo test -p opendap-host-cli --test reference` rewrites it.

Tests never inherit a hook's `GIT_*` variables: under pre-commit, git exports `GIT_DIR`, `GIT_INDEX_FILE` and others, and a test whose git inherits them acts on the repository being committed. Every child process a test starts drops them (`env_remove`). Each language's protection is in the Developer Toolkit's [rule](https://github.com/opendap-project/tools#tests-never-inherit-a-hooks-git-variables); `odw audit` flags a test file that runs git without it.

## Usage

```sh
opendap doctor
opendap vm start
opendap device list
opendap exec -- uname -a
opendap screen capture /tmp/t1.png
opendap input send key volume-up
opendap vm stop
```

### Virtual T1 backend

Virtual devices run from the emulator, the `emulator/` folder of a blackbird checkout, through its tool `opendap emulator` (`emulator/runner/bin/opendap-emulator`, the developer plugin blackbird declares; `opendap emulator` finds it once that folder is on PATH, and the transport runs it by path; status as JSON, lifecycle, management link, screen and input). The CLI finds it under `$ODAP_BLACKBIRD_DIR`, or under the workspace's `blackbird` row in `repos.tsv` above the current directory.

The emulator takes the image from `OPENDAP_IMAGE`, else from a blackbird checkout's image build when there is one, else from `~/.local/share/opendap/images/blackbird-os-disk.raw`, where released images will go (through `opendap image pull`, not built yet). `opendap` needs no toolkit for any of this (RFC 0009). While the image is missing, `doctor` reports it and `vm start` fails with `vm.image_missing`.

### Developer plugins

`opendap cross`, `opendap deploy`, `opendap dev-key` and `opendap sysroot` read `OPENDAP_SYSROOT_DIR` (default `~/.cache/opendap/sysroot/trixie-arm64`, in a case-sensitive sparse image on macOS), `OPENDAP_GLIBC` (default `2.41`) and `OPENDAP_DEVICE_SSH` (a command that runs a shell script on another device, for example `ssh root@HOST`; without it, `deploy` reaches the virtual T1 through the emulator). The development key lives in `$XDG_DATA_HOME/opendap/dev-ssh`: `id_ed25519` and `tree/root/.ssh/authorized_keys`, a layout the emulator and the image build read without running the plugin.

```sh
opendap sysroot install --from blackbird-os-sysroot.tar --sha256 <hex>
opendap deploy --dry-run                 # in a Cargo workspace whose crates declare [package.metadata.opendap.deploy]
opendap deploy blackbird-composer
```

### Shared conventions

- **Global flags:** `-t/--target <selector>` (env `OPENDAP_TARGET`), `-o/--output human|json|ndjson|plain` (env `OPENDAP_OUTPUT`), `--json`, `--no-input` (env `OPENDAP_NO_INPUT=1`), `-n/--dry-run`, `-V/--version` (bare version).
- **Output:** stdout carries data only; notes and errors in text go to stderr. Without `--output`, the output is human on a TTY and JSON when stdout is piped or an agent is detected. Every JSON document has a `schema` (`opendap.<kind>/v1`); lists are `{"items":[…]}`; mutations carry `changed`; `--dry-run` prints a `plan` and changes nothing. Human output may change between versions; scripts should use JSON.
- **Errors:** in JSON modes, stdout carries `{"schema":"opendap.error/v1","ok":false,"error":{code, message, hint, fix, retryable, details, docs}}`. Codes are stable and listed per command by `opendap schema`.
- **Exit codes:** 0 success, 1 failure, 2 usage, 3 not found, 8 timeout, 10 precondition failed, 11 unsupported (the full table is in the [CLI spec](docs/specs/opendap-cli.md), Appendix A.4).
- **Targets:** selectors are `vm:<name>`, `usb:<serial>`, `net:<host>[:port]`, `serial:<path>` and `maskrom:<bus>-<addr>`. Only `vm:default` is reachable today; the other kinds fail with `target.unsupported`. Without `--target`, the single running T1 is used.
- **`exec`:** each argument reaches the device unchanged (it is quoted for the remote shell); use `exec -- sh -c '…'` for pipelines. In human and plain modes the remote exit code is returned. In JSON mode the result carries `exit_code`, `stdout` and `stderr`, and the process exits 1 when the remote command failed. A shell without a command needs a TTY; with `--no-input`, `OPENDAP_NO_INPUT=1`, JSON output or no TTY it fails with `input.missing`.
- **Prompts:** none in this slice. Interactive sessions are allowed only when stdin and stderr are TTYs, no agent is detected, `CI` is unset and `--no-input` is not set.

## Layout

- `Cargo.toml`, `build.rs`, `src/`, `tests/` — the crate of the `opendap` binary and its developer plugins (`src/plugins/`)
- `../develop/` — the developer workflow behind the plugins
- `../model/`, `../core/`, `../command/`, `../platform/`, `../transports/` — the library crates, shared with OpenDAP Desktop; the Cargo workspace (`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `check.toml`) is at the root of `host`, layered as the [Rust crate architecture](https://github.com/opendap-project/workspace/blob/main/docs/specs/rust-crate-architecture.md) sets out
- `docs/` — requirements and the [CLI spec](docs/specs/opendap-cli.md)

Project templates for developers (a HAT, a distribution based on Blackbird OS) are in the [OpenDAP Developer Kit](https://github.com/opendap-project/devkit/tree/main/templates).

### Crates

| Crate | Folder | Layer | Contents |
|---|---|---|---|
| `opendap-host-model` | `model/` | Domain model | Types and schema IDs: devices, targets, virtual T1 instances, exec results, captures, input events, findings, error codes and errors as data |
| `opendap-host-core` | `core/` | Application core | Use cases (resolve a target, list devices, list, get, start and stop the virtual T1, exec, capture the screen, send input, doctor) written against ports: `VmProvider`, `VmBackend`, `DeviceTransport`, `ScreenSource`, `InputSink`, `HostProbe`, `Clock`. The `contract` feature exposes one test suite per port |
| `opendap-host-transports-emulator` | `transports/emulator/` | Adapter | Virtual devices through the emulator's `opendap emulator` (blackbird `emulator/`), discovery of its checkout, and their `doctor` checks |
| `opendap-host-transports-ssh` | `transports/ssh/` | Adapter | Commands over SSH, each argument quoted for the remote shell |
| `opendap-host-platform` | `platform/` | Adapter | Program lookup, the system clock, the host's `doctor` checks (platform, programs, QEMU), and programs and files for the developer workflow (`HostSystem`) |
| `opendap-host-develop` | `develop/` | Application core | The developer workflow, written against one port to the host (`System`): cross-builds against the sysroot, the sysroot's install from an archive, the development key, deploy plans and runs, image builds in the Lima build VM (`image`) |
| `opendap-host-command` | `command/` | Interface | Conventions of `opendap` and its plugins: global flags, output modes, the error envelope, exit codes, command metadata and its `schema` documents, agent detection, the entry point plugins share |
| `opendap-host-cli` | `cli/` | Interface | The `opendap` binary and the developer plugins (`opendap-cross`, `opendap-deploy`, `opendap-dev-key`, `opendap-sysroot`, `opendap-image`): the command trees, command metadata (`src/meta.rs`, each plugin's own), dispatch of external subcommands, wiring of the adapters into the cores, rendering |

Dependencies point inward only: the model depends on no other crate here; the core on the model; adapters on the core and the model (the transports also use `opendap-host-platform` to find programs); the interface crates on everything above. The model and the core do no I/O and hold no platform code. Platform-specific code lives in the adapters, which support POSIX hosts.

Tests: unit tests of the cores run against fake adapters; each adapter runs the contract suite of the ports it implements; `cli/tests/` checks the binaries, the plugins' command-line contract (`plugins.rs`) and that the command reference is current (`reference.rs`). End-to-end checks run against the virtual T1 by hand (see [Usage](#usage)).

## License

This folder follows the [REUSE](https://reuse.software) layout: license texts live in the root's `LICENSES/` and the root's `REUSE.toml` maps each path to its license.

- Default (the `opendap` binary): **GNU GPL v3.0 or later** (`GPL-3.0-or-later`)
- The library crates (`opendap-host-model`, `opendap-host-core`, `opendap-host-develop`, `opendap-host-transports-emulator`, `opendap-host-transports-ssh`, `opendap-host-platform`, `opendap-host-command`): **Mozilla Public License 2.0** (`MPL-2.0`), libraries shared with OpenDAP Desktop and plugins
- Markdown files and `docs/`: **Creative Commons Attribution-ShareAlike 4.0** (`CC-BY-SA-4.0`)

Copyright © 2026 The OpenDAP Project.
