use std::{env, time::Duration};

pub(crate) fn ran_in_child() -> bool {
    crate::isolation::run_exact(Duration::from_secs(30), |cmd| {
        let pass = ["PATH", "SQUEAL_NODE", "SQUEAL_PEER_NODE"];
        cmd.envs(
            pass.into_iter()
                .filter_map(|k| env::var_os(k).map(|v| (k, v))),
        )
        .env("GIT_NO_REPLACE_OBJECTS", "1");
    })
}
