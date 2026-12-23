# Beta.5 follow-up: live remote verification

Use /worker. On the dispatch SHA, test the native Linux x64 package from
its matching bundle workflow, not an installed plugin. Record the SHA and
digest. Read 032 D15, `research/beta-5-validation.md`, 026 and 029 lessons,
and `reference/pools.json`. Use disposable git fixtures with isolated HOME,
XDG, temp, state and clone; remote planning and `whenLost: not-run`. Confirm
actual remote execution, not local fallback. Prove an automatic failure
and hook delivery before a manual run, then a source wait across more
readers than the edit tier, correction, current pass, cleanup. Include
cold startup, provider identity, timings, exit codes, stale counts and
limitations. Report any correctness failure immediately. No product edits.

- SSH: a real OpenSSH transport on disposable Boat infrastructure, not a
  shell shim. Cover `command` separately if practical. Own only
  `research/beta-5-remote-ssh.md`.
- Managed: separately exercise Proxmox and Agent37 with existing configured
  access, one new task-owned guest at a time. Own only
  `research/beta-5-remote-managed.md`.

Never change live settings, daemons, leases, existing guests or accounts.
Never extract credentials. Verify cleanup of only the resources you created.
If blocked, do not bypass restrictions. Label mocks and simulations clearly.
Commit only sanitized evidence; no push.
