//! Remote execution (specs 021, 026 and 029). The provider registry owns all vendor decisions.

macro_rules! names {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn as_str(self) -> &'static str { match self { $(Self::$variant => $text),+ } }
            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.as_str()) }
        }
    };
}

pub mod admission;
pub mod blob_cache;
pub mod bundle;
pub mod commands_there;
pub mod connect;
pub mod coverage;
pub mod daemon_lane;
pub mod disk_check;
pub mod disk_recheck;
pub mod dormant;
pub mod environment;
pub mod exec_host;
pub mod git_version;
pub mod lane;
pub mod lease;
pub mod lease_wait;
pub mod machine_gone;
pub mod machine_share;
pub mod package_manager;
pub mod places;
pub mod policy_remote;
pub mod pool_router;
pub mod pools;
pub mod presence;
pub mod provider;
pub mod providers;
pub mod prune;
pub mod prune_unused;
pub mod registry;
pub mod remote_key;
pub mod remote_setup;
pub mod settings;
pub mod ssh;
pub mod summary;
pub mod tar;
pub mod tree;
pub mod tree_install;
pub mod tree_wire;
