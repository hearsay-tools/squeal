# 005-165: release docs comparison

The site builds `docs-contract.json` from its references and guide examples (`hearsay-tools/web` 3f75319). On 2026-12-13 the published contract matched 69 repository keys, five host keys and 24 public command families. All 16 examples loaded. The version is the baseline the docs were written against, not an equality check. This does not test prose, individual flags, glob matches or the presence of tools.

To reproduce against a checkout:

```sh
file=$(mktemp)
curl --fail --silent --show-error --max-time 30 --max-filesize 1048576 \
  --user-agent 'squeal-docs-drift (GitHub Actions; hearsay-tools/squeal)' \
  --output "$file" https://squeal.hearsay.tools/docs-contract.json &&
  SQUEAL_DOCS_CONTRACT="$file" pnpm exec vitest run test/docs/docs-drift.test.ts
```

The comparison is read-only. Distinguish an HTTP error in the fetch step from drift in the test step. On the site a default Python urllib client received HTTP 403 (Cloudflare 1010); an identified docs-check client received 200 on the same four entry points. No zone policy was changed. After a site fix, dispatch `Docs drift` on the release tag to check it again.
