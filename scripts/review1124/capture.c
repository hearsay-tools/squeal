/* Copy the locked original at RENAME_EXCHANGE entry, then let the unmodified
 * executable finish. The tracee cannot write between this copy and exchange. */
#include <sys/ptrace.h>
#include <sys/wait.h>
#include <sys/user.h>
#include <sys/syscall.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <string.h>
#include <fcntl.h>
#include <errno.h>
static void remote_string(pid_t p, unsigned long a, char *out, size_t cap) {
  for (size_t n=0;n+sizeof(long)<cap;n+=sizeof(long)) {
    long word=ptrace(PTRACE_PEEKDATA,p,a+n,0);
    memcpy(out+n,&word,sizeof word);
    if(memchr(&word,0,sizeof word))return;
  }
  out[cap-1]=0;
}
static int copy(const char *from,const char *to) {
  int in=open(from,O_RDONLY|O_NOFOLLOW),out=open(to,O_WRONLY|O_CREAT|O_TRUNC,0600);
  if(in<0||out<0)return -1;
  char buf[16384];ssize_t n;
  while((n=read(in,buf,sizeof buf))>0) {
    ssize_t pos=0,w;
    while(pos<n) {w=write(out,buf+pos,n-pos);if(w<=0)return -1;pos+=w;}
  }
  close(in);close(out);return n<0?-1:0;
}
int main(int argc,char **argv) {
  if(argc<4)return 2;
  int status,enter=1;
  pid_t p=fork();
  if(p==0) {ptrace(PTRACE_TRACEME,0,0,0);raise(SIGSTOP);execvp(argv[2],argv+2);_exit(127);}
  waitpid(p,&status,0);
  ptrace(PTRACE_SETOPTIONS,p,0,PTRACE_O_TRACESYSGOOD|PTRACE_O_EXITKILL);
  ptrace(PTRACE_SYSCALL,p,0,0);
  while(waitpid(p,&status,0)>0) {
    if(WIFEXITED(status))return WEXITSTATUS(status);
    if(WIFSIGNALED(status))return 128+WTERMSIG(status);
    int sig=WSTOPSIG(status);
    if(sig==(SIGTRAP|0x80)) {
      struct user_regs_struct r;ptrace(PTRACE_GETREGS,p,0,&r);
      if(enter&&r.orig_rax==SYS_renameat2&&r.r8==2) {
        char from[4096]={0},to[4096]={0};
        remote_string(p,r.rsi,from,sizeof from);remote_string(p,r.r10,to,sizeof to);
        if(strstr(from,"store.sqlite.corrupt-")&&strstr(to,"store.sqlite")) {
          int copied=copy(to,argv[1]);
          fprintf(stderr,"CAPTURE rc=%d archive=%s\n",copied,from);
          if(copied) {kill(p,SIGKILL);waitpid(p,&status,0);return 3;}
        }
      }
      enter=!enter;
      ptrace(PTRACE_SYSCALL,p,0,0);
    } else ptrace(PTRACE_SYSCALL,p,0,sig==SIGTRAP?0:sig);
  }
  return 3;
}
