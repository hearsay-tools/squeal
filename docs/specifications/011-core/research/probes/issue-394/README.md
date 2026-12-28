# Issue 394 throwaway probe

Run from the repository root with Node 26:

```sh
node --disable-warning=ExperimentalWarning docs/specifications/011-core/research/probes/issue-394/status-cap.mjs
```

Extracts the actual snapshot enumeration function and JSON serializer, strips TypeScript types, and supplies synthetic null-key rows. Reason lookup and state dependencies are stubs. It isolates list truncation; it does not reproduce SSH loss, scheduler recovery or an end-to-end CLI invocation. No dependencies, test suite, daemon, database or remote machine are used.
