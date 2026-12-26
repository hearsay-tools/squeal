PASS on `206aace2c11f91092272f4ea314bf64647cc5e27`: row 032-934, second round

The repair of the blocker in [`row-934.md`](row-934.md), commits `1cb440885e` (red) and `206aace2c1` on `f07597912a`. No blocker. A failure is told once: in 1,380 pairs of real hooks, none silent and none told twice.

Reviewer: Claude Opus 5.6, because Codex wrote the code. The setup and the scripts are those of the first round, on a new host with 8 virtual CPUs. Sha256 of `/proc/<daemon pid>/exe`, first 12 characters: base `370df7180e` `2b2ad8034033`, first version `f07597912a` `975ef7c62aee`, repair `94933105ac5c`.

## What changed

The vote for a delivered message now takes the turn of its session before it uses up the report, waits for it 2.5 s at most, and then checks the registration again. While the vote has the turn, the slow hook's first step cannot make the slot busy.

## 1. Pairs

Real hooks, a running daemon, a slow file for which Stop waits, and a recorded failure before each Stop.

| Build | Pairs with one session | Pairs with two sessions | Silent | Told twice | Slow hook ended early |
| --- | --- | --- | --- | --- | --- |
| Base | 110 | 220 | 15 | 0 | 0 |
| First version | 350 | 700 | 0 | 6 | 142 |
| Repair | 460 | 920 | **0** | **0** | **0** |

Half of the pairs are Claude Code and half Codex. This host is faster than the one of the first round, so the first version told twice less often (6 of 1,050, before 28 of 740). At that rate 1,380 pairs would show about eight. The fast Stop took a median of 35 to 64 ms on the repair and 32 to 60 ms on the first version.

## 2. What the new wait can break

In the daemon, with my own tests in both harnesses. After each case the next turn's Stop must tell the failure exactly when the vote was not stored, and it did every time.

| Case | Vote | Message |
| --- | --- | --- |
| The turn is held for 0 to 1.7 s | stored when the turn is free | not told again |
| The turn is held for 2.1 or 2.4 s, past the report's own deadline of 2 s | refused | told again, once |
| The holder hangs | refused after 2.5 s | told again, once |
| Two votes for one report at once, 30 times | exactly one counts, also when one says yes and one says no | as that vote says |
| The same vote again later | refused | no change |
| A new prompt while the vote waits | refused, the prompt took 8 ms | told again, once |
| The session ends while the vote waits | refused, the end took 13 ms | |
| A second Stop while the vote waits for the turn or for the store | stored | not told again |
| Another session starts meanwhile | | 27 ms, not held up |

With real processes, 12 pairs for each harness and case, a pause of 2.5 s before the next turn:

- **The slow hook is killed or hangs** at a random moment in the first 110 ms: 48 of 48 told once. A killed hook does not keep the turn, because the daemon's thread holds it.
- **With the store locked** (0.6 or 3 s) and the slow or fast hook killed or hanging, the daemon killed or stopped, or the session ended: no failure was lost on the repair. Many were told twice there, as decided for a later row. The base lost 4 of 12 with a killed daemon and Codex.
- **The daemon hangs for 2.5 s** without a lock: 24 of 24 told once.
- **Limits:** the longest fast Stop on the repair took 0.34 s, apart from those I stopped by hand. The longest session end took 0.25 s. The next turn worked every time.

Hook times of single Stops and tool hooks: no difference. The median Stop took 84 ms on the base and 86 ms on the repair with Claude Code, and 71 and 70 ms with Codex.

## 3. The slow hook that ended early

It does not any more: 0 of 1,380 pairs, against 142 of 1,050 on the first version in the same runs. It still ends early with three Stops of one session at once (18 of 24 pairs, base 4 of 24), and with the store locked, there on the base too. No failure was lost in either.

A failing slow test still reaches the session: 192 of 192 pairs, by the slow Stop, the waiter or the next prompt. The base told 191 of 192.

## Tests

`cargo test -p squeal-daemon --features dev-harness --lib <filter> -- --include-ignored`, with my own tests in the same file, on Node 26.13.0 and on Node 22.19.0:

- `slow::` 97 passed, `vote` 56 passed, `held::` 12 passed, 0 failed, the same on both. The filters overlap, and five of the tests are mine.
- The new test `live_fast_vote_during_record_wait_pays_only_delivered_news` stalls the wait record while the vote arrives. That is the case the first round asked for.

## Not tested

- A vote that the operating system delays between the output and the daemon. The cases with a held turn stand in for it.
- The quiet daemon (row 942), the outside lock of 400 ms (a later row), stable (measured in the first round), Antigravity, and a real Claude Code or Codex program.
- The full suites.
