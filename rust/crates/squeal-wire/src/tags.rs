use crate::WireError;

// One spelling for both directions. No case conversion (notably `node-test`).
macro_rules! tags {
    ($type:ident { $($variant:ident => $tag:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $type { $($variant),+ }

        impl $type {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $tag),+ }
            }
        }

        impl TryFrom<&str> for $type {
            type Error = WireError;

            fn try_from(tag: &str) -> Result<Self, WireError> {
                match tag {
                    $($tag => Ok(Self::$variant),)+
                    _ => Err(WireError::Invalid(stringify!($type))),
                }
            }
        }
    };
}

tags!(Method {
    Start => "start",
    Invalidate => "invalidate",
    Recheck => "recheck",
    Affected => "affected",
    Closure => "closure",
    Enumerate => "enumerate",
    TestFiles => "testFiles",
    GlobalSetups => "globalSetups",
    Environment => "environment",
    Run => "run",
    Cancel => "cancel",
    Close => "close",
    Tree => "tree",
    Write => "write",
    Blobs => "blobs",
    Install => "install",
    Setup => "setup",
    CoreEnvironment => "coreEnvironment",
    Admit => "admit",
    MarkDirty => "markDirty",
    SweepDirty => "sweepDirty",
    EnvPath => "envPath",
});

tags!(HostRunner {
    Vitest => "vitest",
    NodeTest => "node-test",
    Pytest => "pytest",
    Jest => "jest",
});

tags!(Member {
    Recheck => "recheck",
    GlobalSetups => "globalSetups",
});
