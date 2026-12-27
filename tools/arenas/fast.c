// The slow loops of the arena tools: gcc -O3 -march=native -ffast-math -fopenmp -shared -fPIC fast.c -o fast.so -lm
#include <math.h>
#include <stdlib.h>
#include <string.h>

static inline float sample(const float *h, int w, int H, float x, float y) {
    if (x < 0) x = 0; if (y < 0) y = 0;
    if (x > w - 1.001f) x = w - 1.001f; if (y > H - 1.001f) y = H - 1.001f;
    int i = (int)x, j = (int)y; float u = x - i, v = y - j; const float *p = h + j * w + i;
    return (p[0] * (1 - u) + p[1] * u) * (1 - v) + (p[w] * (1 - u) + p[w + 1] * u) * v;
}

// Drops of water carve the land and leave sediment. Heights are in cells.
void erode(float *h, float *wear, int w, int H, long drops, unsigned seed, float power) {
    for (long n = 0; n < drops; n++) {
        float x = 1 + (w - 3) * (rand_r(&seed) / (float)RAND_MAX), y = 1 + (H - 3) * (rand_r(&seed) / (float)RAND_MAX);
        float dx = 0, dy = 0, speed = 1, water = 1, load = 0;
        for (int s = 0; s < 90; s++) {
            int i = (int)x, j = (int)y; float u = x - i, v = y - j; float *p = h + j * w + i;
            float gx = (p[1] - p[0]) * (1 - v) + (p[w + 1] - p[w]) * v, gy = (p[w] - p[0]) * (1 - u) + (p[w + 1] - p[1]) * u;
            float old = sample(h, w, H, x, y);
            dx = dx * 0.12f - gx * 0.88f; dy = dy * 0.12f - gy * 0.88f;
            float len = sqrtf(dx * dx + dy * dy); if (len < 1e-5f) break;
            dx /= len; dy /= len; x += dx; y += dy;
            if (x < 1 || y < 1 || x > w - 3 || y > H - 3) break;
            float drop = sample(h, w, H, x, y) - old, room = fmaxf(-drop, 0.01f) * speed * water * 7.0f * power;
            float q; // what is left here, or taken when below zero
            if (load > room || drop > 0) q = drop > 0 ? fminf(drop, load) : (load - room) * 0.28f;
            else q = -fminf((room - load) * 0.32f, -drop);
            load -= q;
            float a = (1 - u) * (1 - v), b = u * (1 - v), c = (1 - u) * v, d = u * v;
            p[0] += q * a; p[1] += q * b; p[w] += q * c; p[w + 1] += q * d;
            if (wear) wear[j * w + i] += q;
            speed = sqrtf(fmaxf(speed * speed - drop * 3.5f, 0.02f)); water *= 0.985f;
        }
    }
}

// Paints with strokes that follow the shapes: an anisotropic Kuwahara filter. rgb is w*h*3,
// `flow` holds the direction (cos, sin) and how strongly it is directed, `radius` one size per pixel.
void strokes(const float *in, const float *flow, const float *radius, float *out, int w, int h) {
#pragma omp parallel for schedule(dynamic, 8)
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
        const float *f = flow + 3 * (y * w + x); float r = radius[y * w + x], *o = out + 3 * (y * w + x);
        if (r < 0.8f) { memcpy(o, in + 3 * (y * w + x), 12); continue; }
        float a = r * (1 + 1.1f * f[2]), b = r / (1 + 1.1f * f[2]);
        int R = (int)ceilf(a); float m[8][3] = {{0}}, s[8] = {0}, k[8] = {0};
        for (int j = -R; j <= R; j++) for (int i = -R; i <= R; i++) {
            float u = (i * f[0] + j * f[1]) / a, v = (-i * f[1] + j * f[0]) / b, d = u * u + v * v;
            if (d > 1) continue;
            int X = x + i, Y = y + j; X = X < 0 ? 0 : X >= w ? w - 1 : X; Y = Y < 0 ? 0 : Y >= h ? h - 1 : Y;
            const float *c = in + 3 * (Y * w + X); float g = expf(-2.5f * d), l = c[0] * .3f + c[1] * .59f + c[2] * .11f;
            float t = (atan2f(v, u) + 3.14159265f) * 1.2732395f; int q = (int)t; float e = t - q;
            for (int z = 0; z < 2; z++) { int n = (q + z) & 7; float W = g * (z ? e : 1 - e) + (d < 0.02f ? 0.125f : 0);
                m[n][0] += W * c[0]; m[n][1] += W * c[1]; m[n][2] += W * c[2]; s[n] += W * l * l; k[n] += W; }
        }
        float sum[3] = {0}, all = 0;
        for (int n = 0; n < 8; n++) if (k[n] > 0) {
            float A = m[n][0] / k[n], B = m[n][1] / k[n], C = m[n][2] / k[n], l = A * .3f + B * .59f + C * .11f;
            float var = fabsf(s[n] / k[n] - l * l), W = 1.0f / (1 + powf(var * 6000.0f, 3.0f));
            sum[0] += W * A; sum[1] += W * B; sum[2] += W * C; all += W;
        }
        for (int c = 0; c < 3; c++) o[c] = all > 1e-9f ? sum[c] / all : in[3 * (y * w + x) + c];
    }
}
