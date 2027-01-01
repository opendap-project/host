//! The developer workflow behind the `opendap-<tool>` plugins (host CLI spec §5): cross-building a
//! Cargo workspace for Blackbird OS against its sysroot ([`cross`]), installing that sysroot from an
//! archive ([`sysroot`]), the development SSH key that virtual devices accept ([`devkey`]),
//! deploying a workspace's binaries to a running device as a development extension ([`deploy`]), and
//! building an image definition that includes Blackbird OS's in a Debian build VM ([`image`]).
//!
//! Application core: every use case acts through the [`System`] port (programs and files on the
//! host), which `opendap-host-platform` implements; host locations come from an environment
//! lookup ([`Env`]), so the use cases hold no platform code and are tested against a fake.

pub mod cross;
pub mod deploy;
pub mod devkey;
pub mod image;
pub mod locations;
pub mod sysroot;
pub mod system;

#[cfg(test)]
mod fake;

pub use system::{Cmd, HostOs, System};

/// An environment lookup: `std::env::var` in the binaries, a map in tests.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Schema IDs the developer plugins publish.
pub const SCHEMAS: &[&str] = &[
    cross::SCHEMA,
    deploy::SCHEMA,
    devkey::SCHEMA,
    image::SCHEMA,
    sysroot::SCHEMA,
];
