# Issue 371 scratch probe

Throwaway research fixture. Run only in a disposable boat.dev sandbox. It creates
and removes its own temporary Git repository and store. It never opens a real
repository store. No runner or daemon is needed: the startup experiment forces
the CLI's pre-start write to fail while the probe holds the scratch write lock.

The probe imports an unmodified source tree using Node's type transformation and
a resolver for the repository's `.js` import suffixes. Pass the copied `src`
directory and a version-pinned bundled CLI:

```sh
node --experimental-transform-types --disable-warning=ExperimentalWarning \
  probe.mjs /tmp/issue371/src /tmp/issue371/runtime/cli/squeal.mjs
```

It checks retention of a persisted key after a refused transaction and an
explicit retry. It does not exercise a runner probe, the scheduler's in-memory
key state, automatic recovery, or concurrent real daemons.
