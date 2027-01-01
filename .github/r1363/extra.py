from check import *
import socket,signal,getpass,shlex
class LocalServer:
 def __init__(s,x):
  d=x.d;s.d=d
  with socket.socket() as sock:
   sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
  for name in ['host','client']:sp.run(['ssh-keygen','-q','-t','ed25519','-N','','-f',str(d/name)],check=True)
  (d/'known').write_text(f'[127.0.0.1]:{port} '+(d/'host.pub').read_text())
  (d/'sshd_config').write_text(f'''ListenAddress 127.0.0.1
Port {port}
HostKey {d}/host
PidFile {d}/server.pid
AuthorizedKeysFile {d}/client.pub
AllowUsers {getpass.getuser()}
PasswordAuthentication no
KbdInteractiveAuthentication no
DisableForwarding yes
ForceCommand {d}/guestcommand
''')
  g=d/'guestcommand';g.write_text(f'''#!/bin/sh
export PATH={shlex.quote(x.env['PATH'])} HOME={d}/guest TMPDIR={d} XDG_RUNTIME_DIR={d}/guest
cd "$HOME"
case "$SSH_ORIGINAL_COMMAND" in *" runner-host "*) exec /usr/bin/python3 {T}/r1363/wire.py {d} "$SSH_ORIGINAL_COMMAND";; esac
exec sh -c "$SSH_ORIGINAL_COMMAND"
''');g.chmod(0o755);(d/'guest').mkdir()
  (d/'ssh_config').write_text(f'''Host fake
 HostName 127.0.0.1
 Port {port}
 IdentitiesOnly yes
 IdentityFile {d}/client
 UserKnownHostsFile {d}/known
 StrictHostKeyChecking yes
''')
  (d/'ssh').write_text(f'#!/bin/sh\nexec /usr/bin/ssh -F {d}/ssh_config "$@"\n');s.frozen=[]
  s.server=sp.Popen(['/usr/sbin/sshd','-D','-e','-f',str(d/'sshd_config')],stderr=(d/'srv.log').open('w'))
  try:
   wait(lambda:(d/'server.pid').exists(),3)
   z=sp.run([d/'ssh','fake','true'],env=x.env,capture_output=True,timeout=6);assert z.returncode==0,z.stderr
  except Exception:log('server error',(d/'srv.log').read_text()[-500:]);s.end();raise
 def freeze(s):
  def descendants(pid):
   ids=[pid]
   try:
    for child in P(f'/proc/{pid}/task/{pid}/children').read_text().split():
     if P(f'/proc/{child}/comm').read_text().startswith('sshd'):ids+=descendants(int(child))
   except OSError:pass
   return ids
  s.frozen=descendants(s.server.pid);assert len(s.frozen)>=2,s.frozen
  for pid in s.frozen:os.kill(pid,signal.SIGSTOP)
 def thaw(s):
  for pid in s.frozen:
   try:os.kill(pid,signal.SIGCONT)
   except ProcessLookupError:pass
  s.frozen=[]
 def end(s):
  s.thaw();s.server.terminate();s.server.wait(timeout=5)
def extra(kind):
 x=Trial('head');log('EXTRA',kind);server=None
 try:
  if kind=='freeze':server=LocalServer(x)
  x.warm();k='send' if kind=='stop-send' else 'install';x.slow(k);wait(lambda:x.started(k),14)
  if server:
   sleep(5);at=ms();put(x.a/'b.test.mjs',x.body('offline',True));server.freeze();detected=None
   try:
    while ms()-at<34000:
     if not detected and 'unreachable' in str(x.summary()):detected=ms()-at;log('DETECTED',detected,x.summary(),x.cli('status','--full')[1][:700])
     sleep(.22)
   finally:server.thaw()
   wait(lambda:x.current(at),100);log('RECOVERY',ms()-at,x.current(at),x.transitions(),x.summary(),x.wire().count('open'));assert detected and detected<32000 and x.current(at)[0][1]=='fail'
  else:
   sleep(1);t=ms();rc,msg=x.cli('stop');elapsed=ms()-t;sleep(1);log(kind,rc,elapsed,msg[:320],x.processes(),x.summary(),x.wire()[-14:]);assert not rc and elapsed<6500
  return True
 except Exception:traceback.print_exc();x.dump();return False
 finally:
  if server:server.thaw()
  if kind=='freeze':x.stop()
  if server:server.end()
  sleep(.45);log('remaining',kind,x.processes())
if __name__=='__main__':assert all([extra(k) for k in ['freeze','stop-install','stop-send']])
