# Issue #342 synthetic probe

Throwaway source-level experiment, not a product test or live incident reproduction.
Run from the repository root with installed dependencies:

```sh
node --import tsx docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-342/probe.mjs
```

It creates and removes tiny temporary Git repositories. Three cases share a
committed rename and current remote Git metadata: a baseline checkout missing
Squeal's ownership record, one registered through the tree host, and a metadata-only
bootstrap. It calls the real tree host, tree sender and refusal classifier.
The first case deliberately supplies the unexplained ownership gap; it does not
prove how the reported live remote reached that state. It opens no SSH connection,
starts no daemon or test runner, and installs nothing. `output.json` records the run.
