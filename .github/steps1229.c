#define _GNU_SOURCE
#include <dlfcn.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <sys/stat.h>
#include <unistd.h>
static int phase;
static void boundary(const char *event,const char *path){
  const char *home=getenv("TRIAL_HOME");
  if(!home||strncmp(home,path,strlen(home))||path[strlen(home)]!='/')return;
  path+=strlen(home);
  char key[64];
  if(!strcmp(event,"mkdir")) {
    if(strstr(path,"/tools/.squeal-")==path)event="record-dir";
    else if(strstr(path,"/tools/squeal-journal-")==path)event="spill-dir";
    else if(strstr(path,"/dist/.squeal-"))event="plugin-dir";
    else if(strstr(path,"/bin/.squeal-")==path)event="bin-dir";
    else return;
  } else if(strcmp(path,"/tools/pending.json"))return;
  snprintf(key,sizeof key,"%s%d",event,phase);
  if(getenv("CUT")&&!strcmp(getenv("CUT"),key)) {
    fprintf(stderr,"CUT %s %s\n",key,path);raise(SIGKILL);
  }
  if(!strcmp(event,"published"))++phase;
}
int mkdir(const char *path,mode_t mode){
  int (*fn)(const char*,mode_t)=dlsym(RTLD_NEXT,"mkdir");int r=fn(path,mode);if(!r)boundary("mkdir",path);return r;
}
int rename(const char *from,const char *to){
  int (*fn)(const char*,const char*)=dlsym(RTLD_NEXT,"rename");
  boundary("written",to);int r=fn(from,to);if(!r)boundary("published",to);return r;
}
