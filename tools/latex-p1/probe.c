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
#include <sys/stat.h>
#include <sys/wait.h>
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

static int compile(void) {
    pid_t child = fork();
    if (child == -1) return 1;
    if (child == 0) {
        if (dup2(STDERR_FILENO, STDOUT_FILENO) == -1) _exit(125);
        execl("/resources/tectonic", "tectonic", "-X", "compile", "--untrusted",
              "--only-cached", "--bundle", "/resources/bundle", "--outdir", "/work",
              "/input/document.tex", (char *)NULL);
        _exit(125);
    }
    int status;
    if (waitpid(child, &status, 0) != child || !WIFEXITED(status) || WEXITSTATUS(status)) return 1;
    return copy_pdf();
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
    if (argc == 2 && !strcmp(argv[1], "compile")) return compile();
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
