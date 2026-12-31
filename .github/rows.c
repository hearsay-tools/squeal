#include <sys/mman.h>
#include <stdlib.h>
#include <stdio.h>
#include <fcntl.h>
#include <unistd.h>
#include <pthread.h>
extern int __real_sqlite3_step(void*);
static unsigned long long *rows;
static pthread_once_t flag = PTHREAD_ONCE_INIT;
static void init(void){char buf[2048]; snprintf(buf,sizeof(buf),"%s/rows.%d",getenv("HOME"),getpid());int fd=open(buf,O_CREAT|O_RDWR,0600); if(fd<0||ftruncate(fd,8)!=0)return; void *m=mmap(NULL,8,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0); close(fd);if(m!=MAP_FAILED)rows=m;}
int __wrap_sqlite3_step(void *stmt){int r=__real_sqlite3_step(stmt); if(r==100){pthread_once(&flag,init);if(rows)__atomic_add_fetch(rows,1,__ATOMIC_RELAXED);}return r;}

