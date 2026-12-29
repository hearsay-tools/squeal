#include <stdio.h>
#include <stdlib.h>
#include <stddef.h>
typedef void *napi_env;typedef void *napi_value;typedef void *napi_callback_info;
extern int napi_get_cb_info(napi_env,napi_callback_info,size_t*,napi_value*,napi_value*,void**);
extern int napi_get_value_string_utf8(napi_env,napi_value,char*,size_t,size_t*);
extern int napi_create_string_utf8(napi_env,const char*,size_t,napi_value*);
extern int napi_create_function(napi_env,const char*,size_t,napi_value(*)(napi_env,napi_callback_info),void*,napi_value*);
extern int napi_set_named_property(napi_env,napi_value,const char*,napi_value);
static napi_value readit(napi_env e,napi_callback_info i){napi_value a[1],v;size_t n=1,z=0;char p[4096],b[4096];napi_get_cb_info(e,i,&n,a,0,0);napi_get_value_string_utf8(e,a[0],p,sizeof p,&z);FILE*f=fopen(p,"r");z=f?fread(b,1,sizeof b,f):0;if(f)fclose(f);napi_create_string_utf8(e,b,z,&v);return v;}
__attribute__((visibility("default"))) napi_value napi_register_module_v1(napi_env e,napi_value x){napi_value f;napi_create_function(e,"read",4,readit,0,&f);napi_set_named_property(e,x,"read",f);return x;}
