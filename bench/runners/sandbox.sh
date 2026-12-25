#!/usr/bin/env bash
# On the sandbox: installs Node, the runners and the Docker image, then runs
# the given legs one after another. Usage: sandbox.sh <files> <leg>...
# A leg is a runner, with "docker-" before it to run it in a container.
set -euo pipefail
cd /home/user
FILES=$1
shift
NODE_VERSION=v26.13.0
mkdir -p stable beta deps/vitest deps/jest results
curl -fsSL "https://nodejs.org/dist/$NODE_VERSION/node-$NODE_VERSION-linux-x64.tar.xz" | tar xJ
mv "node-$NODE_VERSION-linux-x64" node
export PATH="/home/user/node/bin:$PATH"
tar xzf in/stable.tgz -C stable
tar xzf in/beta.tar.gz -C beta
for tool in vitest@5.0.3 jest@30.2.0; do
  (
    cd "deps/${tool%@*}"
    echo '{"name":"p","private":true}' >package.json
    npm install --silent --no-audit --no-fund "$tool"
  )
done
if [[ " $* " == *" pytest "* || " $* " == *" mixed "* ]]; then
  curl -LsSf https://astral.sh/uv/install.sh | sh >/dev/null 2>&1
  "$HOME/.local/bin/uv" python install -q 3.13
fi
if [[ " $* " == *" docker-"* ]]; then
  docker build -q -t squeal-bench-runners:1 - <<'IMAGE'
FROM node:26-bookworm-slim
RUN apt-get update -qq && apt-get install -yqq python3 python3-venv git >/dev/null
RUN python3 -m venv /opt/venv && /opt/venv/bin/pip install -q pytest==9.2.0
IMAGE
fi
echo READY
for leg in "$@"; do
  docker=()
  [[ $leg == docker-* ]] && docker=(docker)
  for side in stable beta; do
    install=/home/user/beta
    [ "$side" = stable ] && install=/home/user/stable/plugins/claude-code
    timeout 2400 node in/local.mjs "$side" "$install" "${leg#docker-}" "$FILES" \
      "results/$leg-$side.json" "${docker[@]}" || echo "leg $leg-$side ended with $?"
    # A leg that hit its limit leaves its daemon and containers behind.
    pkill -f '/home/user/work/' || true
    if [ "${#docker[@]}" -gt 0 ]; then
      docker ps -aq | xargs -r docker rm -f >/dev/null
    fi
  done
done
echo FINISHED
