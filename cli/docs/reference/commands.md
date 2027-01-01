<!-- Generated from the binaries' --help by cli/tests/reference.rs; do not edit. -->

# Command reference

Every command of `opendap` and of its developer plugins (`opendap-<tool>`, which `opendap <tool>` runs), with its help as the binaries print it. `opendap schema` and each plugin's `--schema` give the same commands as JSON: arguments, flags, output schema and error codes.

## `opendap`

```text
The command-line tool for the T1 and Blackbird OS.

Agents: run `opendap schema` for every command with its flags, output schema and error codes, then `opendap schema <command>`.

Usage: opendap [OPTIONS] [COMMAND]

Commands:
  version   Version details
  doctor    Check the host: platform, tools, QEMU for the emulator, the blackbird checkout (its emulator), the dev SSH key, the image
  schema    Machine-readable description of every command, or of one
  vm        Virtual T1 instances
  device    Physical and virtual T1 devices
  exec      Run a command on the target over SSH, or open a shell when none is given
  screen    The target's display
  input     Button and touch input
  hardware  The target's physical side: what is attached by hand, and its battery
  help      Print this message or the help of the given subcommand(s)

Options:
  -t, --target <SELECTOR>
          Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr>

          [env: OPENDAP_TARGET=]

  -o, --output <MODE>
          Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT)

          [possible values: human, json, ndjson, plain]

      --json
          Shorthand for --output json

      --no-input
          Never prompt or open an interactive session

          [env: OPENDAP_NO_INPUT=]

  -n, --dry-run
          Print what the command would do and change nothing

  -V, --version
          Print the bare version and exit (`opendap version --json` gives details)

  -h, --help
          Print help (see a summary with '-h')
```

## `opendap version`

```text
Version details

Usage: opendap version [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap doctor`

```text
Check the host: platform, tools, QEMU for the emulator, the blackbird checkout (its emulator), the dev SSH key, the image

Usage: opendap doctor [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap schema`

```text
Machine-readable description of every command, or of one

Usage: opendap schema [OPTIONS] [COMMAND]...

Arguments:
  [COMMAND]...  Command path, for example `vm start` (omit for every command)

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap vm list`

```text
Virtual T1 instances and their endpoints (SSH, VNC, QMP)

Usage: opendap vm list [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap vm get`

```text
One virtual T1 instance

Usage: opendap vm get [OPTIONS] [NAME]

Arguments:
  [NAME]  Instance name [default: default]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap vm start`

```text
Boot the virtual T1 headless and wait until SSH answers

Usage: opendap vm start [OPTIONS] [NAME]

Arguments:
  [NAME]  Instance name [default: default]

Options:
      --detach                   Return once QEMU runs, without waiting for the boot
  -t, --target <SELECTOR>        Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>            Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --wait-timeout <DURATION>  How long to wait for SSH, in seconds (`90`, `90s`, `3m`) [default: 180s]
      --json                     Shorthand for --output json
      --no-input                 Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run                  Print what the command would do and change nothing
  -h, --help                     Print help
```

## `opendap vm stop`

```text
Stop the virtual T1

Usage: opendap vm stop [OPTIONS] [NAME]

Arguments:
  [NAME]  Instance name [default: default]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap hardware get`

```text
What is attached to the target by hand (card, USB, charger), its battery's charge, the colour of its status LED and the light on its sensor

Usage: opendap hardware get [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap hardware update`

```text
Attach or detach something by hand, set the battery's charge or the light on the sensor (virtual devices)

Usage: opendap hardware update [OPTIONS] <--attach <WHAT>|--detach <WHAT>|--battery <PERCENT>|--light <LUX>>

Options:
      --attach <WHAT>
          Attach this, as a hand does (a card goes in its socket)

          Possible values:
          - microsd:     A microSD card (the board's card size; the same card each time)
          - usb-storage: A USB disk (1 GiB, the same disk each time)
          - usb-audio:   A USB DAC
          - charger:     A charger on the USB port

  -t, --target <SELECTOR>
          Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr>

          [env: OPENDAP_TARGET=]

      --detach <WHAT>
          Detach this, as a hand does

          Possible values:
          - microsd:     A microSD card (the board's card size; the same card each time)
          - usb-storage: A USB disk (1 GiB, the same disk each time)
          - usb-audio:   A USB DAC
          - charger:     A charger on the USB port

  -o, --output <MODE>
          Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT)

          [possible values: human, json, ndjson, plain]

      --battery <PERCENT>
          Set the battery's charge, in percent

      --json
          Shorthand for --output json

      --light <LUX>
          Set the light on the ambient light sensor, in lux

      --no-input
          Never prompt or open an interactive session

          [env: OPENDAP_NO_INPUT=]

  -n, --dry-run
          Print what the command would do and change nothing

  -h, --help
          Print help (see a summary with '-h')
```

## `opendap device list`

```text
Every known T1 with its transport, state and mode (today: the virtual T1)

Usage: opendap device list [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap device reboot`

```text
Restart the device, optionally into another boot mode (the device says which it has)

Usage: opendap device reboot [OPTIONS]

Options:
      --mode <MODE>        The mode to boot into: normal, debug (once), recovery, maskrom [default: normal] [possible values: normal, debug, recovery, maskrom]
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap device poweroff`

```text
Shut the device down in order

Usage: opendap device poweroff [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap exec`

```text
Run a command on the target over SSH, or open a shell when none is given

Usage: opendap exec [OPTIONS] [-- <CMD>...]

Arguments:
  [CMD]...  Command and arguments, after `--`; each argument reaches the device unchanged

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap screen capture`

```text
Capture the display to a PNG file

Usage: opendap screen capture [OPTIONS] [FILE]

Arguments:
  [FILE]  Output file (default: screen-<unix time>.png in the current directory)

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap input send key`

```text
Press a control by its role

Usage: opendap input send key [OPTIONS] <ROLE>

Arguments:
  <ROLE>  The control's role (action, volume-up, volume-down, main, back, select, menu; a device has some of them: the T1 the first four)

Options:
      --hold-ms <MS>       How long the control stays down, in milliseconds [default: 100]
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap input send key-down`

```text
Put a control down and leave it there (release it with key-up)

Usage: opendap input send key-down [OPTIONS] <ROLE>

Arguments:
  <ROLE>  The control's role on the device

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap input send key-up`

```text
Release a control put down with key-down

Usage: opendap input send key-up [OPTIONS] <ROLE>

Arguments:
  <ROLE>  The control's role on the device

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap input send keyboard`

```text
A key of a keyboard attached to the device, by its Linux name (left, right, enter…): it reaches the activity as a keyboard's key, not as a control

Usage: opendap input send keyboard [OPTIONS] <KEY>

Arguments:
  <KEY>  The key's Linux name without KEY_, lower case

Options:
      --down               Put it down only (release it with --up)
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --up                 Release it only
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap input send tap`

```text
Touch the display at a pixel (origin top left; the device checks it is on its display)

Usage: opendap input send tap [OPTIONS] <X> <Y>

Arguments:
  <X>  Horizontal pixel
  <Y>  Vertical pixel

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help
```

## `opendap cross`

```text
Cross-build the Cargo workspace in the current directory for Blackbird OS on aarch64.

Subcommands that link (build, test, run, rustc) link with zig (cargo-zigbuild) against the image's own glibc and the libraries of the sysroot (opendap sysroot); the others (check, clippy, doc…) need no linker and run as plain cargo for the same target and sysroot. Tests for aarch64 do not run on the host: `opendap cross test --no-run -p CRATE` builds them, and they run on a device or the virtual T1.

Its own flags come before the cargo subcommand; everything after it goes to cargo. Environment: OPENDAP_SYSROOT_DIR, OPENDAP_GLIBC (default 2.41, Debian trixie's libc6), RUSTFLAGS.

Usage: opendap cross [OPTIONS] <CARGO_ARGS>...

Arguments:
  <CARGO_ARGS>...
          The cargo subcommand and its arguments

Options:
  -t, --target <SELECTOR>
          Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr>

          [env: OPENDAP_TARGET=]

  -o, --output <MODE>
          Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT)

          [possible values: human, json, ndjson, plain]

      --json
          Shorthand for --output json

      --no-input
          Never prompt or open an interactive session

          [env: OPENDAP_NO_INPUT=]

  -n, --dry-run
          Print what the command would do and change nothing

  -h, --help
          Print help (see a summary with '-h')

Examples:
  opendap cross build --release -p blackbird-composer
  opendap cross --dry-run --json build -p blackbird-composer
```

## `opendap deploy`

```text
Deploy the current Cargo workspace's binaries to a running device as a development system extension, without rebuilding the image.

Each deployable crate declares, in its own Cargo.toml, [package.metadata.opendap.deploy] extension = "NAME" and restart = ["unit", …]; one workspace can hold the crates of several extensions. The default is every crate of --extension; named crates must share one extension. Naming crates updates only those in the extension and keeps the others; the default list replaces the extension, so a crate dropped from it leaves the device too.

The binaries are cross-built (opendap cross) and go to /usr/lib/blackbird/<binary> inside /var/lib/extensions/opendap-dev-<extension>, merged with `systemd-sysext refresh`; the crates' units are restarted. `systemd-sysext unmerge` and removing the folder return the device to its image.

Target: the running virtual T1 (vm:default); OPENDAP_DEVICE_SSH="ssh root@HOST" names another device, as a command that runs a shell script given as its last argument.

Usage: opendap deploy [OPTIONS] [CRATE]...

Arguments:
  [CRATE]...
          Crates to deploy (default: every crate of --extension)

Options:
  -t, --target <SELECTOR>
          Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr>

          [env: OPENDAP_TARGET=]

  -o, --output <MODE>
          Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT)

          [possible values: human, json, ndjson, plain]

      --json
          Shorthand for --output json

      --no-input
          Never prompt or open an interactive session

          [env: OPENDAP_NO_INPUT=]

  -n, --dry-run
          Print what the command would do and change nothing

      --debug
          Build debug binaries instead of release ones

      --extension <NAME>
          The extension whose crates deploy when none is named

          [default: system]

  -h, --help
          Print help (see a summary with '-h')

Examples:
  opendap deploy --dry-run
  opendap deploy --extension board
  opendap deploy --json blackbird-composer
```

## `opendap dev-key get`

```text
The key's path, whether it exists, and the image tree; changes nothing

Usage: opendap dev-key get [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help

Examples:
  opendap dev-key get
  opendap dev-key get --json
```

## `opendap dev-key create`

```text
Make the key if there is none, and write the image tree from it (idempotent)

Usage: opendap dev-key create [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help

Examples:
  opendap dev-key create --dry-run
  opendap dev-key create --json
```

## `opendap sysroot get`

```text
Where the sysroot is and whether it is installed

Usage: opendap sysroot get [OPTIONS]

Options:
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --json               Shorthand for --output json
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help

Examples:
  opendap sysroot get
  opendap sysroot get --json
```

## `opendap sysroot install`

```text
Unpack a sysroot archive (a tar) into the sysroot's place, replacing what was there only once it unpacked.

Blackbird OS releases will publish the sysroot; until they do, there is no release to look up and --from is required: the path or https URL of a sysroot archive (maintainers build one from the image's sysroot profile).

Usage: opendap sysroot install [OPTIONS]

Options:
      --from <PATH|URL>
          The archive: a path, or an https URL

  -t, --target <SELECTOR>
          Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr>

          [env: OPENDAP_TARGET=]

  -o, --output <MODE>
          Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT)

          [possible values: human, json, ndjson, plain]

      --sha256 <HEX>
          Refuse the archive unless its SHA-256 is this (64 hex digits)

      --json
          Shorthand for --output json

      --no-input
          Never prompt or open an interactive session

          [env: OPENDAP_NO_INPUT=]

  -n, --dry-run
          Print what the command would do and change nothing

  -h, --help
          Print help (see a summary with '-h')

Examples:
  opendap sysroot install --from blackbird-os-sysroot.tar --dry-run
  opendap sysroot install --from https://example.org/blackbird-os-sysroot.tar --sha256 HEX --json
```

## `opendap image build`

```text
Build a profile (default disk) of the image definition in the current folder or --dir

Usage: opendap image build [OPTIONS] [PROFILE]

Arguments:
  [PROFILE]  The profile: an output format of Blackbird OS's os/image/profiles.toml (disk, oci, sysroot) [default: disk]

Options:
      --dir <DIR>          The image definition's folder (default: the current folder)
  -t, --target <SELECTOR>  Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr> [env: OPENDAP_TARGET=]
      --blackbird <DIR>    The blackbird checkout (default: the one the definition's Include= names)
  -o, --output <MODE>      Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT) [possible values: human, json, ndjson, plain]
      --bsp <PATH>         Another board's support package instead of the profile's own (never with the development key)
      --json               Shorthand for --output json
      --keep-vm            Leave the build VM running after the build when this run started it
      --no-input           Never prompt or open an interactive session [env: OPENDAP_NO_INPUT=]
  -n, --dry-run            Print what the command would do and change nothing
  -h, --help               Print help

Examples:
  opendap image build oci --dry-run
  opendap image build disk --json
  opendap image build disk --dir blackbird/os/image
```
