// smoothie-shell-send WORD...: hand one message to the running smoothie-shell, in about a
// millisecond (Python would take ~30 ms just to start).
//
// The words travel NUL-separated in one datagram to $XDG_RUNTIME_DIR/smoothie-shell.sock.
// Exit 0 once it's delivered; 1 when no smoothie-shell is listening, so the caller can start
// one (bin/smoothie-shell does); 2 on bad usage.
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc < 2) {
        fputs("usage: smoothie-shell-send WORD...\n", stderr);
        return 2;
    }
    char msg[4096];
    size_t len = 0;
    for (int i = 1; i < argc; i++) {
        size_t n = strlen(argv[i]);
        if (len + n + 1 > sizeof msg) {
            fputs("smoothie-shell-send: message too long\n", stderr);
            return 2;
        }
        memcpy(msg + len, argv[i], n);
        len += n;
        if (i < argc - 1)
            msg[len++] = '\0';
    }

    const char *dir = getenv("XDG_RUNTIME_DIR");
    struct sockaddr_un addr = {.sun_family = AF_UNIX};
    if (snprintf(addr.sun_path, sizeof addr.sun_path, "%s/smoothie-shell.sock", dir ? dir : "/tmp") >=
        (int)sizeof addr.sun_path)
        return 2;

    int fd = socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    if (fd < 0)
        return 1;
    ssize_t sent = sendto(fd, msg, len, 0, (struct sockaddr *)&addr, sizeof addr);
    int err = errno;
    close(fd);
    if (sent == (ssize_t)len)
        return 0;
    // ENOENT: never started; ECONNREFUSED: it died and left the socket file behind
    if (err != ENOENT && err != ECONNREFUSED)
        fprintf(stderr, "smoothie-shell-send: %s\n", strerror(err));
    return 1;
}
