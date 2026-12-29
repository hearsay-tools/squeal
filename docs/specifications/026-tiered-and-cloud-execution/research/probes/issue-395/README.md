# Throwaway issue-395 probe

`node docs/specifications/026-tiered-and-cloud-execution/research/probes/issue-395/status-words.mjs`

Runs the checkout's actual slot-wait formatter with synthetic causes, using Node's built-in TypeScript stripping and a local `.js` to `.ts` resolver. No daemon is started and no shared slot or remote lease is touched. This proves formatter output only, not the live scheduling incident.
