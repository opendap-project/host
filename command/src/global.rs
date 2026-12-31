//! The global flags, identical in `opendap` and every `opendap-<tool>` plugin (spec Appendix A.2).

use clap::Args;

/// Flags shared by every command.
#[derive(Debug, Clone, Default, Args)]
pub struct Global {
    /// Device or VM selector: vm:<name>, usb:<serial>, net:<host>[:port], serial:<path>, maskrom:<bus>-<addr>
    #[arg(
        short = 't',
        long,
        global = true,
        env = "OPENDAP_TARGET",
        value_name = "SELECTOR"
    )]
    pub target: Option<String>,

    /// Output mode (default: human on a TTY, JSON when piped or under an agent; env OPENDAP_OUTPUT)
    #[arg(short = 'o', long, global = true, value_name = "MODE",
          value_parser = ["human", "json", "ndjson", "plain"])]
    pub output: Option<String>,

    /// Shorthand for --output json
    #[arg(long, global = true)]
    pub json: bool,

    /// Never prompt or open an interactive session
    #[arg(long, global = true, env = "OPENDAP_NO_INPUT",
          value_parser = clap::builder::BoolishValueParser::new())]
    pub no_input: bool,

    /// Print what the command would do and change nothing
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,
}
impl Global {
    /// The flags given, as arguments to pass on to a plugin: `opendap --json deploy` runs
    /// `opendap-deploy --json`.
    pub fn forward(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(t) = &self.target {
            args.extend(["--target".to_string(), t.clone()]);
        }
        if let Some(o) = &self.output {
            args.extend(["--output".to_string(), o.clone()]);
        }
        if self.json {
            args.push("--json".into());
        }
        if self.no_input {
            args.push("--no-input".into());
        }
        if self.dry_run {
            args.push("--dry-run".into());
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Probe {
        #[command(flatten)]
        global: Global,
    }

    #[test]
    fn forwarded_flags_parse_back_to_the_same_flags() {
        let p = Probe::try_parse_from(["x", "-t", "vm:default", "-o", "plain", "--json", "-n"])
            .unwrap();
        let f = p.global.forward();
        assert_eq!(
            f,
            [
                "--target",
                "vm:default",
                "--output",
                "plain",
                "--json",
                "--dry-run"
            ]
        );
        let back = Probe::try_parse_from(std::iter::once("x".to_string()).chain(f)).unwrap();
        assert_eq!(back.global.forward(), p.global.forward());
        assert!(
            Probe::try_parse_from(["x"])
                .unwrap()
                .global
                .forward()
                .is_empty()
        );
    }
}
