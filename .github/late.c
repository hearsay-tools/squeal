#include <signal.h>
#define _GNU_SOURCE
#include <time.h>
#include <stdlib.h>
#include <stdio.h>
#include <unistd.h>
#include <string.h>
#include <fcntl.h>
int main(int argc,char**argv){char buf[8192];if(!fgets(buf,sizeof buf,stdin))return 3;
 long long target=atoll(strstr(buf,"when:")+5);struct timespec t={target/1000000000,target%1000000000};
 if(!strcmp(argv[1],"reply")){signal(SIGTERM,SIG_IGN);signal(SIGPIPE,SIG_IGN);}
 if(!strcmp(argv[1],"held") && !fork()){usleep(1350000);_exit(0);}
 if(!strcmp(argv[1],"never")||!strcmp(argv[1],"stop")){while(fgets(buf,sizeof buf,stdin));return 0;}
 int fd=open(getenv("STAMP"),O_WRONLY|O_CREAT|O_TRUNC,0600);
 clock_nanosleep(CLOCK_REALTIME,TIMER_ABSTIME,&t,0);clock_gettime(CLOCK_REALTIME,&t);
 long long now=t.tv_sec*1000000000LL+t.tv_nsec;write(fd,&now,sizeof now);
 if(!strcmp(argv[1],"reply")){char*s=getenv("FRAME");write(1,s,strlen(s));while(fgets(buf,sizeof buf,stdin));return 0;}
 _exit(7);
}
