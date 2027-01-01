// PROBE BRANCH ONLY. Stands before git and before the ssh stand-in: starts the real
// one and writes its user and system time, that of its own ended children included.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
static volatile pid_t kid;
static void pass(int s) { if (kid > 0) kill(kid, s); }
static double now(void) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static double used(struct rusage *r) { return r->ru_utime.tv_sec + r->ru_stime.tv_sec + (r->ru_utime.tv_usec + r->ru_stime.tv_usec) / 1e6; }
static void put(const char *what, double t0, double cpu, double own, int code, char **argv) {
    char b[700]; const char *h = getenv("HOME"); size_t n = h ? strlen(h) : 0;
    int there = n >= 6 && !strcmp(h + n - 6, "/there");
    int k = snprintf(b, sizeof b, "%s %d %d %.3f %.3f %.6f %.6f %d %s", what, getpid(), getppid(), t0, now(), cpu, own, code, there ? "there" : "here");
    for (char **a = argv; *a && k < 560; a++) k += snprintf(b + k, 600 - k, " %s", *a);
    if (k > 599) k = 599;
    for (int i = 0; i < k; i++) if (b[i] == '\n') b[i] = '~';
    b[k++] = '\n';
    int f = -1;
    char target[4096]; ssize_t len=readlink("/proc/self/exe",target,4080); if(len<0) return; strcpy(target+len,".log"); f = open(target, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0666);
    if (f >= 0) { if (write(f, b, k) < 0) {} close(f); }
}
int main(int argc, char **argv) {
    (void)argc; double t0 = now(); char real[4096]; const char *s = strrchr(argv[0], '/');
    if (!strcmp(s ? s + 1 : argv[0], "git")) strcpy(real, "/usr/bin/git");
    else { ssize_t n = readlink("/proc/self/exe", real, 4000); if (n < 0) return 127; strcpy(real + n, ".real"); }
    int git = !strcmp(real, "/usr/bin/git");
    if (!git) put("ssh-start", t0, 0, 0, 0, argv);
    int sig[] = {SIGTERM, SIGINT, SIGHUP, SIGQUIT}; pid_t me = getpid();
    sigset_t set, old; sigemptyset(&set); for (int i = 0; i < 4; i++) sigaddset(&set, sig[i]);
    sigprocmask(SIG_BLOCK, &set, &old);
    kid = fork();
    if (!kid) { prctl(PR_SET_PDEATHSIG, SIGKILL); if (getppid() != me) _exit(127); sigprocmask(SIG_SETMASK, &old, 0); execv(real, argv); _exit(127); }
    if (kid < 0) return 127;
    for (int i = 0; i < 4; i++) { struct sigaction a, o; memset(&a, 0, sizeof a); a.sa_handler = pass; sigaction(sig[i], 0, &o); if (o.sa_handler != SIG_IGN) sigaction(sig[i], &a, 0); }
    sigprocmask(SIG_SETMASK, &old, 0);
    close(0); close(1);                         // the real one alone holds the pipes
    int st; struct rusage r, me_r; while (wait4(kid, &st, 0, &r) < 0) if (errno != EINTR) return 127;
    getrusage(RUSAGE_SELF, &me_r);
    int code = WIFSIGNALED(st) ? 128 + WTERMSIG(st) : WEXITSTATUS(st);
    put(git ? "git" : "ssh", t0, used(&r), used(&me_r), code, argv);
    if (WIFSIGNALED(st)) { signal(WTERMSIG(st), SIG_DFL); kill(me, WTERMSIG(st)); }
    return code;
}
