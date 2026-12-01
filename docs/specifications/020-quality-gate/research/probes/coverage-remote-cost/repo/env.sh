# Throwaway probe environment: Node 26.13.0, a fake remote login reached by a fake ssh
# (the same script as test/runner-host/remote/providers/fake-ssh.ts), and XDG dirs of the probe's own.
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
P=/home/user/p
export XDG_CONFIG_HOME=$P/xdg/config XDG_STATE_HOME=$P/xdg/state XDG_CACHE_HOME=$P/xdg/cache XDG_RUNTIME_DIR=$P/xdg/run
mkdir -p $XDG_CONFIG_HOME/squeal $XDG_STATE_HOME $XDG_CACHE_HOME $XDG_RUNTIME_DIR && chmod 700 $XDG_RUNTIME_DIR
export PATH=$P/fake/bin:$PATH
unset CLAUDECODE CODEX_SESSION_ID PI_SESSION_ID OPENCODE_SESSION_ID ANTIGRAVITY_CONVERSATION_ID
S="node /home/user/plugin/dist/cli/squeal.mjs"
R=/home/user/repo
