set -eu
pnpm install --frozen-lockfile
pnpm run lint > "$TMPDIR/lint" || tail -40 "$TMPDIR/lint"
tail -5 "$TMPDIR/lint"
pnpm run typecheck
pnpm run build > "$TMPDIR/ts"; tail -5 "$TMPDIR/ts";git diff --stat -- plugins
git diff --exit-code e413ca0cea -- rust/crates/squeal-daemon/src rust/crates/squeal-cli/src
cat extra.rs >> rust/crates/squeal-daemon/tests/service/idle/admission/line.rs
cd rust
f=crates/squeal-daemon/src/receipts/waits.rs
queue=crates/squeal-daemon/src/writer/queue.rs
run(){ cargo test --locked -p squeal-daemon --features dev-harness --lib 'idle::admission::line::' -- --include-ignored --nocapture --test-threads=1; }
run | tee "$TMPDIR/initial"
grep -q 'review_write_after_poll_before_hold ... ok' "$TMPDIR/initial"
sed -i 's/wait.still.is_some() \&\& wait.still == moves/wait.still.is_some()/' "$f"
if run > "$TMPDIR/hold" 2>&1; then echo 'survived hold';exit 1;fi
tail -40 "$TMPDIR/hold"; grep -q 'a_move_between_the_look_and_the_hold_lets_go_at_once' "$TMPDIR/hold"
git restore --source=e413ca0cea -- "$f"
sed -i 's/if changes > 0 {/if false {/' "$queue"
if run > "$TMPDIR/commit" 2>&1; then echo 'survived commit';exit 1;fi
tail -40 "$TMPDIR/commit"; grep -q 'each_changed_row_of_the_worktree_lets_go_and_none_of_another' "$TMPDIR/commit"
git restore --source=e413ca0cea -- "$queue"
sed -i '/pub(super) fn begin_write/,/^    }/s/wait.may_yield = false;/\/\/ do not revoke the clean checkout/' "$f"
if run > "$TMPDIR/end" 2>&1; then echo 'survived end';exit 1;fi
tail -40 "$TMPDIR/end";grep -q 'a_write_between_the_answer_and_the_hold_lets_go_at_once' "$TMPDIR/end"
