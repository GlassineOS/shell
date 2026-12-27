/* timeshim.c — LD_PRELOAD for the renders (test/size): the wall clock stands still at
 * GLASSINE_TEST_TIME (seconds since the epoch), so the bar's clock and the notifications'
 * times draw the same in every run. The monotonic clocks run on.
 * And the Bluetooth switch is the drawn device's (GLASSINE_SYSFS), never the computer's that
 * runs the test: the base reads /sys/class/rfkill whatever GLASSINE_SYSFS says. */
#define _GNU_SOURCE
#include <dirent.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

static time_t fixed(void)
{
    const char *e = getenv("GLASSINE_TEST_TIME");
    return e ? (time_t)atoll(e) : 0;
}

time_t time(time_t *t)
{
    time_t v = fixed();
    if (t) *t = v;
    return v;
}

int clock_gettime(clockid_t c, struct timespec *ts)
{
    if (c == CLOCK_REALTIME || c == CLOCK_REALTIME_COARSE) { ts->tv_sec = fixed(); ts->tv_nsec = 0; return 0; }
    return (int)syscall(SYS_clock_gettime, c, ts);
}

int gettimeofday(struct timeval *restrict tv, void *restrict tz)
{
    (void)tz;
    if (tv) { tv->tv_sec = fixed(); tv->tv_usec = 0; }
    return 0;
}

static const char *drawn(const char *path, char *buf, size_t n)
{
    static const char real[] = "/sys/class/rfkill";
    const char *e = getenv("GLASSINE_SYSFS");
    if (!e || strncmp(path, real, sizeof real - 1)) return path;
    snprintf(buf, n, "%s%s", e, path + 4);
    return buf;
}

DIR *opendir(const char *path)
{
    static DIR *(*next)(const char *);
    char b[512];
    if (!next) next = (DIR *(*)(const char *))dlsym(RTLD_NEXT, "opendir");
    return next(drawn(path, b, sizeof b));
}

FILE *fopen(const char *restrict path, const char *restrict mode)
{
    static FILE *(*next)(const char *, const char *);
    char b[512];
    if (!next) next = (FILE *(*)(const char *, const char *))dlsym(RTLD_NEXT, "fopen");
    return next(drawn(path, b, sizeof b), mode);
}
