# Row 584 red fixtures (throwaway)

In an isolated checkout of the candidate, run `python3 install.py <checkout>` from this directory. From that checkout's `rust/`, set `SQUEAL_NODE` and `SQUEAL_PEER_NODE` to the two Node executables, then run:

```sh
GIT_NO_REPLACE_OBJECTS=1 cargo test --locked -p squeal-daemon --features dev-harness --lib row584 -- --include-ignored --test-threads=1 --nocapture
```

`partial.rs` holds an unrelated project's listing after the edited test's fix is saved. Five hooks should offer that fix before the listing is released. This case applies to beta.40 and later, where the existing first-part fixture is available.

`completions.rs` uses the real service with a scripted SSH runner, 25 files and about 45,600 recorded checks. A failure is told and its fix saved. For each of 24 hooks, one unrelated short run is released beside the read. All 24 should offer the fix. Votes are deliberately rejected so each hook asks about the same unpaid message; a stable final hook accepts it and checks that it is not repeated. The fixture prints offered, silent and refused counts before its red assertion. Setup barriers allow 120 seconds on older bases; every measured hook retains the shipping 1.8-second limit. It never uses a live store or remote pool.

The diagnostic bodies were run on beta.40: partial 0/5 offered, completion 1/24 offered; both stable controls delivered after the interference ended. The final assertions encode the requested behavior, so these are intentionally red on that candidate. There is no product instrumentation or repair in these files. Install only into disposable checkouts; remove the appended tests and copied module after use.
