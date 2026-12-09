#!/usr/bin/env bash
# Throwaway (spec 018 research pytest-ci-keys): one image (debian:bookworm-slim + a copy of uv's
# CPython 3.13.14 at /usr/local/python + uv), two containers of it, the fixture checked out at two paths:
# the host path (027 D5's same-path bind mount, as a developer's managed container sees it) and
# /__w/small/small (a GitHub `container:` job). Each builds `.venv` in the checkout from an offline
# wheelhouse ($WH, made on the host with `pip download`), then inputs.py dumps the pytest hash inputs.
# Also a /pkgs build-stage venv (027 D3) used by both checkouts. Needs BASE (with origin/ from
# setup-variants.sh) and WH. Removes its containers and image.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd); BASE=${BASE:?}; WH=${WH:?}
PY=$(readlink -f "$HOME/.local/share/uv/python/cpython-3.13-linux-x86_64-gnu")
CTX=$BASE/ctx; rm -rf "$CTX"; mkdir -p "$CTX"; cp -a "$PY" "$CTX/python"; cp "$(command -v uv)" "$CTX/uv"
cat > "$CTX/Dockerfile" <<'DOCKER'
FROM debian:bookworm-slim
COPY python /usr/local/python
COPY uv /usr/local/bin/uv
ENV PATH=/usr/local/python/bin:$PATH UV_PYTHON_DOWNLOADS=never UV_NO_CONFIG=1
DOCKER
IMG=squeal-research-pytest-ci-keys:throwaway
docker build -q -t "$IMG" "$CTX" >/dev/null
LOCAL=$BASE/ctr/local/small; rm -rf "$LOCAL" "$BASE/ctr/ci"; mkdir -p "$BASE/ctr/ci"
git clone -q "$BASE/origin" "$LOCAL"; git clone -q "$BASE/origin" "$BASE/ctr/ci/small"
install='uv venv -q --python /usr/local/python/bin/python3.13 .venv && uv pip install -q --python .venv/bin/python --offline --no-index --find-links /wh/pkgs -r /wh/req-pypi.txt -e . -e packages/other'
run() { # host dir, mount point
  docker run --rm --network none -u "$(id -u):$(id -g)" -e HOME=/tmp -v "$1:$2" -v "$WH:/wh:ro" \
    -v "$HERE:/probe:ro" -w "$2" "$IMG" sh -c "$install && python3 -I /probe/inputs.py $2 $2/.venv"
}
run "$LOCAL" "$LOCAL" > "$BASE/inputs-ctr-local.json"
run "$BASE/ctr/ci/small" /__w/small/small > "$BASE/inputs-ctr-ci.json"
echo "== container: host path vs /__w path (venv in the checkout)"; python3 "$HERE/diff_inputs.py" "$BASE/inputs-ctr-local.json" "$BASE/inputs-ctr-ci.json"
python3 "$HERE/normalize.py" "$BASE/inputs-ctr-local.json" "$BASE/inputs-ctr-ci.json"
echo "== host dev clone vs container (same CPython build, other path, uv venv)"; python3 "$HERE/normalize.py" "$BASE/inputs-dev.json" "$BASE/inputs-ctr-local.json"
docker image rm -f "$IMG" >/dev/null
