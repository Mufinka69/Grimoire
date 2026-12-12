/* Test helper running inside the bubblewrap mount, PID and network namespaces. */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <sysexits.h>
#include <unistd.h>

static int copy_pdf(void) {
    int pdf = open("/work/document.pdf", O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
    struct stat status;
    char buffer[8192];
    if (pdf == -1 || fstat(pdf, &status) || !S_ISREG(status.st_mode) ||
        status.st_size < 5 || status.st_size > 64 * 1024 * 1024 ||
        read(pdf, buffer, 5) != 5 || memcmp(buffer, "%PDF-", 5) ||
        lseek(pdf, 0, SEEK_SET) == -1) return 1;

    ssize_t count;
    while ((count = read(pdf, buffer, sizeof(buffer))) > 0) {
        if (fwrite(buffer, 1, (size_t)count, stdout) != (size_t)count) return 1;
    }
    close(pdf);
    return count < 0 || fflush(stdout) == EOF;
}

static int compile(const char *input) {
    pid_t child = fork();
    if (child == -1) return EX_OSERR;
    if (child == 0) {
        if (dup2(STDERR_FILENO, STDOUT_FILENO) == -1) _exit(EX_OSERR);
        execl("/resources/tectonic", "tectonic", "-X", "compile", "--untrusted",
              "--only-cached", "--bundle", "/resources/bundle", "--outdir", "/work",
              input, (char *)NULL);
        perror("tectonic");
        _exit(EX_OSERR);
    }
    int status;
    if (waitpid(child, &status, 0) != child || !WIFEXITED(status)) return EX_OSERR;
    if (WEXITSTATUS(status) == EX_OSERR) return EX_OSERR;
    if (WEXITSTATUS(status) || copy_pdf()) return EX_DATAERR;
    return 0;
}

static int compile_stdin(void) {
    const char *input = "/work/input/document.tex";
    if (mkdir("/work/input", 0700) == -1) return 125;
    int file = open(input, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW, 0600);
    if (file == -1) return 125;
    char buffer[8192];
    size_t total = 0;
    ssize_t count;
    while ((count = read(STDIN_FILENO, buffer, sizeof(buffer))) > 0) {
        total += (size_t)count;
        if (total > 1024 * 1024 + 4096 || write(file, buffer, (size_t)count) != count) {
            close(file);
            return 125;
        }
    }
    if (fchmod(file, 0400) || close(file) || count < 0 || !total || chmod("/work/input", 0500)) return 125;
    int empty = open("/dev/null", O_RDONLY | O_CLOEXEC);
    if (empty == -1 || dup2(empty, STDIN_FILENO) == -1) return 125;
    if (empty != STDIN_FILENO) close(empty);
    return compile(input);
}

static int read_cgroup_file(const char *base, const char *name, char *value, size_t capacity) {
    char file[4096];
    int length = snprintf(file, sizeof(file), "/sys/fs/cgroup%s/%s", base, name);
    if (length < 0 || (size_t)length >= sizeof(file)) return 0;
    FILE *handle = fopen(file, "re");
    if (!handle) return 0;
    int found = fgets(value, (int)capacity, handle) != NULL;
    fclose(handle);
    return found;
}

/* Runs before the mount namespace, without access to document input. */
static int check_limits(const char *unit) {
    struct rlimit core;
    if (getrlimit(RLIMIT_CORE, &core) || core.rlim_cur != 0 || core.rlim_max != 0) return 125;
    FILE *groups = fopen("/proc/self/cgroup", "re");
    char group[4096];
    if (!groups) return 125;
    int found = fgets(group, sizeof(group), groups) != NULL;
    fclose(groups);
    char *end = found ? strchr(group, '\n') : NULL;
    if (!end || strncmp(group, "0::/", 4)) return 125;
    *end = '\0';
    const char *path = group + 3;
    char expected[256];
    unsigned long uid = (unsigned long)getuid();
    int length = snprintf(expected, sizeof(expected),
                          "/user.slice/user-%lu.slice/user@%lu.service/app.slice/%s", uid, uid, unit);
    if (length < 0 || (size_t)length >= sizeof(expected) || strcmp(path, expected)) return 125;
    char value[80];
    const char *files[] = { "memory.max", "memory.swap.max", "pids.max" };
    const char *limits[] = { "536870912\n", "0\n", "32\n" };
    for (size_t i = 0; i < sizeof(files) / sizeof(*files); i++) {
        if (!read_cgroup_file(path, files[i], value, sizeof(value)) || strcmp(value, limits[i])) return 125;
    }
    unsigned long quota, period;
    if (!read_cgroup_file(path, "cpu.max", value, sizeof(value)) ||
        sscanf(value, "%lu %lu", &quota, &period) != 2 || !quota || quota != period) return 125;
    return 0;
}

static int isolation(const char *sentinel, int port) {
    if (access(sentinel, F_OK) == 0 || errno != ENOENT || getenv("DBUS_SESSION_BUS_ADDRESS")) return 1;

    int socket_fd = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (socket_fd < 0) return 1;
    struct sockaddr_in localhost = {
        .sin_family = AF_INET,
        .sin_port = htons((unsigned short)port),
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK),
    };
    if (connect(socket_fd, (struct sockaddr *)&localhost, sizeof(localhost)) == 0 || errno != ECONNREFUSED)
        return 1;
    close(socket_fd);

    struct stat work;
    if (stat("/work", &work) || !S_ISDIR(work.st_mode)) return 1;
    int output = open("/work/limit-test", O_CREAT | O_WRONLY | O_CLOEXEC, 0600);
    if (output == -1) return 1;
    static char block[1024 * 1024];
    for (int mib = 0; mib < 65; mib++) {
        ssize_t written = write(output, block, sizeof(block));
        if (written == -1) return (errno == ENOSPC && mib == 64) ? 0 : 1;
        if (written != sizeof(block)) return 1;
    }
    return 1;
}

int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1], "compile")) return compile("/input/document.tex");
    if (argc == 2 && !strcmp(argv[1], "compile-stdin")) return compile_stdin();
    if (argc == 3 && !strcmp(argv[1], "check-limits")) return check_limits(argv[2]);
    if (argc == 4 && !strcmp(argv[1], "isolation")) return isolation(argv[2], atoi(argv[3]));
    if (argc == 2 && !strcmp(argv[1], "timeout")) {
        fprintf(stderr, "T06 timeout probe started\n");
        sleep(60);
        return 2;
    }
    if (argc == 2 && !strcmp(argv[1], "memory")) {
        fprintf(stderr, "T06 memory probe started\n");
        volatile unsigned char *blocks = malloc(600 * 1024 * 1024);
        if (!blocks) return 2;
        for (size_t index = 0; index < 600 * 1024 * 1024; index += 4096) blocks[index] = 1;
        return 2;
    }
    return 125;
}
