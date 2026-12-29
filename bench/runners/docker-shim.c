// A `docker` that runs the real one and writes the time and the start of all it is told and says to `log` beside itself.
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
static int out;
static void note(char kind, const char *text, ssize_t n) {
  struct timespec t; clock_gettime(CLOCK_REALTIME, &t);
  char line[700]; int at = snprintf(line, 80, "%lld.%03ld %d %c %zd ", (long long)t.tv_sec * 1000 + t.tv_nsec / 1000000, t.tv_nsec / 1000 % 1000, getpid(), kind, n);
  for (ssize_t i = 0; i < n && at < 660; i++) line[at++] = text[i] >= ' ' && text[i] < 127 ? text[i] : (text[i] == '\n' ? '~' : '.');
  line[at++] = '\n'; if (write(out, line, at) < 0) return;
}
int main(int argc, char **argv) {
  char me[4096]; ssize_t n = readlink("/proc/self/exe", me, 4000); me[n] = 0; strcpy(strrchr(me, '/') + 1, "log");
  out = open(me, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0644); signal(SIGPIPE, SIG_IGN);
  char all[4096] = ""; for (int i = 1; i < argc; i++) { strncat(all, argv[i], 4000 - strlen(all)); strncat(all, " ", 4001 - strlen(all)); }
  if (!strcmp(strrchr(argv[0], '/') ? strrchr(argv[0], '/') + 1 : argv[0], "git")) {
    note('G', all, strlen(all)); argv[0] = "git"; execv("/usr/bin/git", argv); return 127;
  }
  note('B', all, strlen(all));
  int in[2], to[2]; if (pipe2(in, O_CLOEXEC) || pipe2(to, O_CLOEXEC)) return 125;
  pid_t child = fork();
  if (!child) { prctl(PR_SET_PDEATHSIG, SIGKILL); signal(SIGPIPE, SIG_DFL); dup2(in[0], 0); dup2(to[1], 1); argv[0] = "docker"; execv("/usr/bin/docker", argv); _exit(127); }
  close(in[0]); close(to[1]); static char buf[65536];
  struct pollfd p[2] = {{0, POLLIN, 0}, {to[0], POLLIN, 0}};
  while (p[1].fd >= 0) {
    if (poll(p, 2, -1) < 0) { if (errno == EINTR) continue; break; }
    for (int k = 0; k < 2; k++) if (p[k].fd >= 0 && p[k].revents) {
      n = read(p[k].fd, buf, sizeof buf); int far = k ? 1 : in[1];
      if (n <= 0) { p[k].fd = -1; if (!k) close(in[1]); continue; }
      note(k ? '<' : '>', buf, n);
      for (ssize_t w = 0; w < n;) { ssize_t g = write(far, buf + w, n - w); if (g < 0) { if (!k) { p[0].fd = -1; close(in[1]); } break; } w += g; }
    }
  }
  int s; waitpid(child, &s, 0); note('E', "", 0);
  if (WIFSIGNALED(s)) { signal(WTERMSIG(s), SIG_DFL); raise(WTERMSIG(s)); }
  return WEXITSTATUS(s);
}
