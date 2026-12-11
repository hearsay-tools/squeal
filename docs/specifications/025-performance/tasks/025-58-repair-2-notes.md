# Row 025-58, second repair: worker notes

Commits: `e7934763d8` (cherry-pick of `0a57954ca9`), `79ae802ab7` (the rule).

## The rule and where it is read

`unchangedView(before, after, ref, list)` in `src/core/scheduler/walk-view.ts`
is the one comparison. `before` is a `WalkBefore` from `walkBefore(context, refs)`,
read before the runner is asked: each project's environment and install, every
hash the stat cache holds (`cache.paths()`), and each stored list's paths as the
view reads them (listings, absences, unhashed files). A path read no way there
gives no before view.

| `storeClosures` call site | Walk bound | Before |
| --- | --- | --- |
| `resolveClosures` (`revision.ts`; bootstrap's unresolved and recheck walks) | yes | `walkBefore`, and own-walk records |
| `storeRunnerRetry` (`revision.ts`) | yes | `walkBefore` in `fetchRunnerRetry` |
| `applyRunnerPart` (`refinement.ts`) | yes | `walkBefore` in `fetchRunnerPart`, carried as `RunnerPart.before` |
| `unprovenWalks` (`proven-walks.ts`) | no (proven lists) | none; no package record written or dropped |
| `endRecord` (`record-tier.ts`) | no (grown lists) | none; no package record written or dropped |

A `RunnerPart` or `RunnerRetry` built without `before` (tests, older callers)
publishes no package view; its list and key are written as before.

## Decision the brief did not settle

The brief's rule says a walk with no before view publishes nothing, and its
done-when needs 025-59's first-walk publication (a no-change restart after the
first walk walks zero times). A before taken only over the stored list fails
three 025-59 tests (probed). `walkBefore` therefore also holds the stat cache's
hashes, so a first walk of hashed files has a before view for the list it
returns. A first walk naming a listing, or a path the cache did not hold, has
none: such a list is certified by the next start's walk and proven from the
start after (`stored-packages-race.test.ts`, "B1 control").

## Cost

`walkBefore` copies the stat cache's hashes once per walk batch with refs
(bootstrap's two `resolveClosures`, each runner part with closures, each runner
retry), and reads each walked ref's stored row. Not measured (wave rule: the
coordinator measures the candidate).
