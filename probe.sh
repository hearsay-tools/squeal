set -e
export UV_PROJECT_ENVIRONMENT="$RUNNER_TEMP/idle-pytest"
uv sync --locked --python 3.13 --project ../test/keys/validity/python
PATH="${SQUEAL_NODE%/*}:$UV_PROJECT_ENVIRONMENT/bin:$PATH" cargo test --locked -p squeal-cli --test cli -- daemon::remote::asleep:: --ignored --test-threads=1
