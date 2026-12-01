# Issue 347 probe

Throwaway, dependency-free probe of the production group delivery row and group
formatter. It uses synthetic headers and an in-memory meta store. It starts no
daemon, runner, browser, or Claude Code session. Run from the repository root:

```sh
node docs/specifications/011-core/research/probes/issue-347/probe.mjs
```

Node's resolve hook maps source-relative `.js` imports to their `.ts` files;
Node 26 strips their types. No dependencies or `node_modules` are required.
