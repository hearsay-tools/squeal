// Test-only cut point after a successful publish in our own throwaway fixture.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <sys/stat.h>
#include <unistd.h>
int rename(const char *old,const char *to) {
  static int i, active;
  int (*original)(const char*,const char*)=dlsym(RTLD_NEXT,"rename");
  int r=original(old,to);
  const char *home=getenv("TRIAL_HOME");
  if (r||!home||strncmp(to,home,strlen(home))||to[strlen(home)]!='/') return r;
  const char *rel=to+strlen(home);
  int blob=!strncmp(rel,"/tools/pending/",15);
  if(!strcmp(rel,"/tools/pending.json")) active=1;
  if (blob && getenv("DENY")) {
    char dir[4096];snprintf(dir,sizeof dir,"%s/tools/pending",home);
    fprintf(stderr,"DENY chmod=%d\n",chmod(dir,0500));
  }
  if(!active&&!blob) return r;
  if (strstr(rel,"/.squeal-")) return r;
  const char *when=getenv("CUT");
  if(when) {
    int n=atoi(when);
    if (n==-1||n==i) fprintf(stderr,"STEP %d %s\n",i,rel);
    if (n==i) raise(SIGKILL);
    ++i;
  }
  return r;
}
