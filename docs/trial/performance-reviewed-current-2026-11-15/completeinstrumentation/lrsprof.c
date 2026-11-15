/* SIGPROF frame-pointer sampler for profiling lrs-vm without perf(1).
 * perf_event_open is blocked by kernel.perf_event_paranoid=4 and valgrind is
 * not installed; this preload uses ITIMER_PROF + the forced frame pointers of
 * the profile build.  Profile-only; never used for benchmark numbers.
 *
 * Each output line is a stack: executable frames are hexadecimal offsets
 * from the PIE base, frames in shared libraries are `lib:SYMBOL+OFFSET` (or
 * `lib?:ADDRESS`).  The handler only records raw addresses; symbolization of
 * shared libraries happens at exit.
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
static uintptr_t exe_end;
static uint64_t samples[MAX_SAMPLES][MAX_DEPTH];
static uint32_t depths[MAX_SAMPLES];
static volatile sig_atomic_t nsamples;
static const char *out_path;

static int phdr_cb(struct dl_phdr_info *info, size_t size, void *data) {
    (void)size;
    (void)data;
    if (info->dlpi_name == NULL || info->dlpi_name[0] == '\0') {
        exe_base = (uintptr_t)info->dlpi_addr;
        exe_end = exe_base;
        for (int i = 0; i < info->dlpi_phnum; i++) {
            const ElfW(Phdr) *p = &info->dlpi_phdr[i];
            if (p->p_type == PT_LOAD) {
                uintptr_t end = exe_base + p->p_vaddr + p->p_memsz;
                if (end > exe_end)
                    exe_end = end;
            }
        }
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
    dst[d++] = (uint64_t)rip;
    while (d < MAX_DEPTH && rbp >= 0x1000 && (rbp & 7) == 0) {
        uintptr_t prev = *(uintptr_t *)rbp;
        uintptr_t ret = *((uintptr_t *)rbp + 1);
        if (ret < 0x1000)
            break;
        dst[d++] = (uint64_t)ret;
        if (prev <= rbp)
            break;
        rbp = prev;
    }
    depths[idx] = d;
    nsamples = idx + 1;
}

static void print_frame(FILE *f, uintptr_t addr) {
    if (addr >= exe_base && addr < exe_end) {
        fprintf(f, "%lx", (unsigned long)(addr - exe_base));
        return;
    }
    Dl_info info;
    if (dladdr((void *)addr, &info) && info.dli_sname != NULL) {
        fprintf(f, "lib:%s+%lx", info.dli_sname,
                (unsigned long)(addr - (uintptr_t)info.dli_saddr));
    } else {
        fprintf(f, "lib?:%lx", (unsigned long)addr);
    }
}

static void dump(void) {
    if (out_path == NULL)
        return;
    FILE *f = fopen(out_path, "w");
    if (f == NULL)
        return;
    fprintf(f, "base %lx end %lx count %d\n", (unsigned long)exe_base,
            (unsigned long)exe_end, (int)nsamples);
    for (int i = 0; i < nsamples; i++) {
        for (uint32_t d = 0; d < depths[i]; d++) {
            if (d)
                fputc(' ', f);
            print_frame(f, (uintptr_t)samples[i][d]);
        }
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
