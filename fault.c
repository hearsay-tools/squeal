#define _GNU_SOURCE
#include <dlfcn.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <stdio.h>
#include <fcntl.h>
ssize_t write(int fd,const void *buf,size_t count) {
 static ssize_t (*real_write)(int,const void*,size_t);static int fired=0;
 if(!real_write)real_write=dlsym(RTLD_NEXT,"write");
 const char *fault=getenv("REVIEW_FAULT"),*target=getenv("REVIEW_TARGET");
 char link[64],path[4096];snprintf(link,sizeof link,"/proc/self/fd/%d",fd);
 ssize_t n=readlink(link,path,sizeof path-1);if(n>=0)path[n]=0;
 if(fault && target && n>=0 && (strstr(path,"/.squeal-") || !strcmp(path,target))) {
   if(!strcmp(fault,"space")){if(fired++){errno=ENOSPC;return -1;}return real_write(fd,buf,count/2);}
   if(!strcmp(fault,"kill")){real_write(fd,buf,count/2);_exit(88);}
   if(!strcmp(fault,"race") && !fired++){int out=open(target,O_WRONLY|O_TRUNC);real_write(out,"changed by user\n",16);close(out);}
 }
 return real_write(fd,buf,count);
}
