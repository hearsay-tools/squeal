/* Test-only I/O boundary: leave one real coverage write incomplete, then wait to be killed. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
static __thread int inside;
ssize_t write(int fd,const void *bytes,size_t n){
 ssize_t(*real_write)(int,const void*,size_t)=dlsym(RTLD_NEXT,"write");
 const char *gate=getenv("REVIEW_WRITE_GATE"),*scope=getenv("REVIEW_WRITE_SCOPE");
 if(!inside&&gate&&scope&&n>128){
  char link[64],path[4096];snprintf(link,sizeof(link),"/proc/self/fd/%d",fd);
  ssize_t len=readlink(link,path,sizeof(path)-1);
  if(len>0){path[len]=0;const char *base=strrchr(path,'/');base=base?base+1:path;
   if(!strncmp(path,scope,strlen(scope))&&!strncmp(base,"coverage-",9)&&strstr(base,".json")){
    inside=1;int marker=open(gate,O_WRONLY|O_CREAT|O_EXCL,0600);
    if(marker>=0){
     size_t prefix=n/2;if(prefix>4096)prefix=4096;
     ssize_t wrote=real_write(fd,bytes,prefix);
     char out[8192];int used=snprintf(out,sizeof(out),"{\"pid\":%d,\"path\":\"%s\",\"requested\":%zu,\"written\":%zd}\n",getpid(),path,n,wrote);
     real_write(marker,out,used);close(marker);
     for(;;)pause();
    }
    inside=0;
   }
  }
 }
 return real_write(fd,bytes,n);
}
