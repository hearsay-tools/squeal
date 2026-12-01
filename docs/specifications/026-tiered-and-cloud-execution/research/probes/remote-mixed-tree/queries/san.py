import os,sys,re
HOME=os.path.expanduser('~')
# The remote login's home, as the provider's image names it.
REMOTE_HOME=os.sep+os.path.join('home','node')
# Rewrites a log for the repository: home as ~, the remote's home as ~remote, no provider address.
for l in sys.stdin:
    l=l.replace(HOME,'~').replace(REMOTE_HOME,'~remote')
    l=re.sub(r'node@([a-z0-9]+)\.agent37\.app','node@\\1.<provider-host>',l)
    l=re.sub(r'[a-z0-9]+-\d+\.agent37\.app','<tunnel-host>',l)
    l=re.sub(r'/run/user/\d+/','/run/user/<uid>/',l)
    l=re.sub(r'~/projects/(?!squeal)[^ ]+','<another project>',l)
    sys.stdout.write(l)
