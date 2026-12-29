/* Test-only Linux ptrace driver. Kill the tracee at a recovery syscall
 * boundary; the original product executable is never instrumented. */
#include <sys/ptrace.h>
#include <sys/wait.h>
#include <sys/user.h>
#include <sys/syscall.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <string.h>

static void remote_string(pid_t p, unsigned long a, char *out, size_t cap) {
  for (size_t n=0;n+sizeof(long)<cap;n+=sizeof(long)) {
    long word=ptrace(PTRACE_PEEKDATA,p,a+n,0);
    memcpy(out+n,&word,sizeof word);
    if (memchr(&word,0,sizeof word)) return;
  }
  out[cap-1]=0;
}
int main(int argc,char **argv) {
  if(argc<5) return 2;
  int wanted=atoi(argv[1]),phase=atoi(argv[2]), count=0,enter=1,status;
  pid_t p=fork();
  if(p==0) {
    ptrace(PTRACE_TRACEME,0,0,0); raise(SIGSTOP);
    execvp(argv[3],argv+3); _exit(127);
  }
  waitpid(p,&status,0);
  ptrace(PTRACE_SETOPTIONS,p,0,PTRACE_O_TRACESYSGOOD|PTRACE_O_EXITKILL);
  ptrace(PTRACE_SYSCALL,p,0,0);
  int matched=0;
  while(waitpid(p,&status,0)>0) {
    if(WIFEXITED(status)) return WEXITSTATUS(status);
    if(WIFSIGNALED(status)) return 128+WTERMSIG(status);
    int sig=WSTOPSIG(status);
    if(sig==(SIGTRAP|0x80)) {
      struct user_regs_struct r; ptrace(PTRACE_GETREGS,p,0,&r);
      if(enter) {
        matched=0;
        if(r.orig_rax==SYS_renameat2) {
          char a[4096]={0},b[4096]={0};
          remote_string(p,r.rsi,a,sizeof a); remote_string(p,r.r10,b,sizeof b);
          if(strstr(a,".sqlite")&&strstr(b,".sqlite")) {
            count++; matched=1;
            fprintf(stderr,"TRACE step=%d enter from=%s to=%s flags=%llu\n",count,a,b,r.r8);
          }
        }
      } else if(matched) fprintf(stderr,"TRACE step=%d exit result=%lld\n",count,r.rax);
      if(matched && count==wanted && enter==phase) {
        fprintf(stderr,"TRACE killed step=%d phase=%d\n",count,phase);
        kill(p,SIGKILL); waitpid(p,&status,0); return 137;
      }
      enter=!enter;
      ptrace(PTRACE_SYSCALL,p,0,0);
    } else ptrace(PTRACE_SYSCALL,p,0,sig==SIGTRAP?0:sig);
  }
  return 3;
}
