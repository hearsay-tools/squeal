//! `SHAPE` (`src/core/daemon/policy.ts`): every key of the policy with its rule. The leaves of
//! `policy.ts` and the small sections are in [`crate::leaves`]; the rules with more to them in
//! their own modules.

use crate::leaves::*;
use crate::merge::{Rule, Shape};
use crate::{checks, containers, projects, remote, runtime};

use Rule::{Leaf as L, Shape as S};

/// Every key of the policy, mirroring `DEFAULT_POLICY`.
pub(crate) static SHAPE: Shape = &[
    ("interrupt", S(&[("onRegression", L(boolean))])),
    (
        "stop",
        S(&[
            ("blockOnKnownFailures", L(boolean)),
            ("requireFullSuite", L(boolean)),
            ("waitMs", L(at_least_zero)),
            ("requireSlowSuite", L(boolean)),
            ("slowWaitMs", L(at_least_zero)),
            ("maxHolds", L(positive_integer)),
        ]),
    ),
    ("checks", L(checks::check_groups)),
    ("testCommand", S(&[("denyWhenCurrent", L(boolean))])),
    ("baseline", S(&[("onStart", L(on_start))])),
    ("inputs", L(inputs)),
    ("runtimeFiles", L(runtime::runtime_files)),
    ("observe", S(&[("runtimeInputs", L(boolean))])),
    ("env", S(&[("allowlist", L(strings))])),
    (
        "runner",
        S(&[
            ("tierSize", L(positive_integer)),
            ("backlogTierSize", L(positive_integer)),
            ("timeoutMs", L(timeout_ms)),
            ("hostIdleMinutes", L(host_idle_minutes)),
            ("nice", L(runner_nice)),
        ]),
    ),
    ("nodeTest", L(projects::node_test)),
    ("pytest", L(projects::pytest)),
    ("jest", L(projects::jest)),
    ("containers", L(containers::container_targets)),
    (
        "vitest",
        S(&[("excludeProjects", L(strings)), ("exclude", L(globs))]),
    ),
    (
        "slow",
        S(&[
            ("include", L(slow_include)),
            ("maxWorkers", L(positive_integer)),
            ("maxLoadPerCpu", L(above_zero)),
            ("maxDeferMs", L(at_least_zero)),
            ("maxParallel", L(positive_integer)),
            ("rank", L(rank)),
            ("trigger", L(trigger)),
            ("quietMs", L(at_least_zero)),
        ]),
    ),
    ("delivery", S(&[("uncoveredEdits", L(boolean))])),
    (
        "daemon",
        S(&[
            ("idleExitMinutes", L(above_zero)),
            ("unusedExitMinutes", L(above_zero)),
            ("maxCommitDaemons", L(max_commit_daemons)),
        ]),
    ),
    (
        "store",
        S(&[
            ("retentionDays", L(at_least_zero)),
            ("maxSizeMb", L(max_size_mb)),
        ]),
    ),
    ("ci", S(&[("proof", S(&[("ignore", L(proof_ignore))]))])),
    (
        "complexity",
        S(&[
            ("enabled", L(boolean)),
            ("threshold", L(positive_integer)),
            ("include", L(globs)),
            ("exclude", L(globs)),
            ("maxFileBytes", L(positive_integer)),
            ("blocking", L(boolean)),
        ]),
    ),
    (
        "coverage",
        S(&[
            ("enabled", L(boolean)),
            ("untested", L(boolean)),
            ("exclude", L(globs)),
            ("children", L(boolean)),
        ]),
    ),
    (
        "crap",
        S(&[("enabled", L(boolean)), ("threshold", L(above_zero))]),
    ),
    (
        "lint",
        S(&[
            ("enabled", L(boolean)),
            ("include", L(globs)),
            ("exclude", L(globs)),
            ("blocking", L(boolean)),
            ("tools", L(lint_tools)),
        ]),
    ),
    (
        "shared",
        S(&[
            ("ref", L(shared_ref)),
            (
                "lookAgain",
                S(&[
                    ("everySeconds", L(every_seconds)),
                    ("forSeconds", L(for_seconds)),
                ]),
            ),
        ]),
    ),
    ("requires", S(&[("commands", L(remote::commands))])),
    (
        "remote",
        S(&[
            ("allowed", L(boolean)),
            ("needsRepository", L(remote::needs_repository)),
            ("alwaysLocal", L(remote::always_local)),
            ("ignoredInputs", L(remote::ignored_inputs)),
            ("setup", L(remote::setup)),
        ]),
    ),
    ("gate", S(&[("groups", L(gate_groups))])),
    ("node", L(node)),
    ("watcher", S(&[("legacy", L(boolean))])),
];
