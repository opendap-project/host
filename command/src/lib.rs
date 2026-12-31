//! Shared conventions of the OpenDAP toolkit CLIs (spec §2 and Appendix A):
//! output modes, the error envelope and exit codes, command metadata and its
//! `schema` documents, the global flags, agent detection, and the entry point
//! every `opendap-<tool>` plugin shares with `opendap`. Interface layer: no use
//! case lives here.

pub mod entry;
pub mod env;
pub mod error;
pub mod global;
pub mod meta;
pub mod output;
pub mod schema;

pub use error::CliError;
pub use global::Global;
pub use meta::{Category, CommandMeta};
pub use output::{Output, OutputMode};
