/* SIGPROF frame-pointer sampler for profiling lrs-vm without perf(1).
 * perf_event_open is blocked by kernel.perf_event_paranoid=4 and valgrind is
 * not installed; this preload uses ITIMER_PROF + the forced frame pointers of
 * the profile build.  Profile-only; never used for benchmark numbers.
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <link.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <ucontext.h>

#define MAX_SAMPLES 16384
#define MAX_DEPTH 48

static uintptr_t exe_base;
static uint64_t samples[MAX_SAMPLES][MAX_DEPTH];
static uint32_t depths[MAX_SAMPLES];
static volatile sig_atomic_t nsamples;
static const char *out_path;

static int phdr_cb(struct dl_phdr_info *info, size_t size, void *data) {
    (void)size;
    (void)data;
    if (info->dlpi_name == NULL || info->dlpi_name[0] == '\0') {
        exe_base = (uintptr_t)info->dlpi_addr;
        return 1;
    }
    return 0;
}

static void handler(int sig, siginfo_t *si, void *ctx) {
    (void)sig;
    (void)si;
    ucontext_t *uc = (ucontext_t *)ctx;
    int idx = nsamples;
    if (idx >= MAX_SAMPLES)
        return;
    uintptr_t rip = (uintptr_t)uc->uc_mcontext.gregs[REG_RIP];
    uintptr_t rbp = (uintptr_t)uc->uc_mcontext.gregs[REG_RBP];
    uint64_t *dst = samples[idx];
    uint32_t d = 0;
    dst[d++] = (uint64_t)(rip - exe_base);
    while (d < MAX_DEPTH && rbp >= 0x1000 && (rbp & 7) == 0) {
        uintptr_t prev = *(uintptr_t *)rbp;
        uintptr_t ret = *((uintptr_t *)rbp + 1);
        if (ret < 0x1000)
            break;
        dst[d++] = (uint64_t)(ret - exe_base);
        if (prev <= rbp)
            break;
        rbp = prev;
    }
    depths[idx] = d;
    nsamples = idx + 1;
}

static void dump(void) {
    if (out_path == NULL)
        return;
    FILE *f = fopen(out_path, "w");
    if (f == NULL)
        return;
    fprintf(f, "base %lx count %d\n", (unsigned long)exe_base, (int)nsamples);
    for (int i = 0; i < nsamples; i++) {
        for (uint32_t d = 0; d < depths[i]; d++)
            fprintf(f, d ? " %lx" : "%lx", (unsigned long)samples[i][d]);
        fputc('\n', f);
    }
    fclose(f);
}

__attribute__((constructor)) static void init(void) {
    dl_iterate_phdr(phdr_cb, NULL);
    out_path = getenv("LRS_PROF_OUT");
    if (out_path == NULL || out_path[0] == '\0')
        return;
    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = handler;
    sa.sa_flags = SA_SIGINFO | SA_RESTART;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGPROF, &sa, NULL);
    struct itimerval it;
    it.it_interval.tv_sec = 0;
    it.it_interval.tv_usec = 500;
    it.it_value = it.it_interval;
    setitimer(ITIMER_PROF, &it, NULL);
    atexit(dump);
}
