#!/bin/sh
# Throwaway probe: assembles the probe CI runtime in $1 from ../ciruntime and
# the committed bundle's dist/pytest (Squeal's squeal_pytest.py, and its
# sitecustomize.py as _squeal_site.py). usage: setup-runtime.sh <out dir> <bundle dist/pytest>
set -eu
here=$(cd "$(dirname "$0")" && pwd)
rm -rf "$1"; mkdir -p "$1"
cp "$here"/ciruntime/*.py "$1"/
cp "$2/squeal_pytest.py" "$1"/
cp "$2/sitecustomize.py" "$1/_squeal_site.py"
