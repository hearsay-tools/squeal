#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
static atomic_int blocked=0;
static void capture(char direction,const void *p,size_t n) {
    const char *path=getenv("REVIEW_CAPTURE");
    if(!path || !n)return;
    int fd=open(path,O_WRONLY|O_CREAT|O_APPEND,0600);
    if(fd>=0){char h[80];int k=snprintf(h,sizeof(h),"\nPID %d %c %zu\n",getpid(),direction,n);write(fd,h,(size_t)k);write(fd,p,n);write(fd,"\n",1);close(fd);}
}
static void pause_here(const void *p, size_t n) {
    const char *path=getenv("REVIEW_MARKER");
    if(!path || atomic_exchange(&blocked,1)) return;
    int fd=open(path,O_WRONLY|O_CREAT|O_TRUNC,0600);
    if(fd>=0){write(fd,p,n);close(fd);}
    raise(SIGSTOP);
}
static void received(const void *p, ssize_t n) {
    if(n>0)capture('R',p,(size_t)n);
    const char *needle=getenv("REVIEW_RECV");
    if(n>0 && needle && memmem(p,(size_t)n,needle,strlen(needle)))pause_here(p,(size_t)n);
}
ssize_t recv(int f,void *p,size_t n,int flags) {
    static ssize_t(*real)(int,void*,size_t,int);
    if(!real)real=dlsym(RTLD_NEXT,"recv");
    ssize_t got=real(f,p,n,flags);received(p,got);return got;
}
ssize_t read(int f,void *p,size_t n) {
    static ssize_t(*real)(int,void*,size_t);
    if(!real)real=dlsym(RTLD_NEXT,"read");
    ssize_t got=real(f,p,n);received(p,got);return got;
}
ssize_t send(int f,const void *p,size_t n,int flags) {
    static ssize_t(*real)(int,const void*,size_t,int);
    if(!real)real=dlsym(RTLD_NEXT,"send");
    capture('S',p,n);
    if(getenv("REVIEW_REGISTER") && n>5 && ((const unsigned char*)p)[4]==1)pause_here(p,n);
    return real(f,p,n,flags);
}
