/* Review fixture: refuse openat2 before exec and print proof of the hit. */
#define _GNU_SOURCE
#include <errno.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <linux/unistd.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <fcntl.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <unistd.h>

int main(int argc, char **argv) {
  if (argc < 2) return 64;
  unsigned int denied = EPERM;
  const char *mode = getenv("SECCOMP_ERRNO");
  if (mode && mode[0] == 'E' && mode[1] == 'N') denied = ENOSYS;
  struct sock_filter filter[] = {
    BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
    BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, __NR_openat2, 0, 1),
    BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (denied & SECCOMP_RET_DATA)),
    BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
  };
  struct sock_fprog program = { .len = (unsigned short)(sizeof(filter) / sizeof(filter[0])), .filter = filter };
  if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program)) return 65;
  errno = 0;
  long direct = syscall(__NR_openat2, AT_FDCWD, ".", NULL, 0);
  fprintf(stderr, "openat2-seccomp mode=%s direct=%ld errno=%d\n", denied == ENOSYS ? "ENOSYS" : "EPERM", direct, errno);
  if (direct != -1 || errno != (int)denied) return 66;
  execvp(argv[1], argv + 1);
  perror("execvp");
  return 67;
}
