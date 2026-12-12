# squeal-ps: every branch of the `ps` model, and its case (row 032-20)

Each branch of the TypeScript `ps` model (`src/core/ps/`) and of the helpers `squeal-ps` ports for it, with a `ps-model.jsonl` case that takes each arm. Lines are the TypeScript's at this branch's base (no file under `src/` changed here but for exports). The cases were found by running each case group alone under V8 coverage (`vitest --coverage.provider=v8`); an arm no case takes says why. `settings` cases are named `settings <name>`; `data lines` is `data-cases.ts` (`parseMark`, `hostOf`, the store processes, `antigravityInstalled`); `measure <name>` one measure case.

An entry reads `line kind (function): case per arm`, arms in order (`if`: then, else; `cond-expr`: then, else; `binary-expr`: each operand; `switch`: each case).

## `ps/measure.ts`

- 51 binary-expr (`below`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 55 if (`below`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 57 binary-expr (`below`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 70 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 77 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 78 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 78 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 86 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 87 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 89 if (`measure`): measure host-unread-and-orphans · measure cpu-moves-between-samples
- 90 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 90 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 98 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 98 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 104 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 106 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 106 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 108 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 109 binary-expr (`measure`): measure cpu-moves-between-samples · measure children-unread
- 109 binary-expr (`measure`): measure cpu-moves-between-samples · measure children-unread
- 112 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 119 if (`measure`): measure reapers-unknown · measure cpu-moves-between-samples
- 119 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 121 binary-expr (`measure`): measure cpu-moves-between-samples · —. Not taken: unreachable: one table read gives every row children's times or none (`childTicks` is the source's), so an ended process has them when its parent does.
- 125 cond-expr (`measure`): measure host-unread-and-orphans · measure cpu-moves-between-samples
- 125 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 129 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 131 if (`measure`): measure cpu-moves-between-samples · measure reapers-unknown
- 132 cond-expr (`measure`): measure host-unread-and-orphans · measure reapers-unknown
- 136 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 137 binary-expr (`measure`): measure cpu-moves-between-samples · measure children-unread
- 145 cond-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 145 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 146 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 147 if (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 148 cond-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 148 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 150 cond-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 150 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 150 binary-expr (`measure`): measure cpu-moves-between-samples · —. Not taken: unreachable: a row whose own CPU is known lived or was born in the window, and both count at its home, itself.
- 152 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 153 cond-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 156 cond-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 156 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 158 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 159 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 160 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 163 binary-expr (`measure`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 181 binary-expr (`sumCosts`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 183 cond-expr (`sumCosts`): measure no-window · measure cpu-moves-between-samples
- 183 binary-expr (`sumCosts`): measure cpu-moves-between-samples · measure no-window
- 188 cond-expr (`sumCosts`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 188 binary-expr (`sumCosts`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 192 binary-expr (`sumCosts`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 196 binary-expr (`sumCosts`): measure cpu-moves-between-samples · measure cpu-moves-between-samples

## `ps/processes.ts`

- 32 if (`parseMark`): data lines · data lines
- 35 cond-expr (`parseMark`): data lines · data lines
- 38 cond-expr (`parseMark`): data lines · data lines
- 39 cond-expr (`parseMark`): data lines · data lines
- 46 if (`attribute`): daemons-tests-and-pool · without-marks
- 48 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 50 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 57 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 57 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 59 if (`attribute`): without-marks · daemons-tests-and-pool
- 59 binary-expr (`attribute`): without-marks · without-marks
- 60 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 61 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 62 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 69 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 69 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 70 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 71 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 75 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 75 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 82 cond-expr (`attribute`): without-marks · daemons-tests-and-pool
- 85 cond-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 87 cond-expr (`attribute`): — · daemons-tests-and-pool. Not taken: unreachable: a head without a mark exists only on a source that reads none, where its parent is a daemon.
- 90 if (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 91 if (`attribute`): daemons-tests-and-pool · marks-of-no-daemon
- 91 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 92 binary-expr (`attribute`): marks-of-no-daemon · —. Not taken: unreachable: every head has a `descendants` entry.
- 94 if (`attribute`): marks-of-no-daemon · marks-of-no-daemon
- 103 binary-expr (`attribute`): daemons-tests-and-pool · daemons-tests-and-pool
- 104 cond-expr (`attribute`): without-marks · daemons-tests-and-pool
- 105 cond-expr (`attribute`): without-marks · daemons-tests-and-pool
- 106 cond-expr (`attribute`): without-marks · daemons-tests-and-pool
- 107 binary-expr (`attribute`): daemons-tests-and-pool · —. Not taken: unreachable: as line 92.
- 110 cond-expr (`attribute`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 125 if (`runnerHosts`): without-marks · daemons-tests-and-pool
- 127 if (`runnerHosts`): daemons-tests-and-pool · daemons-tests-and-pool
- 127 binary-expr (`runnerHosts`): daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool
- 129 cond-expr (`runnerHosts`): marks-of-no-daemon · daemons-tests-and-pool
- 130 if (`runnerHosts`): daemons-tests-and-pool · daemons-tests-and-pool
- 142 if (`hostOf`): data lines · data lines
- 142 binary-expr (`hostOf`): data lines · data lines
- 142 binary-expr (`hostOf`): data lines · —. Not taken: unreachable: `at > 0`, so `args[0]` exists.
- 144 cond-expr (`hostOf`): data lines · data lines
- 144 binary-expr (`hostOf`): data lines · data lines
- 146 binary-expr (`hostOf`): data lines · data lines
- 147 if (`hostOf`): data lines · data lines
- 147 binary-expr (`hostOf`): data lines · data lines
- 147 binary-expr (`hostOf`): data lines · data lines
- 148 binary-expr (`hostOf`): data lines · data lines
- 148 binary-expr (`hostOf`): data lines · data lines
- 158 binary-expr (`nearest`): daemons-tests-and-pool · daemons-tests-and-pool
- 159 if (`nearest`): daemons-tests-and-pool · daemons-tests-and-pool
- 161 if (`nearest`): daemons-tests-and-pool · daemons-tests-and-pool
- 161 binary-expr (`nearest`): daemons-tests-and-pool · daemons-tests-and-pool
- 183 if (`runOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 184 cond-expr (`runOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 186 if (`runOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 186 cond-expr (`runOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 186 binary-expr (`runOf`): daemons-tests-and-pool · —. Not taken: unreachable: a tier's `runId` is its run's `id`, always text.
- 188 cond-expr (`runOf`): lane-unknown · daemons-tests-and-pool
- 188 binary-expr (`runOf`): daemons-tests-and-pool · lane-unknown
- 194 if (`runnerOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 195 if (`runnerOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 195 binary-expr (`runnerOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 196 if (`runnerOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 201 binary-expr (`isPytest`): daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool
- 212 if (`filesOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 214 if (`filesOf`): daemons-tests-and-pool · daemons-tests-and-pool

## `ps/host.ts`

- 29 cond-expr (`hostTotals`): measure host-unread-and-orphans · measure cpu-moves-between-samples
- 29 binary-expr (`hostTotals`): measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 39 cond-expr (`hostTotals`): measure host-unread-and-orphans · measure cpu-moves-between-samples
- 39 binary-expr (`hostTotals`): measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 54 binary-expr (`cpuShare`): measure cpu-moves-between-samples · measure host-unread-and-orphans
- 55 binary-expr (`cpuShare`): measure cpu-moves-between-samples · measure host-unread-and-orphans
- 56 if (`cpuShare`): measure host-unread-and-orphans · measure cpu-moves-between-samples
- 56 binary-expr (`cpuShare`): measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 58 cond-expr (`cpuShare`): measure reapers-unknown · measure cpu-moves-between-samples
- 63 if (`memoryShare`): measure host-unread-and-orphans · measure cpu-moves-between-samples
- 63 binary-expr (`memoryShare`): measure cpu-moves-between-samples · measure cpu-moves-between-samples · measure cpu-moves-between-samples
- 65 cond-expr (`memoryShare`): measure no-window · measure cpu-moves-between-samples
- 82 default-arg (`readPool`): daemons-tests-and-pool
- 83 default-arg (`readPool`): daemons-tests-and-pool
- 88 binary-expr (`readPool`): daemons-tests-and-pool · first-locks-reading-lost
- 94 cond-expr (`readPool`): without-locks-permits · daemons-tests-and-pool
- 95 if (`readPool`): daemons-tests-and-pool · daemons-tests-and-pool
- 98 if (`readPool`): daemons-tests-and-pool · daemons-tests-and-pool
- 98 binary-expr (`readPool`): daemons-tests-and-pool · daemons-tests-and-pool
- 102 if (`readPool`): first-locks-reading-lost · daemons-tests-and-pool
- 111 if (`holdersOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 111 binary-expr (`holdersOf`): daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool
- 112 binary-expr (`holdersOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 145 if (`permitFiles`): daemons-tests-and-pool · daemons-tests-and-pool
- 151 if (`permitFiles`): daemons-tests-and-pool · daemons-tests-and-pool

## `ps/reads.ts`

- 46 cond-expr (`poolDirs`): without-locks-permits · daemons-tests-and-pool

## `ps/discover.ts`

- 44 default-arg (`discover`): daemons-tests-and-pool
- 46 if (`discover`): first-locks-reading-lost · daemons-tests-and-pool
- 53 if (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 55 if (`discover`): daemons-of-another-user · daemons-tests-and-pool. `places.uid` is injected: that case reads the busy host with the run's uid plus one (`"other"` in the line), the fixture unchanged (review wave-3b N2).
- 55 binary-expr (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 57 cond-expr (`discover`): marks-of-no-daemon · daemons-tests-and-pool
- 58 cond-expr (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 58 binary-expr (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 59 if (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 60 if (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 60 binary-expr (`discover`): daemons-tests-and-pool · daemons-tests-and-pool
- 62 if (`discover`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 64 cond-expr (`discover`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 72 cond-expr (`discover`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 91 binary-expr (`lockedAgain`): daemons-tests-and-pool · daemons-tests-and-pool
- 92 if (`lockedAgain`): without-locks · daemons-tests-and-pool
- 92 binary-expr (`lockedAgain`): daemons-tests-and-pool · first-locks-reading-lost
- 93 if (`lockedAgain`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 93 binary-expr (`lockedAgain`): daemons-tests-and-pool · daemons-tests-and-pool
- 96 binary-expr (`lockedAgain`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 98 cond-expr (`lockedAgain`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 98 cond-expr (`lockedAgain`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 98 binary-expr (`lockedAgain`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 99 cond-expr (`lockedAgain`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 102 cond-expr (`lockedAgain`): second-reading-and-edges · first-locks-reading-lost
- 104 if (`lockedAgain`): waiting-starting-and-fallbacks · first-locks-reading-lost
- 105 cond-expr (`lockedAgain`): first-locks-reading-lost · second-locks-reading-lost
- 124 cond-expr (`ownStartOn`): without-marks · daemons-tests-and-pool
- 136 if (`phaseOn`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 137 if (`phaseOn`): daemons-tests-and-pool · daemons-tests-and-pool
- 140 if (`phaseOn`): first-locks-reading-lost · daemons-tests-and-pool
- 141 binary-expr (`phaseOn`): first-locks-reading-lost · first-locks-reading-lost
- 142 cond-expr (`phaseOn`): first-locks-reading-lost · locks-cases
- 142 binary-expr (`phaseOn`): first-locks-reading-lost · first-locks-reading-lost
- 146 if (`phaseOn`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 148 if (`phaseOn`): without-marks · daemons-tests-and-pool
- 149 if (`phaseOn`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 150 cond-expr (`phaseOn`): daemon-variants · daemons-tests-and-pool
- 166 binary-expr (`daemonVerbAt`): daemons-tests-and-pool · —. Not taken: unreachable: `k >= 1` inside `args`.
- 167 if (`daemonVerbAt`): daemons-tests-and-pool · daemons-tests-and-pool
- 167 binary-expr (`daemonVerbAt`): daemons-tests-and-pool · daemons-tests-and-pool
- 168 binary-expr (`daemonVerbAt`): daemons-tests-and-pool · daemons-tests-and-pool
- 168 binary-expr (`daemonVerbAt`): daemons-tests-and-pool · daemons-tests-and-pool
- 169 if (`daemonVerbAt`): daemons-tests-and-pool · daemons-tests-and-pool
- 169 binary-expr (`daemonVerbAt`): daemons-tests-and-pool · daemons-tests-and-pool
- 181 binary-expr (`found`): daemons-tests-and-pool · —. Not taken: unreachable: `at >= 1` inside `args`.
- 183 cond-expr (`found`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 183 binary-expr (`found`): daemons-tests-and-pool · daemons-tests-and-pool
- 185 binary-expr (`found`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 185 cond-expr (`found`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 186 binary-expr (`found`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 187 binary-expr (`found`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 194 binary-expr (`found`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 197 cond-expr (`found`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 209 if (`lockWaitOf`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 210 binary-expr (`lockWaitOf`): waiting-starting-and-fallbacks · daemon-variants
- 211 cond-expr (`lockWaitOf`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 222 binary-expr (`lockFd`): daemons-tests-and-pool · without-locks
- 224 if (`lockFd`): daemons-tests-and-pool · daemons-tests-and-pool
- 237 cond-expr (`lockOfRoot`): daemon-variants · waiting-starting-and-fallbacks
- 252 if (`holds`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 252 binary-expr (`holds`): daemons-tests-and-pool · daemons-tests-and-pool
- 254 binary-expr (`holds`): daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool
- 261 if (`installOf`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 262 default-arg (`installOf`): daemons-tests-and-pool
- 262 default-arg (`installOf`): daemons-tests-and-pool
- 262 default-arg (`installOf`): daemons-tests-and-pool
- 262 default-arg (`installOf`): daemons-tests-and-pool
- 266 if (`installOf`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 269 binary-expr (`installOf`): waiting-starting-and-fallbacks · daemon-variants
- 274 binary-expr (`installOf`): waiting-starting-and-fallbacks · waiting-starting-and-fallbacks
- 288 if (`antigravityInstalled`): data lines · data lines
- 292 cond-expr (`antigravityInstalled`): data lines · data lines
- 292 binary-expr (`antigravityInstalled`): data lines · data lines
- 313 if (`socketFiles`): without-locks-permits · daemons-tests-and-pool
- 316 if (`socketFiles`): daemons-tests-and-pool · daemons-tests-and-pool
- 330 cond-expr (`socketFiles`): first-locks-reading-lost · daemons-tests-and-pool
- 339 binary-expr (`holderOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 339 binary-expr (`holderOf`): daemons-tests-and-pool · daemons-tests-and-pool · first-locks-reading-lost

## `ps/store-processes.ts`

- 26 if (`storeProcessOf`): data lines · data lines
- 26 binary-expr (`storeProcessOf`): data lines · data lines
- 26 binary-expr (`storeProcessOf`): data lines · —. Not taken: unreachable: `at >= 1` inside `args`.
- 30 cond-expr (`storeProcessOf`): data lines · data lines
- 30 binary-expr (`storeProcessOf`): data lines · data lines
- 31 binary-expr (`storeProcessOf`): data lines · data lines
- 37 if (`storeProcessLines`): data lines · data lines
- 41 binary-expr (`storeProcessLines`): data lines · data lines

## `ps/work.ts`

- 45 if (`readWork`): daemons-tests-and-pool · daemons-tests-and-pool
- 57 binary-expr (`readWork`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 74 if (`readWork`): — · daemons-tests-and-pool. Not taken: a race: the store changed between its open and its close; Rust's `ReadOnlyStore::changed` is `squeal-store`'s, tested in its `tests/read_only.rs`.
- 74 binary-expr (`readWork`): daemons-tests-and-pool · daemons-tests-and-pool
- 89 if (`byStore`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 89 binary-expr (`byStore`): daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool
- 90 binary-expr (`byStore`): daemons-tests-and-pool · daemons-tests-and-pool
- 120 binary-expr (`openReadOnly`): daemons-tests-and-pool · unreadable-stores
- 121 if (`openReadOnly`): unreadable-stores · daemons-tests-and-pool
- 121 binary-expr (`openReadOnly`): daemons-tests-and-pool · daemons-tests-and-pool
- 121 binary-expr (`openReadOnly`): daemons-tests-and-pool · daemons-tests-and-pool
- 123 cond-expr (`openReadOnly`): — · daemons-tests-and-pool. Not taken: a store with both `-wal` and `-shm` (a live daemon's): `squeal-store/tests/read_only.rs` (`a_store_with_a_wal_reads_its_commits`); a golden copy would carry the whole database as hex.
- 126 if (`openReadOnly`): daemons-tests-and-pool · daemons-tests-and-pool
- 126 cond-expr (`openReadOnly`): — · daemons-tests-and-pool. Not taken: as line 123.
- 140 binary-expr (`changed`): daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool · daemons-tests-and-pool
- 156 if (`openRuns`): daemons-tests-and-pool · daemons-tests-and-pool
- 178 if (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 180 if (`readOne`): daemons-tests-and-pool · unreadable-stores
- 187 cond-expr (`readOne`): daemon-variants · daemons-tests-and-pool
- 188 cond-expr (`readOne`): daemon-variants · daemons-tests-and-pool
- 192 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 193 if (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 199 cond-expr (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 199 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 202 cond-expr (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 202 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 210 if (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 212 binary-expr (`readOne`): daemons-tests-and-pool · unreadable-stores
- 214 cond-expr (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 214 binary-expr (`readOne`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 219 cond-expr (`readOne`): daemons-tests-and-pool · daemon-variants
- 221 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 222 cond-expr (`readOne`): lane-unknown · daemons-tests-and-pool
- 222 cond-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 225 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 225 cond-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 245 cond-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 246 if (`readOne`): unreadable-stores · daemons-tests-and-pool
- 247 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 259 cond-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 267 cond-expr (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 267 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 269 cond-expr (`readOne`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 270 if (`readOne`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 270 binary-expr (`readOne`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 273 cond-expr (`readOne`): unreadable-stores · waiting-starting-and-fallbacks
- 278 binary-expr (`readOne`): daemons-tests-and-pool · daemon-variants
- 278 cond-expr (`readOne`): daemon-variants · —. Not taken: a coverage artifact: `daemon-variants` reads daemon 802 with no row and no root (its `settings` unknown names it).
- 279 if (`readOne`): daemon-variants · daemons-tests-and-pool
- 284 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 285 binary-expr (`readOne`): daemons-tests-and-pool · daemons-tests-and-pool
- 290 cond-expr (`readOne`): unreadable-stores · daemons-tests-and-pool
- 313 if (`recordOf`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 320 cond-expr (`recordOf`): unreadable-stores · daemons-tests-and-pool
- 337 if (`slowOf`): unreadable-stores · daemons-tests-and-pool
- 338 if (`slowOf`): daemon-variants · daemons-tests-and-pool
- 341 cond-expr (`slowOf`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 341 binary-expr (`slowOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 347 cond-expr (`slotsOf`): daemons-tests-and-pool · daemon-variants
- 348 cond-expr (`text`): daemons-tests-and-pool · unreadable-stores
- 351 cond-expr (`finiteNumber`): daemons-tests-and-pool · unreadable-stores
- 351 binary-expr (`finiteNumber`): daemons-tests-and-pool · daemons-tests-and-pool
- 356 cond-expr (`statIn`): daemons-tests-and-pool · daemons-tests-and-pool
- 361 cond-expr (`settingsOf`): daemon-variants · daemons-tests-and-pool
- 367 binary-expr (`settingsOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 372 binary-expr (`get`): daemons-tests-and-pool · waiting-starting-and-fallbacks
- 381 if (`testFiles`): unreadable-stores · daemons-tests-and-pool
- 396 if (`num`): daemons-tests-and-pool · unreadable-stores
- 401 if (`str`): daemons-tests-and-pool · —. Not taken: unreachable: the tables are `STRICT`, so a text column holds text.
- 408 cond-expr (`orNull`): daemons-tests-and-pool · daemons-tests-and-pool
- 413 cond-expr (`message`): daemons-tests-and-pool · —. Not taken: unreachable: `node:sqlite` throws `Error`s.

## `ps/held-commands.ts`

- 57 if (`readHeldCommands`): unreadable-stores · daemons-tests-and-pool
- 64 if (`readHeldCommands`): held-commands · held-commands
- 66 binary-expr (`readHeldCommands`): held-commands · held-commands
- 70 binary-expr (`readHeldCommands`): held-commands · held-commands
- 71 binary-expr (`readHeldCommands`): held-commands · held-commands
- 72 binary-expr (`readHeldCommands`): held-commands · held-commands
- 73 binary-expr (`readHeldCommands`): held-commands · held-commands
- 81 binary-expr (`readHeldCommands`): held-commands · held-commands
- 89 cond-expr (`aliveIn`): — · held-commands. Not taken: unreachable: `livePids` drops a `null` process before it asks.
- 98 if (`livePids`): held-commands · held-commands
- 101 if (`livePids`): held-commands · held-commands
- 101 binary-expr (`livePids`): held-commands · held-commands
- 114 if (`addMark`): held-commands · held-commands
- 121 binary-expr (`addMark`): held-commands · held-commands
- 123 binary-expr (`addMark`): held-commands · held-commands
- 132 cond-expr (`addMark`): held-commands · held-commands
- 138 if (`byRoot`): held-commands · held-commands
- 138 binary-expr (`byRoot`): held-commands · held-commands
- 153 if (`withPermits`): daemons-tests-and-pool · held-commands
- 156 binary-expr (`withPermits`): held-commands · held-commands
- 157 if (`withPermits`): held-commands · held-commands
- 157 binary-expr (`withPermits`): held-commands · held-commands · held-commands
- 158 binary-expr (`withPermits`): held-commands · held-commands
- 164 cond-expr (`withPermits`): held-commands · held-commands
- 165 binary-expr (`withPermits`): held-commands · held-commands
- 165 cond-expr (`withPermits`): held-commands · held-commands
- 170 cond-expr (`withPermits`): held-commands · held-commands
- 180 binary-expr (`pidOf`): held-commands · held-commands · held-commands
- 186 if (`commonDirsOf`): store-without-tables · daemons-tests-and-pool
- 201 if (`readStore`): daemons-tests-and-pool · daemons-tests-and-pool
- 203 if (`readStore`): unreadable-stores · daemons-tests-and-pool
- 211 cond-expr (`readStore`): store-without-tables · —. Not taken: unreachable: `node:sqlite` throws `Error`s.
- 215 if (`readStore`): — · daemons-tests-and-pool. Not taken: a race, as `work.ts` line 74.
- 215 binary-expr (`readStore`): daemons-tests-and-pool · daemons-tests-and-pool
- 223 if (`rootsOf`): daemons-tests-and-pool · —. Not taken: unreachable: `STRICT` tables.
- 223 binary-expr (`rootsOf`): daemons-tests-and-pool · daemons-tests-and-pool
- 234 if (`entriesOf`): — · held-commands. Not taken: unreachable: `STRICT` tables.
- 234 binary-expr (`entriesOf`): held-commands · held-commands
- 248 cond-expr (`metaOnly`): held-commands · —. Not taken: unreachable: `readCommandHolds` asks for that one key.
- 258 if (`execMarks`): held-commands · held-commands
- 258 binary-expr (`execMarks`): held-commands · held-commands
- 275 cond-expr (`heldShape`): held-commands · held-commands
- 275 binary-expr (`heldShape`): held-commands · held-commands
- 277 cond-expr (`heldShape`): held-commands · held-commands
- 284 binary-expr (`heldShape`): held-commands · held-commands
- 286 binary-expr (`heldShape`): held-commands · held-commands
- 287 binary-expr (`heldShape`): held-commands · held-commands
- 288 binary-expr (`heldShape`): held-commands · held-commands
- 291 cond-expr (`heldShape`): held-commands · held-commands

## `ps/locks.ts`

- 49 cond-expr (`readLocks`): daemons-tests-and-pool · daemons-tests-and-pool
- 52 cond-expr (`readLocks`): waiting-starting-and-fallbacks · daemons-tests-and-pool
- 54 cond-expr (`readLocks`): daemons-tests-and-pool · store-without-tables
- 73 binary-expr (`lockedFile`): daemons-tests-and-pool · without-locks-permits
- 78 if (`renderLocks`): locks-cases · daemons-tests-and-pool
- 83 cond-expr (`renderLocks`): store-without-tables · daemons-tests-and-pool
- 87 if (`renderLocks`): daemons-tests-and-pool · without-locks-permits
- 87 binary-expr (`renderLocks`): daemons-tests-and-pool · daemons-tests-and-pool
- 98 if (`fileLines`): daemons-tests-and-pool · daemons-tests-and-pool
- 99 if (`fileLines`): without-locks-permits · daemons-tests-and-pool
- 100 if (`fileLines`): daemons-tests-and-pool · locks-cases
- 102 cond-expr (`fileLines`): locks-cases · locks-cases
- 104 if (`fileLines`): locks-cases · locks-cases
- 105 cond-expr (`fileLines`): locks-cases · locks-cases

## `ps/containers.ts`

- 33 default-arg (`listManagedContainers`): containers
- 34 default-arg (`listManagedContainers`): containers
- 43 cond-expr (`psContainer`): containers · containers
- 52 binary-expr (`psContainer`): containers · containers · containers
- 58 if (`containerBlock`): containers · containers
- 62 cond-expr (`containerBlock`): containers · containers
- 64 cond-expr (`containerBlock`): containers · containers
- 75 cond-expr (`dockerPs`): — · —. Not taken: the production `docker` runner (`execFile`); the golden injects the runner, as `psCommand` does (Wave 3c).

## `ps/checkouts.ts`

- 21 binary-expr (`readCheckouts`): checkouts · checkouts
- 24 if (`readCheckouts`): checkouts · checkouts
- 26 binary-expr (`readCheckouts`): checkouts · checkouts · checkouts
- 32 binary-expr (`shapeOf`): checkouts · checkouts
- 36 binary-expr (`shapeOf`): checkouts · checkouts
- 37 binary-expr (`shapeOf`): checkouts · checkouts
- 38 cond-expr (`shapeOf`): checkouts · checkouts
- 39 binary-expr (`shapeOf`): checkouts · checkouts
- 40 cond-expr (`shapeOf`): checkouts · checkouts
- 44 cond-expr (`shapeOf`): checkouts · checkouts
- 56 if (`deadFlag`): checkouts · checkouts
- 58 if (`deadFlag`): checkouts · checkouts
- 60 cond-expr (`deadFlag`): checkouts · checkouts

## `checkout/commit-identity.ts`

- 65 binary-expr (`isCheckoutLocation`): checkouts · checkouts
- 71 if (`isSqueals`): checkouts · checkouts
- 73 if (`isSqueals`): checkouts · checkouts
- 74 cond-expr (`isSqueals`): checkouts · checkouts
- 75 if (`isSqueals`): checkouts · checkouts
- 77 if (`isSqueals`): checkouts · checkouts
- 77 cond-expr (`isSqueals`): checkouts · checkouts

## `checkout/marker.ts`

- 76 if (`readMarker`): checkouts · checkouts
- 76 binary-expr (`readMarker`): checkouts · checkouts · checkouts
- 78 if (`readMarker`): checkouts · checkouts
- 79 if (`readMarker`): checkouts · checkouts
- 79 binary-expr (`readMarker`): checkouts · checkouts
- 80 if (`readMarker`): checkouts · checkouts
- 87 cond-expr (`readMarker`): checkouts · checkouts
- 87 binary-expr (`readMarker`): checkouts · checkouts
- 88 cond-expr (`readMarker`): checkouts · checkouts
- 89 cond-expr (`readMarker`): checkouts · checkouts
- 89 binary-expr (`readMarker`): checkouts · checkouts
- 90 cond-expr (`readMarker`): checkouts · checkouts
- 104 cond-expr (`leaseOf`): checkouts · checkouts
- 105 cond-expr (`leaseOf`): checkouts · checkouts
- 114 binary-expr (`ownerOf`): checkouts · checkouts
- 119 cond-expr (`ownerState`): checkouts · checkouts
- 119 cond-expr (`ownerState`): checkouts · checkouts

## `daemon/lease-process.ts`

`pidNamespace()` reads `/proc/self/ns/pid`; while a checkouts case runs, `host-proc.ts` serves the case's `pidNamespace` instead, and any other read of the host's `/proc` fails generation (review wave-3b B5).

- 32 if (`leaseProcessAlive`): checkouts · checkouts
- 32 binary-expr (`leaseProcessAlive`): checkouts · checkouts
- 48 cond-expr (`leaseProcessAlive`): checkouts · checkouts
- 48 cond-expr (`leaseProcessAlive`): checkouts · checkouts

## `capacity/marks.ts`

- 132 if (`readMarks`): daemons-tests-and-pool · held-commands
- 132 binary-expr (`readMarks`): daemons-tests-and-pool · held-commands · held-commands
- 135 if (`readMarks`): held-commands · held-commands
- 135 binary-expr (`readMarks`): held-commands · held-commands
- 137 if (`readMarks`): held-commands · held-commands
- 137 binary-expr (`readMarks`): held-commands · held-commands
- 147 if (`parseMark`): held-commands · held-commands
- 147 binary-expr (`parseMark`): held-commands · held-commands
- 150 if (`parseMark`): held-commands · held-commands
- 150 binary-expr (`parseMark`): held-commands · held-commands · held-commands
- 151 if (`parseMark`): held-commands · held-commands
- 151 binary-expr (`parseMark`): held-commands · held-commands
- 157 cond-expr (`parseMark`): — · held-commands. Not taken: a field `ps` does not read; Rust does not parse it.
- 158 cond-expr (`parseMark`): — · held-commands. Not taken: as line 157.
- 158 binary-expr (`parseMark`): held-commands · —. Not taken: as line 157.
- 159 cond-expr (`parseMark`): — · held-commands. Not taken: as line 157.
- 159 binary-expr (`parseMark`): held-commands · — · —. Not taken: as line 157.
- 160 cond-expr (`parseMark`): — · held-commands. Not taken: as line 157.
- 163 if (`parseMark`): held-commands · held-commands
- 163 binary-expr (`parseMark`): held-commands · held-commands
- 165 if (`parseMark`): — · —. Not taken: the `project` part, which `ps` does not read; Rust does not parse it.
- 165 binary-expr (`parseMark`): — · —. Not taken: the `project` part, which `ps` does not read; Rust does not parse it.
- 172 if (`execInfoOf`): held-commands · held-commands
- 172 binary-expr (`execInfoOf`): held-commands · held-commands · held-commands
- 173 if (`execInfoOf`): held-commands · held-commands
- 173 binary-expr (`execInfoOf`): held-commands · held-commands
- 173 binary-expr (`execInfoOf`): held-commands · held-commands
- 178 binary-expr (`isCount`): held-commands · held-commands · held-commands

## `scheduler/hold-rows.ts`

- 101 if (`parseCommandHolds`): — · held-commands. Not taken: unreachable from `ps`: its one-row store returns the row it was made with.
- 104 if (`parseCommandHolds`): held-commands · held-commands
- 104 binary-expr (`parseCommandHolds`): held-commands · held-commands · held-commands
- 275 if (`placedAsRead`): held-commands · held-commands
- 275 binary-expr (`placedAsRead`): held-commands · held-commands
- 276 if (`placedAsRead`): held-commands · held-commands
- 276 binary-expr (`placedAsRead`): held-commands · held-commands
- 281 if (`isCommandHold`): held-commands · held-commands
- 284 binary-expr (`isCommandHold`): held-commands · held-commands · held-commands · held-commands · held-commands · held-commands · held-commands · held-commands

## `store/lock-holders.ts`

- 59 if (`holdersFrom`): daemons-tests-and-pool · locks-cases
- 59 cond-expr (`holdersFrom`): without-locks-permits · daemons-tests-and-pool
- 61 if (`holdersFrom`): locks-cases · locks-cases
- 63 binary-expr (`holdersFrom`): locks-cases · locks-cases
- 121 binary-expr (`onWriteLock`): locks-cases · locks-cases · locks-cases · locks-cases · locks-cases · locks-cases · locks-cases · locks-cases
- 129 cond-expr (`onWriteLock`): locks-cases · locks-cases
- 158 cond-expr (`shortCommand`): locks-cases · locks-cases
- 158 binary-expr (`shortCommand`): locks-cases · locks-cases · locks-cases
- 161 if (`shortCommand`): locks-cases · locks-cases
- 162 cond-expr (`shortCommand`): locks-cases · locks-cases
- 172 cond-expr (`describeHolders`): — · locks-cases. Not taken: unreachable from `ps`: `renderLocks` calls it with one holder that is not waiting.

## `runner-host/container/docker.ts`

- 107 binary-expr (`guarded`): containers · —. Not taken: `ps` passes its own constant arguments, so `guarded` takes one path.
- 108 if (`guarded`): — · containers. Not taken: as line 107.
- 108 binary-expr (`guarded`): containers · containers · containers
- 111 if (`guarded`): — · containers. Not taken: as line 107.
- 111 binary-expr (`guarded`): containers · —. Not taken: as line 107.
- 114 if (`guarded`): — · containers. Not taken: as line 107.
- 114 binary-expr (`guarded`): containers · —. Not taken: as line 107.
- 118 if (`guarded`): — · containers. Not taken: as line 107.
- 120 if (`guarded`): — · —. Not taken: as line 107.
- 120 binary-expr (`guarded`): — · —. Not taken: as line 107.
- 197 cond-expr (`psArgs`): containers · —. Not taken: `ps` asks with no filter.
- 215 default-arg (`parsePs`): containers
- 215 default-arg (`parsePs`): containers
- 215 default-arg (`parsePs`): containers
- 215 default-arg (`parsePs`): containers
- 215 default-arg (`parsePs`): containers
- 215 default-arg (`parsePs`): containers
- 215 default-arg (`parsePs`): containers

## `runner-host/container/manager.ts`

- 343 if (`pidAlive`): containers · containers
- 343 binary-expr (`pidAlive`): containers · containers

## `checkout/location.ts`

- 32 if (`cacheHome`): checkouts · checkouts
- 32 binary-expr (`cacheHome`): checkouts · checkouts · checkouts
- 33 cond-expr (`cacheHome`): checkouts · —. Not taken: `HOME` unset or empty falls to `os.homedir()`, the real home, which the golden must not read; Rust takes it injected.
- 33 binary-expr (`cacheHome`): checkouts · checkouts
- 34 cond-expr (`cacheHome`): — · checkouts. Not taken in TypeScript: the golden is generated on Linux. The home's cache is written `home/$CACHE` in the line, `.cache` on Linux and `Library/Caches` on macOS for the generator and the Rust replay alike, so CI's macOS job runs Rust's `cfg(target_os = "macos")` arm over the same cases (review wave-3b B4).

## `checkout/sweep.ts`

`readdirSync` gives names in byte order (libuv's `scandir`), and `listCheckouts`' stable `localeCompare` sort keeps it among folders that collate equal: `canonically-equivalent-folders` and `ignorable-variation-folders` pin it, the replay comparing by each case's recorded `collation` (review wave-3b B3). A file system that folds canonically equivalent names (macOS's) skips the first.

- 48 cond-expr (`listCheckouts`): checkouts · checkouts
- 118 if (`entriesOf`): checkouts · checkouts
- 118 binary-expr (`entriesOf`): checkouts · checkouts

## `text.ts`

- 61 cond-expr (`shellWord`): checkouts · checkouts


## Row 032-23: the snapshot, the flags and `psCommand`

Each branch of `src/cli/ps.ts`, the snapshot and flag files (`snapshot.ts`, `snapshot-shape.ts`, `snapshot-unknown.ts`, `flags.ts`, `flags-files.ts`, `flags-processes.ts`) and the helpers they call that this row ported (`render-units.ts`, `daemon/version.ts`, `daemon/codex-runtime-version.ts`, the Codex adapter's `store.ts`, `manifest.ts` and `layout.ts`, `runner-host/remote/machines-store.ts`), with a `ps-snapshot.jsonl` case per arm. Each of the 57 cases was run alone under V8 coverage (`vitest --coverage.provider=v8`, json reporter); an arm names the first case, in the golden's order, that takes it. Of 470 branches' arms, 209 are taken by no case; each says why. Lines are the TypeScript's at this row's base (no file under `src/` changed). Files whose every function `ps` calls is listed in full; functions of those files that `ps` does not call show as such. `render-units.ts`' untaken arms are the text form's (`count`, `bytes`, `age`, ...); `sentenceDuration`, `dateOf` and `NO_BOOT` are taken.

### `cli/ps.ts`

- 70 default-arg: unknown-option
- 73 if (`psCommand`): unknown-option · win32-not-covered
- 77 binary-expr (`psCommand`): win32-not-covered · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 78 binary-expr: unknown-option · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it; the first arm of the inner `??`: `win32-not-covered` only names no source
- 78 binary-expr: NONE · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it; the first arm of the inner `??`: `win32-not-covered` only names no source
- 79 if (`psCommand`): win32-not-covered · unknown-option
- 83 binary-expr (`psCommand`): repo-outside-repository · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 85 if (`psCommand`): repo-outside-repository · unknown-option
- 85 binary-expr (`psCommand`): unknown-option · repo-outside-repository
- 89 if (`psCommand`): locks-on-darwin · no-snapshot
- 94 binary-expr (`psCommand`): no-snapshot · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 95 binary-expr (`psCommand`): unknown-option · no-snapshot
- 99 binary-expr (`psCommand`): unknown-option · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 100 binary-expr: unknown-option · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 106 cond-expr (`psCommand`): no-snapshot · NONE — none: a throw that is no `Error`: no source or reader throws one
- 110 cond-expr (`psCommand`): snapshot-of-lock-host · NONE — none: the text form (`render`, `renderLocks` is row 032-20's): out of this row's scope
- 111 cond-expr (`psCommand`): snapshot-of-lock-host · busy-json
- 117 if (`parseArgs`): unknown-option · locks-with-full
- 118 if (`parseArgs`): locks-with-full · win32-not-covered
- 118 binary-expr (`parseArgs`): locks-with-full · locks-with-full
- 139 if (`locksCommand`): locks-on-darwin · locks-json
- 145 binary-expr (`locksCommand`): locks-json · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 149 binary-expr (`locksCommand`): locks-on-darwin · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 152 cond-expr (`locksCommand`): locks-json · NONE — none: the text form (`render`, `renderLocks` is row 032-20's): out of this row's scope
- 156 cond-expr (`locksCommand`): locks-table-fails · NONE — none: a throw that is no `Error`: no source or reader throws one
- 166 cond-expr (`commonDirOf`): repo-outside-repository · locks-on-darwin
- 180 binary-expr (`placesOf`): locks-json · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 181 cond-expr (`placesOf`): locks-json · NONE — none: `homedir()`, the real home: no case empties `HOME` (Rust: `getpwuid_r`, `squeal-cli` unit test)
- 181 binary-expr (`placesOf`): locks-json · locks-json
- 183 cond-expr (`placesOf`): locks-json · processes-and-files-no-runtime-dir
- 183 binary-expr (`placesOf`): locks-json · locks-json · locks-json
- 184 binary-expr (`placesOf`): locks-json · NONE — none: an injected default (`??` of `process.*`, `Date.now`, `sleep`, `homedir`, `/tmp`): every case injects it; Rust takes it as a parameter and `squeal-cli/src/ps.rs` wires it
- 194 binary-expr (`containerLister`): no-snapshot · no-snapshot
- 194 cond-expr (`containerLister`): NONE · no-snapshot — none: the real Docker lister without injected options: production only (`squeal-cli/src/ps.rs`, `exec_file`; its bounds are `squeal-cli/tests/ps.rs`'s fixture `docker` cases)
- 195 cond-expr (`containerLister`): no-snapshot · containers-listed

### `daemon/codex-runtime-version.ts`

- 17 if (`codexRuntimeVersion`): flags-install-and-older · busy-json
- 20 binary-expr (`codexRuntimeVersion`): busy-json · codex-runtimes · codex-runtimes
- 22 if (`codexRuntimeVersion`): busy-json · flags-install-and-older
- 27 if (`codexRuntimeVersion`): codex-runtimes · codex-runtimes
- 27 binary-expr (`codexRuntimeVersion`): codex-runtimes · codex-runtimes
- 28 cond-expr (`codexRuntimeVersion`): codex-runtimes · codex-runtimes
- 28 binary-expr (`codexRuntimeVersion`): codex-runtimes · codex-runtimes · codex-runtimes
- 32 cond-expr (`codexRuntimeVersion`): codex-runtimes · codex-runtimes

### `daemon/version.ts`

- 27 if (`squealVersion`): NONE · NONE — none: a function `ps` does not call
- 28 binary-expr (`squealVersion`): NONE · NONE — none: a function `ps` does not call
- 40 if (`manifestVersion`): NONE · NONE — none: a function `ps` does not call
- 42 if (`manifestVersion`): NONE · NONE — none: a function `ps` does not call
- 50 if (`readVersion`): NONE · NONE — none: a function `ps` does not call
- 50 binary-expr (`readVersion`): NONE · NONE — none: a function `ps` does not call
- 52 cond-expr (`readVersion`): NONE · NONE — none: a function `ps` does not call
- 52 binary-expr (`readVersion`): NONE · NONE — none: a function `ps` does not call
- 67 if (`isNewerVersion`): claude-installs · busy-json
- 67 binary-expr (`isNewerVersion`): busy-json · busy-json
- 69 if (`isNewerVersion`): flags-install-and-older · busy-json
- 69 binary-expr (`isNewerVersion`): flags-install-and-older · NONE — none: `?? 0`: both versions compared always have three parts
- 69 binary-expr (`isNewerVersion`): flags-install-and-older · NONE — none: `?? 0`: both versions compared always have three parts
- 76 cond-expr (`versionParts`): flags-install-and-older · busy-json
- 104 cond-expr (`claudeInstalls`): busy-json · claude-installs
- 104 binary-expr (`claudeInstalls`): busy-json · busy-json
- 105 cond-expr: busy-json · busy-json
- 106 cond-expr: busy-json · flags-install-and-older
- 125 if (`claudeLoaded`): claude-installs · busy-json
- 125 binary-expr (`claudeLoaded`): busy-json · busy-json
- 126 if (`claudeLoaded`): busy-json · claude-installs
- 126 binary-expr (`claudeLoaded`): busy-json · claude-installs · claude-installs · claude-installs
- 148 if (`codexNewest`): busy-json · flags-install-and-older
- 148 binary-expr (`codexNewest`): busy-json · busy-json · flags-install-and-older

### `ps/flags-files.ts`

- 42 if (`staleSockets`): busy-json · busy-json
- 43 if (`staleSockets`): busy-other-user · busy-json
- 65 if (`stalePoolMarks`): busy-json · processes-and-files-full
- 68 if (`stalePoolMarks`): processes-and-files-full · processes-and-files-full
- 68 binary-expr (`stalePoolMarks`): processes-and-files-full · processes-and-files-full · processes-and-files-full
- 90 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 98 if (`unflagged`): snapshot-of-lock-host · busy-json
- 99 if (`unflagged`): busy-json · processes-and-files-full
- 105 if (`unflagged`): busy-json · busy-json
- 105 binary-expr (`unflagged`): busy-json · busy-json
- 118 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 119 cond-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 130 if (`sessionDirs`): snapshot-of-lock-host · processes-and-files-no-runtime-dir

### `ps/flags-processes.ts`

- 39 if (`overdue`): without-marks · snapshot-of-lock-host
- 42 binary-expr (`overdue`): busy-json · overdue-store-lost-in-window
- 43 if (`overdue`): busy-json · busy-json
- 43 binary-expr (`overdue`): busy-json · busy-json
- 47 if (`overdue`): busy-json · crowded-no-boot-time
- 47 binary-expr (`overdue`): busy-json · busy-json
- 49 if (`overdue`): crowded-no-boot-time · crowded-with-boot-time
- 50 if (`overdue`): crowded-no-boot-time · crowded-with-boot-time
- 50 binary-expr (`overdue`): crowded-no-boot-time · crowded-with-boot-time
- 51 if (`overdue`): processes-and-files-full · crowded-with-boot-time
- 51 binary-expr (`overdue`): crowded-with-boot-time · processes-and-files-full
- 53 cond-expr (`overdue`): crowded-with-boot-time · processes-and-files-full
- 58 binary-expr (`overdue`): busy-json · crowded-with-boot-time
- 76 binary-expr (`orphans`): snapshot-of-lock-host · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 78 if: held-commands · busy-json
- 79 binary-expr: busy-json · busy-json
- 86 if (`orphans`): snapshot-of-lock-host · snapshot-of-lock-host
- 86 binary-expr (`orphans`): snapshot-of-lock-host · snapshot-of-lock-host · snapshot-of-lock-host
- 87 if: snapshot-of-lock-host · busy-json
- 87 binary-expr: snapshot-of-lock-host · busy-json
- 89 if (`orphans`): busy-json · processes-and-files-full
- 90 if (`orphans`): processes-and-files-full · processes-and-files-full
- 90 binary-expr (`orphans`): processes-and-files-full · processes-and-files-full
- 98 if (`orphans`): processes-and-files-full · processes-and-files-full
- 98 binary-expr (`orphans`): processes-and-files-full · processes-and-files-full
- 105 binary-expr: busy-json · busy-json
- 108 binary-expr: busy-json · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 109 cond-expr: NONE · busy-json — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 123 if (`orphanTestProcesses`): without-marks · snapshot-of-lock-host
- 126 if: snapshot-of-lock-host · snapshot-of-lock-host
- 126 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 135 if (`orphanTestProcesses`): window-sub-second · busy-other-user
- 147 if (`orphanTestProcesses`): processes-and-files-full · busy-other-user
- 147 binary-expr (`orphanTestProcesses`): busy-other-user · busy-other-user · busy-other-user
- 150 if (`orphanTestProcesses`): busy-other-user · busy-other-user
- 150 binary-expr (`orphanTestProcesses`): busy-other-user · busy-other-user
- 152 cond-expr (`orphanTestProcesses`): window-no-boot-time · busy-other-user

### `ps/flags.ts`

- 46 if: crowded-no-boot-time · snapshot-of-lock-host
- 51 if: crowded-without-locks · snapshot-of-lock-host
- 53 cond-expr: crowded-without-locks · second-locks-reading-missing
- 54 if: without-marks · snapshot-of-lock-host
- 60 cond-expr: window-no-boot-time · snapshot-of-lock-host
- 63 cond-expr: window-no-boot-time · snapshot-of-lock-host
- 71 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 75 if: flags-install-and-older · snapshot-of-lock-host
- 76 if: flags-install-and-older · snapshot-of-lock-host
- 100 if (`drainLeftMs`): NONE · flags-install-and-older — none: its only caller checks for a departure first
- 100 binary-expr (`drainLeftMs`): flags-install-and-older · flags-install-and-older
- 101 if (`drainLeftMs`): flags-life · flags-install-and-older
- 101 binary-expr (`drainLeftMs`): flags-install-and-older · flags-life
- 103 cond-expr (`drainLeftMs`): flags-install-and-older · flags-life
- 108 if (`ownDeparture`): snapshot-of-lock-host · flags-install-and-older
- 108 binary-expr (`ownDeparture`): snapshot-of-lock-host · snapshot-of-lock-host · snapshot-of-lock-host
- 109 cond-expr (`ownDeparture`): flags-install-and-older · flags-life
- 118 binary-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host · snapshot-of-lock-host
- 124 cond-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host
- 126 if (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host
- 129 if (`daemonFlags`): flags-install-and-older · snapshot-of-lock-host
- 132 if (`daemonFlags`): flags-install-and-older · snapshot-of-lock-host
- 135 cond-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host
- 135 binary-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host
- 138 binary-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host
- 139 if (`daemonFlags`): flags-install-and-older · snapshot-of-lock-host
- 140 if (`daemonFlags`): flags-install-and-older · snapshot-of-lock-host
- 142 if (`daemonFlags`): flags-install-and-older · flags-install-and-older
- 147 if (`daemonFlags`): crowded-no-boot-time · snapshot-of-lock-host
- 149 if (`daemonFlags`): crowded-no-boot-time · crowded-with-boot-time
- 150 if (`daemonFlags`): crowded-with-boot-time · flags-locks
- 158 if (`daemonFlags`): flags-life · snapshot-of-lock-host
- 159 if (`daemonFlags`): flags-life · snapshot-of-lock-host
- 164 binary-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host · busy-json
- 165 if (`daemonFlags`): crowded-no-boot-time · snapshot-of-lock-host
- 165 binary-expr (`daemonFlags`): snapshot-of-lock-host · busy-json · busy-json
- 166 if (`daemonFlags`): crowded-no-boot-time · crowded-with-boot-time
- 167 if (`daemonFlags`): crowded-with-boot-time · crowded-with-boot-time
- 174 binary-expr (`daemonFlags`): snapshot-of-lock-host · snapshot-of-lock-host
- 184 if (`rootGone`): flags-install-and-older · snapshot-of-lock-host
- 192 cond-expr (`rootGone`): flags-install-and-older · snapshot-of-lock-host
- 192 binary-expr (`rootGone`): snapshot-of-lock-host · busy-json
- 200 cond-expr (`bundleOf`): busy-json · snapshot-of-lock-host
- 215 if (`olderOf`): busy-json · snapshot-of-lock-host
- 217 if (`olderOf`): NONE · snapshot-of-lock-host — none: a known version always comes with plugins, a marketplace or Antigravity
- 220 if (`olderOf`): snapshot-of-lock-host · busy-json
- 227 if (`olderOf`): busy-json · flags-install-and-older
- 228 binary-expr (`olderOf`): flags-install-and-older · flags-install-and-older
- 229 binary-expr: flags-install-and-older · flags-install-and-older
- 232 if (`olderOf`): flags-install-and-older · snapshot-of-lock-host
- 233 if: flags-install-and-older · flags-install-and-older
- 233 binary-expr: flags-install-and-older · flags-install-and-older
- 249 if (`installedOf`): flags-install-and-older · snapshot-of-lock-host
- 252 if (`installedOf`): NONE · snapshot-of-lock-host — none: as 217
- 252 binary-expr (`installedOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 254 cond-expr (`installedOf`): snapshot-of-lock-host · busy-json
- 255 binary-expr (`installedOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 265 binary-expr (`hungOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 267 if (`hungOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 267 binary-expr (`hungOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 269 if (`hungOf`): snapshot-of-lock-host · flags-life
- 294 if (`lifeOf`): flags-install-and-older · snapshot-of-lock-host
- 297 if (`lifeOf`): flags-install-and-older · flags-life
- 299 binary-expr (`lifeOf`): flags-life · flags-life
- 300 if (`lifeOf`): flags-life · flags-install-and-older
- 300 binary-expr (`lifeOf`): flags-install-and-older · flags-life
- 304 if (`lifeOf`): flags-life · flags-life
- 304 binary-expr (`lifeOf`): flags-life · flags-life
- 308 if (`lifeOf`): flags-life · flags-life
- 308 binary-expr (`lifeOf`): flags-life · flags-life
- 315 cond-expr (`lifeOf`): snapshot-of-lock-host · busy-json
- 316 if (`lifeOf`): flags-life · snapshot-of-lock-host
- 323 if (`lifeOf`): snapshot-of-lock-host · busy-json
- 325 if (`lifeOf`): snapshot-of-lock-host · flags-life
- 330 if (`lifeOf`): busy-json · flags-life
- 331 cond-expr (`lifeOf`): flags-life · flags-life
- 342 binary-expr (`deadConsumers`): snapshot-of-lock-host · snapshot-of-lock-host
- 343 binary-expr (`deadConsumers`): snapshot-of-lock-host · snapshot-of-lock-host
- 344 if (`deadConsumers`): snapshot-of-lock-host · snapshot-of-lock-host
- 344 binary-expr (`deadConsumers`): snapshot-of-lock-host · snapshot-of-lock-host
- 348 if (`deadConsumers`): flags-life · busy-json
- 349 if (`deadConsumers`): flags-install-and-older · busy-json
- 355 binary-expr: busy-json · busy-json
- 357 if (`deadConsumers`): busy-json · flags-life
- 357 binary-expr (`deadConsumers`): busy-json · flags-life · flags-life
- 381 if (`duplicates`): snapshot-of-lock-host · snapshot-of-lock-host
- 381 binary-expr (`duplicates`): snapshot-of-lock-host · snapshot-of-lock-host
- 386 if (`duplicates`): snapshot-of-lock-host · crowded-no-boot-time
- 389 if: crowded-no-boot-time · crowded-with-boot-time
- 390 binary-expr: crowded-no-boot-time · crowded-with-boot-time
- 392 if (`duplicates`): crowded-without-locks · crowded-no-boot-time
- 393 if (`duplicates`): flags-locks-without-locks · crowded-without-locks
- 406 if (`duplicates`): crowded-no-boot-time · crowded-no-boot-time
- 406 binary-expr (`duplicates`): crowded-no-boot-time · crowded-no-boot-time
- 408 if (`duplicates`): flags-locks-one-reading · crowded-no-boot-time
- 413 if (`duplicates`): crowded-no-boot-time · crowded-no-boot-time
- 414 cond-expr: crowded-no-boot-time · flags-locks
- 415 if (`duplicates`): flags-locks · crowded-no-boot-time
- 421 if (`duplicates`): crowded-with-boot-time · crowded-no-boot-time
- 421 binary-expr (`duplicates`): crowded-no-boot-time · crowded-no-boot-time
- 423 binary-expr (`duplicates`): crowded-with-boot-time · flags-locks
- 424 cond-expr (`duplicates`): flags-locks · crowded-with-boot-time
- 424 binary-expr (`duplicates`): crowded-with-boot-time · flags-locks
- 438 cond-expr (`heldBy`): crowded-with-boot-time · flags-locks
- 442 cond-expr (`within`): home-with-trailing-slash · snapshot-of-lock-host

### `ps/render-units.ts`

- 26 default-arg (`count`): NONE — none: a function `ps` does not call
- 27 cond-expr (`count`): NONE · NONE — none: a function `ps` does not call
- 37 cond-expr (`share`): NONE · NONE — none: a function `ps` does not call
- 42 cond-expr (`percent`): NONE · NONE — none: a function `ps` does not call
- 51 default-arg (`bytes`): NONE — none: a function `ps` does not call
- 52 if (`bytes`): NONE · NONE — none: a function `ps` does not call
- 52 cond-expr (`bytes`): NONE · NONE — none: a function `ps` does not call
- 53 if (`bytes`): NONE · NONE — none: a function `ps` does not call
- 55 cond-expr (`bytes`): NONE · NONE — none: a function `ps` does not call
- 57 cond-expr (`bytes`): NONE · NONE — none: a function `ps` does not call
- 60 cond-expr (`bytes`): NONE · NONE — none: a function `ps` does not call
- 70 cond-expr (`age`): NONE · NONE — none: a function `ps` does not call
- 76 if (`sentenceDuration`): busy-other-user · crowded-with-boot-time
- 78 if (`sentenceDuration`): crowded-with-boot-time · crowded-with-boot-time
- 85 if (`columnDuration`): NONE · NONE — none: a function `ps` does not call
- 86 if (`columnDuration`): NONE · NONE — none: a function `ps` does not call
- 87 if (`columnDuration`): NONE · NONE — none: a function `ps` does not call
- 93 if (`cpuTime`): NONE · NONE — none: a function `ps` does not call
- 96 if (`cpuTime`): NONE · NONE — none: a function `ps` does not call

### `ps/snapshot-shape.ts`

- 66 cond-expr: window-no-boot-time · snapshot-of-lock-host
- 73 cond-expr: NONE · busy-json — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 79 binary-expr: busy-json · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 89 binary-expr: busy-json · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 90 cond-expr: NONE · busy-json — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 94 cond-expr: busy-json · busy-full-json
- 98 binary-expr: busy-full-json · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 102 binary-expr: busy-json · busy-json
- 109 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host · snapshot-of-lock-host
- 111 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 119 binary-expr: snapshot-of-lock-host · busy-json · busy-json
- 123 cond-expr: crowded-without-locks · snapshot-of-lock-host
- 123 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 124 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 125 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 126 binary-expr: busy-json · flags-life
- 131 binary-expr: snapshot-of-lock-host · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 138 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 139 if: snapshot-of-lock-host · busy-json
- 148 cond-expr: NONE · busy-json — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 159 binary-expr: busy-json · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 160 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 163 binary-expr: snapshot-of-lock-host · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 168 binary-expr (`shapeOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 176 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 181 binary-expr: busy-json · crowded-no-boot-time
- 184 binary-expr: snapshot-of-lock-host · busy-repo-json
- 185 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 189 cond-expr (`shapeOf`): snapshot-of-lock-host · busy-repo-json
- 189 cond-expr (`shapeOf`): NONE · busy-repo-json — none: `--repo` with no current repository exits 2 before any snapshot
- 191 binary-expr (`shapeOf`): snapshot-of-lock-host · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 193 binary-expr: held-commands · held-commands-repo · held-commands-repo · held-commands-repo · held-commands-repo
- 199 binary-expr: snapshot-of-lock-host · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 201 cond-expr: snapshot-of-lock-host · busy-repo-json
- 202 cond-expr (`shapeOf`): busy-repo-json · snapshot-of-lock-host
- 226 cond-expr (`shapeOf`): busy-full-json · snapshot-of-lock-host
- 233 binary-expr: snapshot-of-lock-host · busy-repo-json
- 234 binary-expr: snapshot-of-lock-host · NONE — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 242 if (`costOf`): NONE · snapshot-of-lock-host — none: a fallback for a value the model always fills (each measured pid has a cost, each row read is in the first table, each daemon a flags entry, `heldCommands` and `remoteMachines` always set)
- 250 binary-expr (`workOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 251 binary-expr (`workOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 252 binary-expr (`workOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 253 binary-expr (`workOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 254 binary-expr (`workOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 256 binary-expr (`workOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 262 if (`byPath`): snapshot-of-lock-host · snapshot-of-lock-host
- 262 binary-expr (`byPath`): snapshot-of-lock-host · snapshot-of-lock-host
- 269 binary-expr: busy-repo-json · busy-repo-json
- 273 binary-expr (`socketIdOf`): busy-repo-json · processes-and-files-repo
- 279 binary-expr (`ofKept`): busy-repo-json · busy-repo-json
- 293 if (`machineOf`): busy-json · busy-json
- 296 binary-expr: busy-json · busy-json
- 297 binary-expr: busy-json · busy-json
- 298 if (`machineOf`): busy-json · busy-json

### `ps/snapshot-unknown.ts`

- 31 if: snapshot-of-lock-host · snapshot-of-lock-host
- 36 if (`unknownOf`): host-files-unread · snapshot-of-lock-host
- 37 if (`unknownOf`): host-files-unread · snapshot-of-lock-host
- 37 binary-expr (`unknownOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 39 if (`unknownOf`): host-files-unread · snapshot-of-lock-host
- 39 binary-expr (`unknownOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 41 if (`unknownOf`): host-files-unread · snapshot-of-lock-host
- 41 binary-expr (`unknownOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 43 if (`unknownOf`): snapshot-of-lock-host · busy-json
- 48 if (`unknownOf`): host-idle-window · snapshot-of-lock-host
- 48 binary-expr (`unknownOf`): snapshot-of-lock-host · snapshot-of-lock-host · snapshot-of-lock-host
- 50 if (`unknownOf`): host-idle-window · snapshot-of-lock-host
- 50 binary-expr (`unknownOf`): snapshot-of-lock-host · host-files-unread · host-files-unread
- 52 if (`unknownOf`): crowded-without-locks · snapshot-of-lock-host
- 56 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 58 binary-expr: busy-json · busy-json
- 59 if (`unknownOf`): busy-json · snapshot-of-lock-host
- 64 binary-expr: busy-json · busy-json
- 71 cond-expr (`unknownOf`): snapshot-of-lock-host · busy-json
- 76 cond-expr (`unknownOf`): snapshot-of-lock-host · window-reaper-unknown
- 79 cond-expr (`unknownOf`): snapshot-of-lock-host · busy-json
- 83 if (`unknownOf`): busy-json · snapshot-of-lock-host
- 89 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 91 if (`unknownOf`): busy-json · snapshot-of-lock-host
- 94 cond-expr (`unknownOf`): window-orphan-claimed · busy-json
- 97 if (`unknownOf`): busy-json · snapshot-of-lock-host
- 103 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host · snapshot-of-lock-host
- 105 if (`unknownOf`): busy-json · snapshot-of-lock-host
- 108 cond-expr (`unknownOf`): NONE · busy-json — none: macOS only: memory read as RSS
- 115 if: window-no-boot-time · snapshot-of-lock-host
- 120 binary-expr: busy-json · busy-json
- 121 if (`unknownOf`): flags-install-and-older · snapshot-of-lock-host
- 124 cond-expr (`unknownOf`): flags-install-and-older · flags-life
- 135 if (`daemonOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 137 if (`daemonOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 138 if (`daemonOf`): busy-json · snapshot-of-lock-host
- 140 if (`daemonOf`): snapshot-of-lock-host · snapshot-of-lock-host
- 143 cond-expr (`daemonOf`): crowded-no-boot-time · snapshot-of-lock-host
- 148 if (`daemonOf`): busy-json · snapshot-of-lock-host
- 148 binary-expr (`daemonOf`): snapshot-of-lock-host · busy-json
- 154 if (`waitedFor`): window-reaper-unknown · busy-json
- 155 cond-expr (`waitedFor`): busy-json · window-orphan-claimed
- 155 cond-expr (`waitedFor`): window-orphan-claimed · host-idle-window
- 156 cond-expr (`waitedFor`): window-orphan-claimed · busy-json
- 161 cond-expr (`afterParent`): window-one-reaper-unknown · busy-json
- 167 cond-expr (`counted`): busy-json · busy-json
- 171 cond-expr (`were`): window-orphan-claimed · busy-json
- 177 cond-expr (`pids`): busy-json · busy-json

### `ps/snapshot.ts`

- 76 cond-expr (`takeSnapshot`): checkouts-cache-unreadable · NONE — none: a throw that is no `Error`: no source or reader throws one
- 80 binary-expr (`takeSnapshot`): snapshot-of-lock-host · snapshot-of-lock-host
- 81 cond-expr (`takeSnapshot`): snapshot-of-lock-host · containers-listed
- 112 cond-expr (`readWindow`): snapshot-of-lock-host · busy-other-user
- 131 cond-expr (`readWindow`): snapshot-of-lock-host · crowded-without-locks
- 131 cond-expr (`readWindow`): second-locks-reading-missing · crowded-without-locks
- 159 if: snapshot-of-lock-host · NONE — none: macOS only: a table without children's CPU (`blind`)
- 176 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 176 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 196 binary-expr: snapshot-of-lock-host · snapshot-of-lock-host
- 215 if (`followed`): busy-json · flags-life
- 224 if (`only`): snapshot-of-lock-host · busy-json

### `runner-host/remote/machines-store.ts`

- 43 default-arg (`machinesPath`): locks-json
- 46 cond-expr (`machinesPath`): locks-json · machines-missing-relative-dirs
- 46 binary-expr (`machinesPath`): locks-json · locks-json · locks-json
- 48 cond-expr (`machinesPath`): machines-missing-relative-dirs · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 48 binary-expr (`machinesPath`): machines-missing-relative-dirs · machines-missing-relative-dirs
- 53 default-arg (`readMachines`): NONE — none: a function `ps` does not call
- 63 if (`readMachinesAt`): machines-missing-relative-dirs · machines-unreadable
- 68 if (`readMachinesAt`): busy-json · machines-not-json
- 68 binary-expr (`readMachinesAt`): busy-json · busy-json · busy-json
- 78 default-arg (`recordMachine`): NONE — none: a function `ps` does not call
- 89 default-arg: NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 92 cond-expr: NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 92 binary-expr: NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 106 if (`patched`): NONE · NONE — none: a function `ps` does not call
- 107 if (`patched`): NONE · NONE — none: a function `ps` does not call
- 137 if: NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 138 cond-expr: NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 153 binary-expr: NONE · NONE · NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 164 default-arg: NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 181 binary-expr: NONE · NONE · NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 183 binary-expr: NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 197 default-arg: NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 204 if: NONE · NONE — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 205 if (`changeMachinesSoon`): NONE · NONE — none: a function `ps` does not call
- 224 binary-expr (`same`): NONE · NONE — none: a function `ps` does not call
- 253 binary-expr (`isMachineRecord`): busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json · busy-json
- 274 binary-expr (`withDefaults`): busy-json · busy-json · busy-json
- 279 cond-expr (`withDefaults`): NONE · busy-json — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 283 cond-expr (`withDefaults`): NONE · busy-json — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 287 cond-expr (`withDefaults`): NONE · busy-json — none: machine fields the snapshot does not show (`withDefaults`, writers), or a function `ps` does not call
- 289 cond-expr (`withDefaults`): busy-json · busy-json
- 293 binary-expr (`withDefaults`): busy-json · busy-json
- 301 cond-expr (`leaseOf`): NONE · NONE — none: a function `ps` does not call
- 301 binary-expr (`leaseOf`): NONE · NONE · NONE · NONE · NONE — none: a function `ps` does not call

### `harness/codex/adapter/layout.ts`

- 60 if (`isNewer`): NONE · NONE — none: a function `ps` does not call
- 60 binary-expr (`isNewer`): NONE · NONE — none: a function `ps` does not call
- 62 if (`isNewer`): NONE · NONE — none: a function `ps` does not call
- 62 binary-expr (`isNewer`): NONE · NONE — none: a function `ps` does not call
- 62 binary-expr (`isNewer`): NONE · NONE — none: a function `ps` does not call
- 68 cond-expr (`parts`): NONE · NONE — none: a function `ps` does not call
- 72 binary-expr: codex-runtimes · codex-runtimes · codex-runtimes
- 80 cond-expr (`readJson`): codex-runtimes · codex-runtimes
- 92 if (`readCurrent`): codex-runtimes · codex-runtimes
- 93 cond-expr (`readCurrent`): codex-runtimes · codex-runtimes
- 93 binary-expr (`readCurrent`): codex-runtimes · codex-runtimes · codex-runtimes · codex-runtimes
- 104 if (`readPin`): NONE · codex-runtimes — none: a pin file that vanishes between listing and reading: a race
- 105 cond-expr (`readPin`): codex-runtimes · codex-runtimes
- 105 binary-expr (`readPin`): codex-runtimes · codex-runtimes · codex-runtimes · codex-runtimes · codex-runtimes
- 125 if (`pinnedVersions`): codex-runtimes · codex-runtimes
- 125 binary-expr (`pinnedVersions`): codex-runtimes · codex-runtimes
- 138 if (`protectedVersions`): NONE · NONE — none: a function `ps` does not call
- 138 binary-expr (`protectedVersions`): NONE · NONE — none: a function `ps` does not call
- 169 if (`createExclusive`): NONE · NONE — none: a function `ps` does not call

### `harness/codex/adapter/manifest.ts`

- 84 binary-expr: codex-runtimes · codex-runtimes · codex-runtimes
- 91 binary-expr (`meetsFloor`): codex-runtimes · NONE — none: `?? 0`: a plain version has three parts; `floors_compare_by_part` (unit) takes it
- 92 binary-expr (`meetsFloor`): codex-runtimes · NONE — none: as 91
- 93 if (`meetsFloor`): codex-runtimes · NONE — none: all parts equal: only a floor exactly the running Node's, which would tie the golden to one Node; `floors_compare_by_part` takes it
- 103 if (`isInventoryPath`): codex-runtimes-refused · codex-runtimes
- 103 binary-expr (`isInventoryPath`): codex-runtimes · codex-runtimes · codex-runtimes
- 104 binary-expr: codex-runtimes · codex-runtimes · codex-runtimes
- 115 if (`parseManifest`): codex-runtimes-refused · codex-runtimes
- 115 binary-expr (`parseManifest`): codex-runtimes · codex-runtimes
- 119 if (`parseManifest`): codex-runtimes-refused · codex-runtimes
- 119 binary-expr (`parseManifest`): codex-runtimes · codex-runtimes
- 122 if (`parseManifest`): codex-runtimes-refused · codex-runtimes
- 122 binary-expr (`parseManifest`): codex-runtimes · codex-runtimes
- 127 if (`parseManifest`): codex-runtimes-refused · codex-runtimes
- 129 if (`parseManifest`): codex-runtimes-refused · codex-runtimes
- 132 if (`parseManifest`): codex-runtimes-refused · codex-runtimes
- 140 if (`parseInventory`): codex-runtimes-refused · codex-runtimes
- 143 if (`parseInventory`): codex-runtimes-refused · codex-runtimes
- 146 if (`parseInventory`): codex-runtimes-refused · codex-runtimes
- 146 binary-expr (`parseInventory`): codex-runtimes · codex-runtimes · codex-runtimes
- 149 if (`parseInventory`): codex-runtimes-refused · codex-runtimes
- 149 binary-expr (`parseInventory`): codex-runtimes · codex-runtimes
- 181 if (`pluginVersion`): codex-runtimes-refused · codex-runtimes
- 181 binary-expr (`pluginVersion`): codex-runtimes · codex-runtimes · codex-runtimes
- 207 if (`checkRoot`): codex-runtimes-refused · codex-runtimes
- 213 if (`checkRoot`): codex-runtimes-refused · codex-runtimes
- 213 binary-expr (`checkRoot`): codex-runtimes · codex-runtimes
- 216 if (`checkRoot`): codex-runtime-node-floor · codex-runtimes
- 223 if (`checkRoot`): codex-runtimes-refused · codex-runtimes
- 246 cond-expr: NONE · NONE — none: `listTree`: a function `ps` does not call
- 248 if: NONE · NONE — none: `listTree`: a function `ps` does not call
- 249 if: NONE · NONE — none: `listTree`: a function `ps` does not call
- 250 if: NONE · NONE — none: `listTree`: a function `ps` does not call
- 272 if (`verifyTree`): NONE · NONE — none: a function `ps` does not call
- 274 if (`verifyTree`): NONE · NONE — none: a function `ps` does not call
- 280 if (`checkBytes`): NONE · NONE — none: a function `ps` does not call
- 287 if (`samePayload`): NONE · NONE — none: a function `ps` does not call
- 287 binary-expr (`samePayload`): NONE · NONE — none: a function `ps` does not call
- 288 if (`samePayload`): NONE · NONE — none: a function `ps` does not call
- 290 binary-expr: NONE · NONE — none: inside `samePayload`, a function `ps` does not call

### `harness/codex/adapter/store.ts`

- 55 binary-expr (`selectRuntime`): NONE · NONE — none: a function `ps` does not call
- 57 if (`selectRuntime`): NONE · NONE — none: a function `ps` does not call
- 61 if (`selectRuntime`): NONE · NONE — none: a function `ps` does not call
- 63 if (`selectRuntime`): NONE · NONE — none: a function `ps` does not call
- 71 if (`selectRuntime`): NONE · NONE — none: a function `ps` does not call
- 87 if (`usePin`): NONE · NONE — none: a function `ps` does not call
- 87 binary-expr (`usePin`): NONE · NONE — none: a function `ps` does not call
- 97 if (`usePin`): NONE · NONE — none: a function `ps` does not call
- 97 binary-expr (`usePin`): NONE · NONE — none: a function `ps` does not call
- 115 if (`chooseNew`): NONE · NONE — none: a function `ps` does not call
- 121 if (`chooseNew`): NONE · NONE — none: a function `ps` does not call
- 121 binary-expr (`chooseNew`): NONE · NONE — none: a function `ps` does not call
- 130 cond-expr (`chooseNew`): NONE · NONE — none: a function `ps` does not call
- 139 if (`usable`): NONE · NONE — none: a function `ps` does not call
- 140 if (`usable`): NONE · NONE — none: a function `ps` does not call
- 180 binary-expr (`runtimeReadiness`): codex-runtimes · codex-runtimes
- 190 cond-expr (`runtimeReadiness`): codex-runtimes · codex-runtimes
- 192 cond-expr (`runtimeReadiness`): codex-runtimes · codex-runtimes
- 206 binary-expr (`runtimeReadiness`): codex-runtimes · codex-runtimes
- 213 cond-expr (`adapterVersion`): codex-runtimes · codex-runtimes
- 213 binary-expr (`adapterVersion`): codex-runtimes · codex-runtimes · codex-runtimes
- 214 cond-expr (`adapterVersion`): codex-runtimes · codex-runtimes
