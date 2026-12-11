#!/usr/bin/env bash
# Throwaway (start-writes probe): two instrumented builds of the probed commit from ~/in/proj.tgz:
# ~/b  = instrument.py + instrument-sw.py; ~/bp = the same with SW_SERVE_FIRST=1 (estimate only).
set -eu
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
for d in b bp; do
  rm -rf "${HOME:?}/$d"; mkdir -p ~/$d; tar -xzf ~/in/proj.tgz -C ~/$d
  cd ~/$d
  python3 ~/ship/instrument.py
  if [ $d = bp ]; then SW_SERVE_FIRST=1 python3 ~/ship/instrument-sw.py; else python3 ~/ship/instrument-sw.py; fi
  COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile >/dev/null
  pnpm exec tsx src/harness/claude-code/build.ts >/dev/null
  echo "$d: start-mark $(grep -c start-mark plugins/claude-code/dist/cli/squeal.mjs) trace-mark $(grep -c trace-mark plugins/claude-code/dist/cli/squeal.mjs) serve-first $(grep -c feed.serve-first plugins/claude-code/dist/cli/squeal.mjs)"
  mkdir -p sw; cp ~/ship/variants.ts sw/
  cp ~/ship/verified-machine.ts ./verified-machine.ts
done
echo BUILDS-DONE
