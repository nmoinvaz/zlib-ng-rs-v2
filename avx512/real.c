/* real.c: inflate real data in many piece sizes and window sizes, and compare it with the original. Every buffer of the application ends
 * right before a page that nobody may touch, so reading or writing past one crashes. real <bytes of each file> <file>... */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include "zlib.h"
static unsigned char *guarded(size_t n) { /* the end of n usable bytes */
    size_t p = getpagesize(), m = (n + p - 1) / p * p; unsigned char *b = mmap(0, m + p, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (b == MAP_FAILED || mprotect(b + m, p, PROT_NONE)) exit(3);
    return b + m; }
static unsigned char *plain, *packed, *in_end, *out_end; static size_t n, m; static unsigned seed;
static unsigned rnd(unsigned k) { seed = seed * 1103515245 + 12345; return (seed >> 16) % k; }
static void bad(const char *what, const char *f, int wb, int a, int b, size_t at, int rc) { printf("WRONG %s %s wbits %d in %d out %d at %zu rc %d\n", what, f, wb, a, b, at, rc); exit(1); }
struct io { size_t at, to; int in; int ok; };
static unsigned pull(void *d, z_const unsigned char **b) { struct io *s = d; size_t k = s->in ? s->in : 1 + rnd(5000); if (k > m - s->at) k = m - s->at;
    memcpy(in_end - k, packed + s->at, k); s->at += k; *b = in_end - k; return k; }
static int push(void *d, unsigned char *b, unsigned k) { struct io *s = d; if (s->to + k > n || memcmp(plain + s->to, b, k)) { s->ok = 0; return 1; } s->to += k; return 0; }
int main(int c, char **v) {
    static const int ins[] = {0, 1, 15, 16, 700, 16384, 1 << 30}, outs[] = {0, 1, 2, 3, 63, 257, 258, 259, 260, 300, 1000, 4096, 32767, 32768, 33000, 1 << 30}, wbs[] = {9, 10, 12, 15};
    size_t max = atoi(v[1]), runs = 0; plain = malloc(max); packed = malloc(2 * max + 1000); in_end = guarded(2 * max + 1000); out_end = guarded(max + 1);
    for (int a = 2; a < c; a++) for (int level = 1; level <= 9; level += 4) for (int w = 0; w < 4; w++) {
        const char *name = strrchr(v[a], '/') + 1; int wb = wbs[w]; z_stream z; FILE *f = fopen(v[a], "rb"); if (!f) return 2;
        fseek(f, level * 40000, SEEK_SET); n = fread(plain, 1, max, f); fclose(f); seed = a * 100 + w + level;
        if (getenv("REPEAT")) { /* mostly longest matches, with distances around the size of an output piece */
            size_t p = 0, d = 0; for (size_t i = 0; i < n; i++) { if (!p--) { p = 500 + rnd(9000); d = 1 + rnd(rnd(2) ? 40 : 1500); } if (i >= d && rnd(2000)) plain[i] = plain[i - d]; } }
        memset(&z, 0, sizeof z); if (deflateInit2(&z, level, 8, -wb, 9, 0)) return 2;
        z.next_in = plain; z.avail_in = n; z.next_out = packed; z.avail_out = 2 * max + 1000; if (deflate(&z, Z_FINISH) != Z_STREAM_END) return 2;
        m = z.total_out; deflateEnd(&z);
        for (int i = 0; i < 7; i++) for (int o = 0; o < 16; o++) {
            size_t at = 0, to = 0; int rc = 0; if ((ins[i] == 1 || outs[o] && outs[o] < 4) && (i + o + w + level) % 5) continue;
            memset(&z, 0, sizeof z); if (inflateInit2(&z, -wb)) return 2;
            while (rc == Z_OK || rc == Z_BUF_ERROR) {
                size_t k = ins[i] ? ins[i] : 1 + rnd(3000), l = outs[o] ? outs[o] : 1 + rnd(3000); if (k > m - at) k = m - at; if (l > n - to + 1) l = n - to + 1;
                memcpy(in_end - k, packed + at, k); z.next_in = in_end - k; z.avail_in = k; z.next_out = out_end - l; z.avail_out = l;
                rc = inflate(&z, Z_NO_FLUSH); at += k - z.avail_in; l -= z.avail_out;
                if (to + l > n || memcmp(plain + to, z.next_out - l, l)) bad("inflate", name, wb, ins[i], outs[o], to, rc);
                to += l; if (rc == Z_BUF_ERROR && k && !l && k == z.avail_in) break;
            }
            if (rc != Z_STREAM_END || to != n) bad("inflate end", name, wb, ins[i], outs[o], to, rc);
            inflateEnd(&z); runs++;
        }
        for (int i = 0; i < 7; i++) {
            struct io s = {0, 0, ins[i], 1}; unsigned char *window = guarded(1 << wb) - (1 << wb); int rc; memset(&z, 0, sizeof z);
            if (inflateBackInit(&z, wb, window)) return 2;
            rc = inflateBack(&z, pull, &s, push, &s); if (rc != Z_STREAM_END || !s.ok || s.to != n) bad("inflateBack", name, wb, ins[i], 0, s.to, rc);
            inflateBackEnd(&z); runs++;
        }
    }
    printf("%zu runs correct\n", runs); return 0; }
