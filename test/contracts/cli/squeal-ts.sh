#!/bin/sh
# Spec 032 D7: the TypeScript bundle as a binary, for the parity harness's self-check:
#   SQUEAL_BIN=$PWD/test/contracts/cli/squeal-ts.sh SQUEAL_BIN_KIND=typescript \
#     pnpm exec vitest run test/contracts/cli/cli.parity.test.ts
# SQUEAL_TS_BUNDLE names another build of squeal.mjs; the default is the committed one.
# The manager-pin cases deliberately empty PATH. Use no external helper or PATH lookup.
here=${0%/*}
launcher=${SQUEAL_TS_NODE:-node}
unset SQUEAL_TS_NODE
# Match the installed launcher's Node flags: on Node 22 sqlite warns with a process id.
exec "$launcher" --disable-warning=ExperimentalWarning "${SQUEAL_TS_BUNDLE:-$here/../../../plugins/claude-code/dist/cli/squeal.mjs}" "$@"
