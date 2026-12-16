#!/bin/sh
# Spec 032 D7: the TypeScript bundle as a binary, for the parity harness's self-check:
#   SQUEAL_BIN=test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript \
#     pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
# SQUEAL_TS_BUNDLE names another build of squeal.mjs; the default is the committed one.
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
# Match the installed launcher's Node flags: on Node 22 sqlite warns with a process id.
exec node --disable-warning=ExperimentalWarning "${SQUEAL_TS_BUNDLE:-$here/../../../plugins/claude-code/dist/cli/squeal.mjs}" "$@"
