# Issue 364 source probe (throwaway)

Run from the repository root with `pnpm exec tsx docs/specifications/023-results-at-commit/research/probes/issue-364/probe.mjs`.
Uses synthetic store/daemon ports with the current source functions. It starts no
daemon, runner, checkout, or network request. Dependencies stay outside this folder.
This verifies selection and missing-closure handling, not the original Squawk CLI
incident or how its store acquired that state. See the findings under spec 023.
