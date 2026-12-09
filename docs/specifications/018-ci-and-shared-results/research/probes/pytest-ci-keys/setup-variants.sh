#!/usr/bin/env bash
# Throwaway (spec 018 research pytest-ci-keys): builds one developer clone and CI-shaped clones of
# test/fixtures/pytest/small (+ one `pytest` entry) under $BASE, each with a Python environment made a
# different way, then dumps each environment's key inputs (inputs.py) and diffs them against the
# developer's. Needs BASE (scratch dir). Optional: VARIANTS, UV_OLD (another uv binary), PY312_UV
# (a uv-managed 3.12 interpreter to compare with /usr/bin/python3.12). `civars` is `same`, for run-import.sh
# with CI_VARS=1. The developer clone is built once and kept.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
BASE=${BASE:?}
PY=$(readlink -f "$HOME/.local/share/uv/python/cpython-3.13-linux-x86_64-gnu")
uvenv=(env -u VIRTUAL_ENV -u PYTHONPATH -u PYTHONHOME UV_NO_CONFIG=1 UV_PYTHON_DOWNLOADS=never)
mkdir -p "$BASE"
if [ ! -d "$BASE/origin/.git" ]; then
  mkdir -p "$BASE/origin"; cp -r "$ROOT/test/fixtures/pytest/small/." "$BASE/origin/"
  printf '%s\n' '{ "pytest": [{ "name": "py", "include": ["tests/**/test_*.py"] }] }' > "$BASE/origin/squeal.config.json"
  printf '.venv/\n__pycache__/\n.pytest_cache/\n' > "$BASE/origin/.gitignore"
  git -C "$BASE/origin" init -q -b main && git -C "$BASE/origin" add -A && git -C "$BASE/origin" -c user.name=p -c user.email=p@p commit -qm fixture
fi
reqs() { (cd "$1" && "${uvenv[@]}" uv export -q --locked --no-hashes --format requirements-txt > "$1/.git/req.txt"); }
clone() { rm -rf "$1"; git clone -q "$BASE/origin" "$1"; }
dir_of() { case $1 in dev) echo "$BASE/dev/small";; *) echo "$BASE/$1/home/runner/work/small/small";; esac; }
for V in $([ -d "$BASE/dev/small/.venv" ] || echo dev) ${VARIANTS:-same copy uvvenv stdvenv-uvpip stdvenv-pip uvold py312-sys py312-uv}; do
  D=$(dir_of "$V"); clone "$D"
  case $V in
    dev|same|civars|node24) (cd "$D" && "${uvenv[@]}" uv sync -q --locked --python "$PY/bin/python3.13") ;;
    copy) T=$BASE/copy/opt/hostedtoolcache/Python/3.13.14/x64; rm -rf "$T"; mkdir -p "$(dirname "$T")"; cp -a "$PY" "$T"
          (cd "$D" && "${uvenv[@]}" uv sync -q --locked --python "$T/bin/python3.13") ;;
    uvvenv) reqs "$D"; (cd "$D" && "${uvenv[@]}" uv venv -q --python "$PY/bin/python3.13" .venv && "${uvenv[@]}" uv pip install -q --python .venv/bin/python -r .git/req.txt) ;;
    stdvenv-uvpip) reqs "$D"; (cd "$D" && "$PY/bin/python3.13" -m venv .venv && "${uvenv[@]}" uv pip install -q --python .venv/bin/python -r .git/req.txt) ;;
    stdvenv-pip) reqs "$D"; (cd "$D" && "$PY/bin/python3.13" -m venv .venv && .venv/bin/pip install -q --disable-pip-version-check -r .git/req.txt) ;;
    uvold) (cd "$D" && "${uvenv[@]}" "${UV_OLD:?}" sync -q --locked --python "$PY/bin/python3.13") ;;
    py312-sys) (cd "$D" && "${uvenv[@]}" uv sync -q --locked --python /usr/bin/python3.12) ;;
    py312-uv) (cd "$D" && "${uvenv[@]}" uv sync -q --locked --python "${PY312_UV:?}") ;;
  esac
  python3 -I "$HERE/inputs.py" "$D" "$D/.venv" > "$BASE/inputs-$V.json" || echo "inputs failed: $V"
done
for V in ${VARIANTS:-same copy uvvenv stdvenv-uvpip stdvenv-pip uvold py312-sys py312-uv}; do
  echo "== dev vs $V"; python3 "$HERE/diff_inputs.py" "$BASE/inputs-dev.json" "$BASE/inputs-$V.json"
done
[ -f "$BASE/inputs-py312-sys.json" ] && [ -f "$BASE/inputs-py312-uv.json" ] && { echo "== py312-sys vs py312-uv"; python3 "$HERE/diff_inputs.py" "$BASE/inputs-py312-sys.json" "$BASE/inputs-py312-uv.json"; }
