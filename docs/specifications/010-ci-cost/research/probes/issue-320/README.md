# Throwaway issue 320 probe

Run from the repository root:

```sh
python docs/specifications/010-ci-cost/research/probes/issue-320/probe.py
```

Reads origin/main's manifest and invokes the two proposed script names in the
checkout. It does not install packages, build bundles or run tests. Run only
when the checkout manifest matches the examined revision. No fixture dependencies.
