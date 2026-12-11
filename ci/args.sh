# The arguments of `squeal ci select`, `ci proof` and `ci record`, read in
# shell as the CLI reads them (src/cli/ci-select-args.ts, ci-proof.ts,
# ci-record-args.ts), for a fallback that runs without Squeal (spec 018 D42,
# ci/fallback.sh, review 0.1.789 S2): a usage error the CLI exits 2 on
# exits 2 here too, with the same message and usage line, before any
# output. Sourced by ci/lib.sh; shell builtins only. test/ci-action/
# fallback.test.ts runs each refusal through both and compares them.

squeal_ci_select_usage='usage: squeal ci select [--base <ref>] [--to <commit>] [--export <file|ref>]... [--runner <name>] [--project <name>]... [--target-node <ver>] [--target-platform <os>] [--target-arch <arch>] [--match-runner-env] [--format json|list|args] [-z] [--relative-to-cwd] [--out <file>] [--shards <n> | --target-seconds <s> [--max-shards <n>]] [--shard <i>/<n>] [--github-output]'
squeal_ci_proof_usage='usage: squeal ci proof [--head <commit>] --against <commit>... [--ignore <glob>...] [--no-config-ignore] [--export <file|ref>...] [--json] [--github-output] [--exit-code]'
squeal_ci_record_usage='usage: squeal ci record [--out <dir>] [--shard <i>/<n>] [--select <manifest> [--project <name>]...] -- <command> [args...]'

# Sets squeal_ci_usage to a usage error and returns 1.
squeal_ci_usage_error() {
  squeal_ci_usage=$1
  return 1
}

# Whether $1 is option $2.. or `option=value`: sets squeal_ci_name, and
# squeal_ci_value with squeal_ci_inline=1 for the `=` form.
squeal_ci_match() {
  squeal_ci_arg=$1
  shift
  for squeal_ci_o in "$@"; do
    case $squeal_ci_arg in
      "$squeal_ci_o")
        squeal_ci_name=$squeal_ci_o squeal_ci_inline= squeal_ci_value=
        return 0
        ;;
      "$squeal_ci_o"=*)
        squeal_ci_name=$squeal_ci_o squeal_ci_inline=1 squeal_ci_value=${squeal_ci_arg#*=}
        return 0
        ;;
    esac
  done
  return 1
}

# $1 without leading zeros, `0` when nothing is left; digits only, else empty.
squeal_ci_number() {
  case $1 in
    '' | *[!0-9]*) return 1 ;;
  esac
  squeal_ci_num=$1
  while :; do
    case $squeal_ci_num in
      0?*) squeal_ci_num=${squeal_ci_num#0} ;;
      *) break ;;
    esac
  done
  printf '%s' "$squeal_ci_num"
}

# Prints $1 as a whole number from 1 (`/^\d+$/`, at least 1), or fails.
squeal_ci_positive() {
  squeal_ci_n=$(squeal_ci_number "$1") || return 1
  [ "$squeal_ci_n" != 0 ] || return 1
  printf '%s' "$squeal_ci_n"
}

# 0 when $1 is a number above 0 (`/^\d+(?:\.\d+)?$/`).
squeal_ci_seconds() {
  case $1 in
    *.*) squeal_ci_int=${1%%.*} squeal_ci_frac=${1#*.} ;;
    *) squeal_ci_int=$1 squeal_ci_frac=0 ;;
  esac
  squeal_ci_number "$squeal_ci_int" >/dev/null || return 1
  squeal_ci_number "$squeal_ci_frac" >/dev/null || return 1
  case $squeal_ci_int$squeal_ci_frac in
    *[1-9]*) return 0 ;;
  esac
  return 1
}

# `squeal ci select`'s arguments ("$@" after `ci select`), as parseSelect
# reads them: sets squeal_ci_shards (D38's count for a full plan),
# squeal_ci_pick (i of `--shard i/n`, empty without), squeal_ci_out,
# squeal_ci_format and squeal_ci_gh; or returns 1 with squeal_ci_usage.
squeal_ci_select_args() {
  squeal_ci_fixed= squeal_ci_target= squeal_ci_max= squeal_ci_shard= squeal_ci_runner=
  squeal_ci_out= squeal_ci_format= squeal_ci_gh= squeal_ci_z= squeal_ci_relative=
  squeal_ci_seen=' ' squeal_ci_twice=' '
  while [ $# -gt 0 ]; do
    if squeal_ci_match "$1" --base --to --export --runner --project --target-node \
      --target-platform --target-arch --format --out --shards --target-seconds \
      --max-shards --shard; then
      if [ -z "$squeal_ci_inline" ] && [ $# -gt 1 ]; then
        squeal_ci_value=$2
        shift
      fi
      case $squeal_ci_value in
        '' | --*) squeal_ci_usage_error "$squeal_ci_name takes a value" || return 1 ;;
      esac
      case $squeal_ci_seen in
        *" $squeal_ci_name "*) squeal_ci_twice="$squeal_ci_twice$squeal_ci_name " ;;
        *) squeal_ci_seen="$squeal_ci_seen$squeal_ci_name " ;;
      esac
      case $squeal_ci_name in
        --runner) squeal_ci_runner=$squeal_ci_value ;;
        --format) squeal_ci_format=$squeal_ci_value ;;
        --out) squeal_ci_out=$squeal_ci_value ;;
        --shards) squeal_ci_fixed=$squeal_ci_value ;;
        --target-seconds) squeal_ci_target=$squeal_ci_value ;;
        --max-shards) squeal_ci_max=$squeal_ci_value ;;
        --shard) squeal_ci_shard=$squeal_ci_value ;;
      esac
    else
      case $1 in
        --match-runner-env) ;;
        -z) squeal_ci_z=1 ;;
        --relative-to-cwd) squeal_ci_relative=1 ;;
        --github-output) squeal_ci_gh=1 ;;
        *) squeal_ci_usage_error "unknown argument \"$1\"" || return 1 ;;
      esac
    fi
    shift
  done
  for squeal_ci_o in --base --to --runner --target-node --target-platform --target-arch \
    --format --out --shards --target-seconds --max-shards --shard; do
    case $squeal_ci_twice in
      *" $squeal_ci_o "*) squeal_ci_usage_error "$squeal_ci_o is given more than once" || return 1 ;;
    esac
  done
  squeal_ci_select_format && squeal_ci_select_shards
}

# parseSelect's `formatOf`.
squeal_ci_select_format() {
  case ${squeal_ci_format:=json} in
    json | list | args) ;;
    *) squeal_ci_usage_error "--format $squeal_ci_format: use json, list or args" || return 1 ;;
  esac
  if [ -n "$squeal_ci_z" ] && [ "$squeal_ci_format" = json ]; then
    squeal_ci_usage_error "-z needs --format list or args" || return 1
  fi
  if [ -n "$squeal_ci_relative" ] && [ "$squeal_ci_format" != list ]; then
    squeal_ci_usage_error "--relative-to-cwd needs --format list" || return 1
  fi
  if [ "$squeal_ci_format" = args ] && [ "$squeal_ci_runner" = vitest ]; then
    squeal_ci_usage_error "--format args refuses vitest: run the manifest with squeal ci record --select <manifest>" || return 1
  fi
  return 0
}

# parseSelect's `shardRequest` and `shardPick`, then D38's count for a full
# plan and the refusal of a `--shard` count the plan does not have.
squeal_ci_select_shards() {
  if [ -n "$squeal_ci_fixed" ] && [ -n "$squeal_ci_target" ]; then
    squeal_ci_usage_error "--shards and --target-seconds exclude each other" || return 1
  fi
  if [ -n "$squeal_ci_max" ] && [ -z "$squeal_ci_target" ]; then
    squeal_ci_usage_error "--max-shards needs --target-seconds" || return 1
  fi
  if [ -n "$squeal_ci_fixed" ]; then
    squeal_ci_fixed=$(squeal_ci_positive "$squeal_ci_fixed") ||
      squeal_ci_usage_error "--shards takes a whole number from 1" || return 1
  fi
  if [ -n "$squeal_ci_target" ]; then
    squeal_ci_seconds "$squeal_ci_target" ||
      squeal_ci_usage_error "--target-seconds takes a number above 0" || return 1
    squeal_ci_max=$(squeal_ci_positive "${squeal_ci_max:-8}") ||
      squeal_ci_usage_error "--max-shards takes a whole number from 1" || return 1
  fi
  squeal_ci_pick= squeal_ci_of=
  if [ -n "$squeal_ci_shard" ]; then
    squeal_ci_bad="--shard $squeal_ci_shard: write <i>/<n> with 1 <= i <= n"
    case $squeal_ci_shard in
      */*/* | */) squeal_ci_usage_error "$squeal_ci_bad" || return 1 ;;
      */*) ;;
      *) squeal_ci_usage_error "$squeal_ci_bad" || return 1 ;;
    esac
    squeal_ci_pick=$(squeal_ci_positive "${squeal_ci_shard%%/*}") &&
      squeal_ci_of=$(squeal_ci_positive "${squeal_ci_shard#*/}") &&
      [ "$squeal_ci_pick" -le "$squeal_ci_of" ] ||
      squeal_ci_usage_error "$squeal_ci_bad" || return 1
    if [ -n "$squeal_ci_fixed" ] && [ "$squeal_ci_of" -ne "$squeal_ci_fixed" ]; then
      squeal_ci_usage_error "--shard $squeal_ci_shard disagrees with --shards $squeal_ci_fixed" || return 1
    fi
  fi
  if [ -n "$squeal_ci_fixed" ]; then
    squeal_ci_shards=$squeal_ci_fixed
  elif [ -n "$squeal_ci_target" ]; then
    squeal_ci_shards=$squeal_ci_max
  else
    squeal_ci_shards=${squeal_ci_of:-1}
  fi
  if [ -n "$squeal_ci_of" ] && [ "$squeal_ci_of" -ne "$squeal_ci_shards" ]; then
    squeal_ci_usage_error "--shard $squeal_ci_pick/$squeal_ci_of names $squeal_ci_of shards; the plan has $squeal_ci_shards" || return 1
  fi
  return 0
}

# `squeal ci proof`'s arguments ("$@" after `ci proof`), as parseProof reads
# them, `--ignore`'s globs as far as squeal_ci_glob_problem can tell: sets
# squeal_ci_gh and squeal_ci_exit; or returns 1 with squeal_ci_usage.
squeal_ci_proof_args() {
  squeal_ci_gh= squeal_ci_exit= squeal_ci_heads=0 squeal_ci_against=0 squeal_ci_ignore=
  while [ $# -gt 0 ]; do
    if squeal_ci_match "$1" --head --against --ignore --export; then
      if [ -z "$squeal_ci_inline" ] && [ $# -gt 1 ]; then
        squeal_ci_value=$2
        shift
      fi
      case $squeal_ci_value in
        '' | --*) squeal_ci_usage_error "$squeal_ci_name takes a value" || return 1 ;;
      esac
      case $squeal_ci_name in
        --head) squeal_ci_heads=$((squeal_ci_heads + 1)) ;;
        --against) squeal_ci_against=$((squeal_ci_against + 1)) ;;
        --ignore)
          [ -n "$squeal_ci_ignore" ] || ! squeal_ci_glob_problem "$squeal_ci_value" ||
            squeal_ci_ignore="--ignore: has a glob Squeal cannot use: squeal: $squeal_ci_glob"
          ;;
      esac
    else
      case $1 in
        --json | --no-config-ignore) ;;
        --github-output) squeal_ci_gh=1 ;;
        --exit-code) squeal_ci_exit=1 ;;
        *) squeal_ci_usage_error "unknown argument \"$1\"" || return 1 ;;
      esac
    fi
    shift
  done
  [ "$squeal_ci_heads" -le 1 ] || squeal_ci_usage_error "--head is given more than once" || return 1
  [ "$squeal_ci_against" -gt 0 ] || squeal_ci_usage_error "names no --against commit" || return 1
  [ -z "$squeal_ci_ignore" ] || squeal_ci_usage_error "$squeal_ci_ignore" || return 1
  return 0
}

# 0 with squeal_ci_glob set to compileInputGlob's error (src/core/keys/
# glob.ts) when D35 glob $1 is one Squeal refuses for a reason a shell can
# tell (review 0.1.789-r2 N2): a bare `!`, `!!`, an absolute path, an
# unclosed `[`. 1 otherwise, including what only Squeal can tell (an
# unclosed `{`, a `[` after a `{`): the fallback still proves nothing.
squeal_ci_glob_problem() {
  squeal_ci_g=$1
  case $squeal_ci_g in
    '!')
      squeal_ci_glob="negated input glob names no path: !"
      return 0
      ;;
    '!!'*)
      squeal_ci_glob="negated input glob is not supported: ${squeal_ci_g#!}"
      return 0
      ;;
    '!'*) squeal_ci_g=${squeal_ci_g#!} ;;
  esac
  case $squeal_ci_g in
    /*)
      squeal_ci_glob="input glob must be relative: $squeal_ci_g"
      return 0
      ;;
  esac
  # globToRegExp's compile: a class runs from `[` to the first `]` at
  # least two characters on; `./` is dropped before it reads.
  squeal_ci_rest=${squeal_ci_g#./}
  while :; do
    case $squeal_ci_rest in
      *'['*) ;;
      *) return 1 ;;
    esac
    case ${squeal_ci_rest%%'['*} in
      *'{'*) return 1 ;;
    esac
    squeal_ci_rest=${squeal_ci_rest#*'['}
    squeal_ci_after=${squeal_ci_rest#?}
    if [ -n "$squeal_ci_rest" ]; then
      case $squeal_ci_after in
        *']'*)
          squeal_ci_rest=${squeal_ci_after#*']'}
          continue
          ;;
      esac
    fi
    squeal_ci_glob="unclosed [ in input glob: $squeal_ci_g"
    return 0
  done
}

# `squeal ci record`'s arguments ("$@" after `ci record`), as parseRecord
# reads them, but for `--shard`'s count against the manifest, which only
# Squeal reads: sets squeal_ci_command to the index of the command's first
# word in "$@" (1-based); or returns 1 with squeal_ci_usage.
squeal_ci_record_args() {
  squeal_ci_seen=' ' squeal_ci_twice=' ' squeal_ci_select= squeal_ci_shard= squeal_ci_projects=
  squeal_ci_at=1
  while [ $# -gt 0 ]; do
    if [ "$1" = -- ]; then
      [ $# -gt 1 ] || squeal_ci_usage_error "no command after --" || return 1
      squeal_ci_command=$((squeal_ci_at + 1))
      squeal_ci_record_rules
      return
    fi
    squeal_ci_match "$1" --out --select --shard --project ||
      squeal_ci_usage_error "unknown argument \"$1\"" || return 1
    if [ -z "$squeal_ci_inline" ] && [ $# -gt 1 ]; then
      squeal_ci_value=$2
      shift
      squeal_ci_at=$((squeal_ci_at + 1))
    fi
    case $squeal_ci_name in
      --out) squeal_ci_noun=directory ;;
      --select) squeal_ci_noun=manifest squeal_ci_select=1 ;;
      --shard) squeal_ci_noun=shard squeal_ci_shard=$squeal_ci_value ;;
      *) squeal_ci_noun=project squeal_ci_projects=1 ;;
    esac
    case $squeal_ci_value in
      '' | --*) squeal_ci_usage_error "$squeal_ci_name names no $squeal_ci_noun" || return 1 ;;
    esac
    case $squeal_ci_seen in
      *" $squeal_ci_name "*) squeal_ci_twice="$squeal_ci_twice$squeal_ci_name " ;;
      *) squeal_ci_seen="$squeal_ci_seen$squeal_ci_name " ;;
    esac
    shift
    squeal_ci_at=$((squeal_ci_at + 1))
  done
  squeal_ci_usage_error "no command: put it after --"
}

# parseRecord's `withCommand`.
squeal_ci_record_rules() {
  for squeal_ci_o in --out --select --shard; do
    case $squeal_ci_twice in
      *" $squeal_ci_o "*) squeal_ci_usage_error "$squeal_ci_o is given more than once" || return 1 ;;
    esac
  done
  # Row 018-98: `--shard` without `--select` labels the parts; `--project` still needs the manifest.
  if [ -z "$squeal_ci_select" ] && [ -n "$squeal_ci_projects" ]; then
    squeal_ci_usage_error "--project filters a --select manifest: name it" || return 1
  fi
  [ -n "$squeal_ci_shard" ] || return 0
  squeal_ci_bad="--shard $squeal_ci_shard: write <i>/<n> with 1 <= i <= n"
  case $squeal_ci_shard in
    */*/*) squeal_ci_usage_error "$squeal_ci_bad" || return 1 ;;
  esac
  squeal_ci_i=$(squeal_ci_number "${squeal_ci_shard%%/*}") &&
    squeal_ci_n=$(squeal_ci_number "${squeal_ci_shard#*/}") &&
    case $squeal_ci_shard in */*) true ;; *) false ;; esac &&
    [ "$squeal_ci_i" -ge 1 ] && [ "$squeal_ci_i" -le "$squeal_ci_n" ] ||
    squeal_ci_usage_error "$squeal_ci_bad" || return 1
  return 0
}
