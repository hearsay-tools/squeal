# What `squeal ci select` and `squeal ci proof` leave when Squeal cannot run
# or fails (spec 018 D42), sourced by ci/lib.sh. Shell builtins only, no
# node: a pass-through can have no node at all. Each writes what the
# workflow reads of the real command, so the job goes on as if Squeal said
# "run everything" or "not proven". Their arguments are read by ci/args.sh,
# which refuses what the CLI refuses.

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
# Sets squeal_ci_target to `$1` folded the way the CLI's path.resolve
# folds it, kept relative when it is (a variable, not printed: command
# substitution would strip a filename's trailing newlines): empty and `.` segments and trailing slashes dropped, `..` removing
# the segment before it (at the root it stays the root). Builtins only.
squeal_ci_normalize() {
  squeal_ci_np=$1 squeal_ci_nr= squeal_ci_ns=
  case $squeal_ci_np in /*) squeal_ci_nr=/ ;; esac
  while [ -n "$squeal_ci_np" ]; do
    case $squeal_ci_np in
      */*) squeal_ci_seg=${squeal_ci_np%%/*} squeal_ci_np=${squeal_ci_np#*/} ;;
      *) squeal_ci_seg=$squeal_ci_np squeal_ci_np= ;;
    esac
    case $squeal_ci_seg in
      '' | .) ;;
      ..)
        if [ -z "$squeal_ci_ns" ]; then
          [ -z "$squeal_ci_nr" ] && squeal_ci_ns=..
        elif [ "${squeal_ci_ns##*/}" = .. ]; then
          squeal_ci_ns=$squeal_ci_ns/..
        else
          case $squeal_ci_ns in
            */*) squeal_ci_ns=${squeal_ci_ns%/*} ;;
            *) squeal_ci_ns= ;;
          esac
        fi
        ;;
      *) squeal_ci_ns=${squeal_ci_ns:+$squeal_ci_ns/}$squeal_ci_seg ;;
    esac
  done
  if [ -n "$squeal_ci_ns" ]; then
    squeal_ci_target=$squeal_ci_nr$squeal_ci_ns
  else
    squeal_ci_target=${squeal_ci_nr:-.}
  fi
}

squeal_ci_select_full() {
  squeal_ci_why=$1 squeal_ci_reason=$2
  shift 4
  if ! squeal_ci_select_args "$@"; then
    squeal_ci_warn "$squeal_ci_why"
    printf 'squeal ci select: %s\n%s\n' "$squeal_ci_usage" "$squeal_ci_select_usage" >&2
    exit 2
  fi
  squeal_ci_warn "$squeal_ci_why The plan is full: run the runner's full command ($squeal_ci_shards shard(s))."
  [ -n "$squeal_ci_gh" ] && squeal_ci_select_outputs
  # Like the CLI, `--out` names the path it resolves to (no trailing slash,
  # `.` and `..` folded), and a directory that does not exist is created.
  # Creating it needs `mkdir`; without it the write below warns, as before.
  squeal_ci_target=
  if [ -n "$squeal_ci_out" ]; then
    squeal_ci_normalize "$squeal_ci_out"
    case $squeal_ci_target in
      /*/*) mkdir -p -- "${squeal_ci_target%/*}" 2>/dev/null || : ;;
      /*) ;;
      */*) mkdir -p -- "${squeal_ci_target%/*}" 2>/dev/null || : ;;
    esac
  fi
  # `--format list` and `args` of a full plan name no file: the runner's full
  # command runs, as `full=true` says.
  if [ "$squeal_ci_format" != json ]; then
    # `printf`, not `:`: a failed redirection of a special builtin such as
    # `:` ends a POSIX shell before the warning.
    if [ -n "$squeal_ci_out" ]; then
      printf '' 2>/dev/null >"$squeal_ci_target" ||
        echo "squeal ci select: cannot write $squeal_ci_out" >&2
    fi
  elif [ -n "$squeal_ci_out" ]; then
    squeal_ci_full_plan "$squeal_ci_reason" 2>/dev/null >"$squeal_ci_target" ||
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
# --github-output, and exits 0, or 1 with --exit-code. A usage error exits 2.
squeal_ci_proof_none() {
  squeal_ci_why=$1
  shift 3
  if ! squeal_ci_proof_args "$@"; then
    squeal_ci_warn "$squeal_ci_why"
    printf 'squeal ci proof: %s\n%s\n' "$squeal_ci_usage" "$squeal_ci_proof_usage" >&2
    exit 2
  fi
  squeal_ci_warn "$squeal_ci_why Nothing is proven: run the full suite."
  if [ -n "$squeal_ci_gh" ]; then
    if [ -z "${GITHUB_OUTPUT-}" ]; then
      echo "squeal ci proof: --github-output: GITHUB_OUTPUT is not set; wrote no outputs" >&2
    else
      printf 'proven=false\nmatched_commit=\ndiff_count=0\n' >>"$GITHUB_OUTPUT" 2>/dev/null ||
        echo "squeal ci proof: --github-output: cannot append to $GITHUB_OUTPUT" >&2
    fi
  fi
  if [ -n "$squeal_ci_exit" ]; then exit 1; fi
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
