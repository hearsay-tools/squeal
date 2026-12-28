#!/bin/bash
# root in the container: sshd for `guest`, the key of `host`, the shared folder for gates and witnesses
set -e
cp -r /art/stable/. /opt/stable/
ssh-keygen -A >/dev/null
install -d -o host -g host -m 700 /home/host/.ssh; install -d -o guest -g guest -m 700 /home/guest/.ssh
[ -f /home/host/.ssh/id ] || su host -c 'ssh-keygen -q -t ed25519 -N "" -f /home/host/.ssh/id'
install -o guest -g guest -m 600 /home/host/.ssh/id.pub /home/guest/.ssh/authorized_keys
install -d -m 1777 /gates
printf 'Port 22\nListenAddress 127.0.0.1\nHostKey /etc/ssh/ssh_host_ed25519_key\nPasswordAuthentication no\nPermitRootLogin no\nAllowUsers guest\nMaxStartups 200\nMaxSessions 200\nAcceptEnv none\n' > /etc/ssh/sshd_probe
/usr/sbin/sshd -f /etc/ssh/sshd_probe
exec sleep infinity
