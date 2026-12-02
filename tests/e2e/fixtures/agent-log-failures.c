/* Linux-only: storage refuses an agent log's writes while <root>/log-fault-active exists.
 * The first write lands half its bytes, later ones fail with ENOSPC; <root>/fault-hits
 * records each. §FS-rhei-agent-log-failure.4 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/* Whether the one short write of the window has happened yet. */
static int cut_short;

static ssize_t real_write(int fd, const void *buf, size_t n) {
    ssize_t (*real)(int, const void *, size_t) = dlsym(RTLD_NEXT, "write");
    return real(fd, buf, n);
}

/* Prove the fault fired, independently of anything rhei says about it. */
static void record(const char *root, const char *what) {
    char path[PATH_MAX];
    snprintf(path, sizeof path, "%s/fault-hits", root);
    int fd = open(path, O_WRONLY | O_CREAT | O_APPEND, 0600);
    if (fd >= 0) {
        real_write(fd, what, strlen(what));
        close(fd);
    }
}

/* Whether `fd` is an agent log under the fixture while the window is open. The
 * agent (which inherits the preload) writes nothing there, so only rhei is hit. */
static const char *refused(int fd) {
    const char *root = getenv("LOG_FAULT_ROOT");
    if (!root) return NULL;
    char link[64], path[PATH_MAX];
    snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
    ssize_t len = readlink(link, path, sizeof path - 1);
    if (len < 5) return NULL;
    path[len] = 0;
    if (strncmp(path, root, strlen(root)) || !strstr(path, "/runtime/logs/")) return NULL;
    if (strcmp(path + len - 4, ".log")) return NULL;
    snprintf(path, sizeof path, "%s/log-fault-active", root);
    return access(path, F_OK) ? NULL : root;
}

ssize_t write(int fd, const void *buf, size_t n) {
    const char *root = n ? refused(fd) : NULL;
    if (!root) return real_write(fd, buf, n);
    /* A filling disk takes part of a write before it refuses the rest. */
    if (n > 1 && !__atomic_exchange_n(&cut_short, 1, __ATOMIC_SEQ_CST)) {
        record(root, "partial\n");
        return real_write(fd, buf, n / 2);
    }
    record(root, "enospc\n");
    errno = ENOSPC;
    return -1;
}
