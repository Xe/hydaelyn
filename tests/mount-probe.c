// Run as the fleet user. Test mmap separately from execve.
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc != 3 || getuid() == 0)
        return 2;
    int blocked = strcmp(argv[1], "blocked") == 0;
    int fd = open(argv[2], O_RDONLY | O_CLOEXEC);
    if (fd < 0) {
        perror("open");
        return 1;
    }
    void *p = mmap(NULL, 4096, PROT_READ | PROT_EXEC, MAP_PRIVATE, fd, 0);
    if (blocked ? (p != MAP_FAILED || errno != EPERM) : p == MAP_FAILED) {
        fprintf(stderr, "Unexpected executable mapping result for %s\n", argv[2]);
        return 1;
    }
    // A successful exec replaces this process. Use /usr/bin/false for
    // blocked probes so unexpected success cannot pass.
    execl(argv[2], argv[2], (char *)NULL);
    if (blocked && errno == EACCES)
        return 0;
    perror("exec");
    return 1;
}
