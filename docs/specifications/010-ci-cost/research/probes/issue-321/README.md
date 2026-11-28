# Issue 321 throwaway probe

`count-lines.py` reads tracked blobs at `origin/main`. It counts physical lines in
nonbinary files under `src/`, without checking out, changing, or running product code.
Run from the repository root:

```sh
python3 docs/specifications/010-ci-cost/research/probes/issue-321/count-lines.py
```

This is evidence for triage, not a proposed CI gate or a reusable baseline.
