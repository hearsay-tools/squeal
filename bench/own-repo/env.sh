# . env.sh <S|B>: one side's own user, nothing taken over from the runner's environment
D=/home/user/$1
clean() { env -i GIT_NO_REPLACE_OBJECTS=1 USER=user LOGNAME=user LANG=C.UTF-8 SHELL=/bin/bash TERM=dumb HOME=$D/home XDG_RUNTIME_DIR=$D/run \
  XDG_CONFIG_HOME=$D/home/.config XDG_DATA_HOME=$D/home/.local/share XDG_CACHE_HOME=$D/home/.cache XDG_STATE_HOME=$D/home/.local/state \
  PATH=$D/home/.local/bin:/home/user/n/bin:/usr/bin:/bin UV_PYTHON_INSTALL_DIR=/home/user/python npm_config_store_dir=/home/user/pstore \
  PILOT="${PILOT:-}" DEADLINE="${DEADLINE:-0}" CASES="${CASES:-}" SERIES="${SERIES:-}" STARTS="${STARTS:-}" WHO="${WHO:-}" "$@"; }
