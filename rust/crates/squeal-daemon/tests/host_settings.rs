//! A registration's host pool settings (row 032-372): `squeal_daemon::host_pool::settings` over
//! private temporary git layouts and user configs. Nothing reads the live user config, and no
//! process environment is changed.
//!
//! The `ts` tests compare with TypeScript 0.1.812's `capacityReader` and `repositoryRootOf` and
//! are ignored unless asked for: from `rust/`, `SQUEAL_NODE=$(command -v node) cargo test -p
//! squeal-daemon --test host_settings -- --ignored ts::`, Node 22.19 or later, repository `src/`.
#![cfg(unix)]

#[path = "host_settings/fixture.rs"]
mod fixture;
#[path = "host_settings/git_config.rs"]
mod git_config;
#[path = "host_settings/large.rs"]
mod large;
#[path = "host_settings/layouts.rs"]
mod layouts;
#[path = "host_settings/ts.rs"]
mod ts;
#[path = "host_settings/values.rs"]
mod values;
