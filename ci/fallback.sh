# What `squeal ci select` and `squeal ci proof` leave when Squeal cannot run
# or fails (spec 018 D42), sourced by ci/lib.sh. Shell builtins only, no
# node: a pass-through can have no node at all. Each writes what the
# workflow reads of the real command, so the job goes on as if Squeal said
# "run everything" or "not proven".

# Sets squeal_ci_usage to a usage error and returns 1.
squeal_ci_usage_error() {
  squeal_ci_usage=$1
  return 1
}

# 0 when $1 is a whole number from 1.
squeal_ci_positive() {
  case $1 in
    '' | 0* | *[!0-9]*) return 1 ;;
  esac
  return 0
}

# Reads `squeal ci select`'s arguments ("$@", after `ci select`) as far as
# the fallback needs them: squeal_ci_shards (D38's full-plan count),
# squeal_ci_pick (shard i of `--shard i/n`, empty without), squeal_ci_out,
# squeal_ci_format and squeal_ci_gh. Returns 1 with squeal_ci_usage set on
# a usage error the CLI would refuse with exit 2 too.
squeal_ci_select_args() {
  squeal_ci_fixed= squeal_ci_target= squeal_ci_max= squeal_ci_shard=
  squeal_ci_out= squeal_ci_format=json squeal_ci_gh=
  while [ $# -gt 0 ]; do
    squeal_ci_name=$1 squeal_ci_value=
    case $1 in
      --shards=* | --target-seconds=* | --max-shards=* | --shard=* | --out=* | --format=*)
        squeal_ci_name=${1%%=*} squeal_ci_value=${1#*=}
        ;;
      --shards | --target-seconds | --max-shards | --shard | --out | --format)
        squeal_ci_value=${2-}
        [ $# -gt 1 ] && shift
        ;;
      --github-output) squeal_ci_gh=1 ;;
    esac
    case $squeal_ci_name in
      --shards | --target-seconds | --max-shards | --shard | --out | --format)
        case $squeal_ci_value in
          '' | --*) squeal_ci_usage_error "$squeal_ci_name takes a value"; return 1 ;;
        esac
        ;;
    esac
    case $squeal_ci_name in
      --shards) squeal_ci_fixed=$squeal_ci_value ;;
      --target-seconds) squeal_ci_target=$squeal_ci_value ;;
      --max-shards) squeal_ci_max=$squeal_ci_value ;;
      --shard) squeal_ci_shard=$squeal_ci_value ;;
      --out) squeal_ci_out=$squeal_ci_value ;;
      --format) squeal_ci_format=$squeal_ci_value ;;
    esac
    shift
  done
  if [ -n "$squeal_ci_fixed" ] && [ -n "$squeal_ci_target" ]; then
    squeal_ci_usage_error "--shards and --target-seconds exclude each other"
    return 1
  fi
  if [ -n "$squeal_ci_max" ] && [ -z "$squeal_ci_target" ]; then
    squeal_ci_usage_error "--max-shards needs --target-seconds"
    return 1
  fi
  if [ -n "$squeal_ci_fixed" ] && ! squeal_ci_positive "$squeal_ci_fixed"; then
    squeal_ci_usage_error "--shards takes a whole number from 1"
    return 1
  fi
  if [ -n "$squeal_ci_max" ] && ! squeal_ci_positive "$squeal_ci_max"; then
    squeal_ci_usage_error "--max-shards takes a whole number from 1"
    return 1
  fi
  # D38: --shards, else --max-shards or 8 with --target-seconds, else 1;
  # a lone --shard i/n names n, as the CLI reads it.
  squeal_ci_pick= squeal_ci_of=
  if [ -n "$squeal_ci_shard" ]; then
    squeal_ci_pick=${squeal_ci_shard%%/*} squeal_ci_of=${squeal_ci_shard#*/}
    if ! squeal_ci_positive "$squeal_ci_pick" || ! squeal_ci_positive "$squeal_ci_of" ||
      [ "$squeal_ci_pick" -gt "$squeal_ci_of" ]; then
      squeal_ci_usage_error "--shard $squeal_ci_shard: write <i>/<n> with 1 <= i <= n"
      return 1
    fi
  fi
  if [ -n "$squeal_ci_of" ] && [ -n "$squeal_ci_fixed" ] && [ "$squeal_ci_of" -ne "$squeal_ci_fixed" ]; then
    squeal_ci_usage_error "--shard $squeal_ci_shard disagrees with --shards $squeal_ci_fixed"
    return 1
  fi
  if [ -n "$squeal_ci_fixed" ]; then
    squeal_ci_shards=$squeal_ci_fixed
  elif [ -n "$squeal_ci_target" ]; then
    squeal_ci_shards=${squeal_ci_max:-8}
  else
    squeal_ci_shards=${squeal_ci_of:-1}
  fi
  if [ -n "$squeal_ci_of" ] && [ "$squeal_ci_of" -ne "$squeal_ci_shards" ]; then
    squeal_ci_usage_error "--shard $squeal_ci_shard names $squeal_ci_of shards; the plan has $squeal_ci_shards"
    return 1
  fi
  return 0
}

# A `squeal-select/1` full plan with no files, as `squeal ci select` writes
# one it could not make (`fullPlan` in src/cli/ci-select.ts), for reason $1
# (no characters JSON escapes); only shard $squeal_ci_pick when one is picked.
squeal_ci_full_plan() {
  printf '{\n  "format": "squeal-select/1",\n  "to": {\n    "commit": null\n  },\n'
  printf '  "exports": [],\n  "full": true,\n  "reasons": [\n    "%s"\n  ],\n' "$1"
  printf '  "projects": [],\n  "shards": ['
  squeal_ci_i=1 squeal_ci_sep=
  while [ "$squeal_ci_i" -le "$squeal_ci_shards" ]; do
    if [ -z "$squeal_ci_pick" ] || [ "$squeal_ci_pick" -eq "$squeal_ci_i" ]; then
      printf '%s\n    {\n      "index": %s,\n      "count": %s,\n' "$squeal_ci_sep" "$squeal_ci_i" "$squeal_ci_shards"
      printf '      "estimatedMs": 0,\n      "files": []\n    }'
      squeal_ci_sep=,
    fi
    squeal_ci_i=$((squeal_ci_i + 1))
  done
  printf '\n  ]\n}\n'
}

# D38's `$GITHUB_OUTPUT` keys of a full plan with $squeal_ci_shards shards.
squeal_ci_select_outputs() {
  if [ -z "${GITHUB_OUTPUT-}" ]; then
    echo "squeal ci select: --github-output: GITHUB_OUTPUT is not set; wrote no outputs" >&2
    return
  fi
  squeal_ci_list=1 squeal_ci_i=2
  while [ "$squeal_ci_i" -le "$squeal_ci_shards" ]; do
    squeal_ci_list=$squeal_ci_list,$squeal_ci_i
    squeal_ci_i=$((squeal_ci_i + 1))
  done
  {
    printf 'full=true\nselected_count=0\nshard_count=%s\n' "$squeal_ci_shards"
    printf 'matrix={"shard":[%s]}\nexport_commits=\n' "$squeal_ci_list"
  } >>"$GITHUB_OUTPUT" 2>/dev/null ||
    echo "squeal ci select: --github-output: cannot append to $GITHUB_OUTPUT" >&2
}

# D42: `squeal ci select` ("$@" from `ci`) without a plan from Squeal: warns
# with $1 (why) and $2 (the reason the manifest names), writes every
# `$GITHUB_OUTPUT` key of a full plan with --github-output, the full manifest
# to --out or stdout (with --format list or args: no path, as the CLI prints
# for a full plan), and exits 0. A usage error exits 2.
squeal_ci_select_full() {
  squeal_ci_why=$1 squeal_ci_reason=$2
  shift 4
  if ! squeal_ci_select_args "$@"; then
    squeal_ci_warn "$squeal_ci_why"
    echo "squeal ci select: $squeal_ci_usage" >&2
    exit 2
  fi
  squeal_ci_warn "$squeal_ci_why The plan is full: run the runner's full command ($squeal_ci_shards shard(s))."
  [ -n "$squeal_ci_gh" ] && squeal_ci_select_outputs
  # `--format list` and `args` of a full plan name no file: the runner's full
  # command runs, as `full=true` says.
  if [ "$squeal_ci_format" != json ]; then
    if [ -n "$squeal_ci_out" ]; then
      : >"$squeal_ci_out" || echo "squeal ci select: cannot write $squeal_ci_out" >&2
    fi
  elif [ -n "$squeal_ci_out" ]; then
    squeal_ci_full_plan "$squeal_ci_reason" >"$squeal_ci_out" ||
      echo "squeal ci select: cannot write $squeal_ci_out" >&2
  else
    squeal_ci_full_plan "$squeal_ci_reason"
  fi
  exit 0
}

# 0 when `squeal ci proof`'s arguments ("$@") hold option $1.
squeal_ci_has() {
  squeal_ci_flag=$1
  shift
  for squeal_ci_a in "$@"; do
    [ "$squeal_ci_a" = -- ] && return 1
    [ "$squeal_ci_a" = "$squeal_ci_flag" ] && return 0
  done
  return 1
}

# D42: `squeal ci proof` ("$@" from `ci`) without a proof from Squeal: warns
# with $1, writes `proven=false`, `matched_commit=` and `diff_count=0` with
# --github-output, and exits 0, or 1 with --exit-code.
squeal_ci_proof_none() {
  squeal_ci_why=$1
  shift 3
  squeal_ci_warn "$squeal_ci_why Nothing is proven: run the full suite."
  if squeal_ci_has --github-output "$@"; then
    if [ -z "${GITHUB_OUTPUT-}" ]; then
      echo "squeal ci proof: --github-output: GITHUB_OUTPUT is not set; wrote no outputs" >&2
    else
      printf 'proven=false\nmatched_commit=\ndiff_count=0\n' >>"$GITHUB_OUTPUT" 2>/dev/null ||
        echo "squeal ci proof: --github-output: cannot append to $GITHUB_OUTPUT" >&2
    fi
  fi
  if squeal_ci_has --exit-code "$@"; then exit 1; fi
  exit 0
}

# The number of lines in file $1; 0 when it cannot be read.
squeal_ci_count_lines() {
  squeal_ci_n=0
  if [ -r "$1" ]; then
    while IFS= read -r squeal_ci_l || [ -n "$squeal_ci_l" ]; do
      squeal_ci_n=$((squeal_ci_n + 1))
    done <"$1"
  fi
  printf '%s' "$squeal_ci_n"
}

# 0 when file $1 holds a `proven=` line after its first $2 lines.
squeal_ci_proven_after() {
  [ -r "$1" ] || return 1
  squeal_ci_n=0
  while IFS= read -r squeal_ci_l || [ -n "$squeal_ci_l" ]; do
    squeal_ci_n=$((squeal_ci_n + 1))
    [ "$squeal_ci_n" -gt "$2" ] && case $squeal_ci_l in proven=*) return 0 ;; esac
  done <"$1"
  return 1
}
