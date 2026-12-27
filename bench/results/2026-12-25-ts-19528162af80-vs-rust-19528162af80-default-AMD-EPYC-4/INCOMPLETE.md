# Incomplete: stable alone in the stress cell, stopped by the harness

19528162af, cell `stress`, stable only. All six sessions ran to their end. The harness then failed with "lost daemon during idle": stable ends the daemon of a worktree 3 s after its last session, the sessions ended minutes apart under this load, and the harness expects every daemon to live until the last one stops. It is not a crash.

What the sessions show: the last broad edit was not done after 300 s in any of the six worktrees (427 to 496 of 500 pending), as in the Rust leg (suffix `-2`). Three breaks had no verdict after 60 s (69 to 74 s). No verdict was wrong and no message was missed.
