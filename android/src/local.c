#include <jni.h>
#include <Python.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
#include <string.h>
#include <android/log.h>

static int start_python(const char *root, const char *mode) {
    char path[PATH_MAX];
    char script[PATH_MAX];
    snprintf(path,sizeof(path),"%s/lib/libpython3.14.so",root);
    if (!dlopen(path,RTLD_NOW|RTLD_GLOBAL)) {
        __android_log_print(ANDROID_LOG_ERROR,"Apo","libpython: %s",dlerror());
        return 1;
    }
    setenv("OPENBLAS_NUM_THREADS","1",1);
    setenv("OMP_NUM_THREADS","1",1);
    setenv("RAYON_NUM_THREADS","1",1);
    setenv("TMPDIR",root,1);
    snprintf(script,sizeof(script),"%s/start.py",root);
    PyPreConfig pre;
    PyPreConfig_InitIsolatedConfig(&pre);
    pre.allocator = PYMEM_ALLOCATOR_MALLOC;
    if (PyStatus_Exception(Py_PreInitialize(&pre))) return 2;
    PyConfig cfg;
    PyConfig_InitIsolatedConfig(&cfg);
    cfg.write_bytecode=0;
    cfg.install_signal_handlers=0;
    cfg.site_import=0;
    cfg.use_environment=0;
    cfg.parse_argv=0;
    cfg.module_search_paths_set=1;
    const char *dirs[]={"stdlib","stdlib.zip","dyn","site"};
    PyStatus rc=PyConfig_SetBytesString(&cfg,&cfg.home,root);
    for (size_t i=0;i<sizeof(dirs)/sizeof(dirs[0]) && !PyStatus_Exception(rc);i++) {
        snprintf(path,sizeof(path),"%s/%s",root,dirs[i]);
        wchar_t *wide=Py_DecodeLocale(path,NULL);
        if (!wide) {PyConfig_Clear(&cfg);return 2;}
        rc=PyWideStringList_Append(&cfg.module_search_paths,wide);
        PyMem_RawFree(wide);
    }
    char *argv[] = {script,(char*)mode,(char*)root};
    if (!PyStatus_Exception(rc)) rc=PyConfig_SetBytesArgv(&cfg,3,argv);
    if (!PyStatus_Exception(rc)) rc=Py_InitializeFromConfig(&cfg);
    if (PyStatus_Exception(rc)) {
        __android_log_print(ANDROID_LOG_ERROR,"Apo","Init: %s",rc.err_msg?rc.err_msg:"unknown");
        if (Py_IsInitialized() && PyErr_Occurred()) PyErr_Print();
        PyConfig_Clear(&cfg);
        return 3;
    }
    PyConfig_Clear(&cfg);
    FILE *file=fopen(script,"r");
    if (!file) return 4;
    int status=PyRun_SimpleFileEx(file,script,1);
    PyEval_SaveThread();
    return status;
}

JNIEXPORT jint JNICALL Java_communicationmod_LocalAI_run(JNIEnv *env,jclass cls,jstring root,jstring mode) {
    const char *path=(*env)->GetStringUTFChars(env,root,NULL);
    if (!path) return 5;
    const char *task=(*env)->GetStringUTFChars(env,mode,NULL);
    int result=task ? start_python(path,task) : 5;
    if (task) (*env)->ReleaseStringUTFChars(env,mode,task);
    (*env)->ReleaseStringUTFChars(env,root,path);
    return result;
}
