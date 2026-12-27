// What all the arena shaders share. tools/arenas says what the pictures hold.
uniform sampler2D grain; // random numbers
uniform vec4 view;       // the part of the picture on the screen: corner and size
uniform vec2 gaze;       // how far the view leans after the pointer, -1 to 1
uniform vec2 points;     // how large the area is
uniform float time;
uniform float moving;    // 1, or 0 for a still picture
uniform int scene;       // Plains, Island, Swamp, Mountain, Forest

const int PLAINS = 0, ISLAND = 1, SWAMP = 2, MOUNTAIN = 3, FOREST = 4;
const vec2 WIDE = vec2(16.0 / 9.0, 1.0);
const float TAN = 0.4040262; // of half the height of the view, as in tools/arenas/kit.py

// Smooth random numbers from 0 to 1.
vec4 rough(vec2 p) {
    vec2 cell = floor(p), part = fract(p);
    return textureLod(grain, (cell + 0.5 + part * part * (3.0 - 2.0 * part)) / 256.0, 0.0);
}
vec4 chance(float n) { return textureLod(grain, (vec2(mod(n, 256.0), floor(n / 256.0)) + 0.5) / 256.0, 0.0); }

float hills(vec2 p) {
    float sum = 0.0, weight = 0.5;
    p = mat2(0.80, 0.60, -0.60, 0.80) * p; // so that no lines show along the picture
    for (int i = 0; i < 5; i++) {
        sum += weight * rough(p).r;
        p = mat2(1.62, 1.22, -1.22, 1.62) * p + 17.3;
        weight *= 0.5;
    }
    return sum / 0.96875;
}

// Where on the ground a point of the picture is, and the other way around.
vec2 ground_at(vec2 uv) {
    vec2 v = vec2((uv.x * 2.0 - 1.0) * WIDE.x, 1.0 - uv.y * 2.0) * TAN;
    vec3 d = vec3(v.x, v.y * 0.829038 + 0.559193, v.y * 0.559193 - 0.829038);
    return vec2(0.0, -8.1) + d.xy * (-12.0 / d.z);
}
vec2 seen_at(vec3 at) {
    vec3 p = at - vec3(0.0, -8.1, 12.0);
    float y = p.y * 0.829038 + p.z * 0.559193, z = p.y * 0.559193 - p.z * 0.829038;
    return vec2(p.x / z / TAN / WIDE.x + 1.0, 1.0 - y / z / TAN) * 0.5;
}

// Showers come and go, rarely on the plains. On the mountain it is ash.
float rainfall() {
    float often = scene == PLAINS ? 0.74 : scene == ISLAND ? 0.55 : scene == SWAMP ? 0.40 : scene == MOUNTAIN ? 0.45 : 0.62;
    return moving * smoothstep(often, often + 0.16, hills(vec2(time / 38.0, float(scene) * 9.0 + 3.0)));
}

float flicker(vec2 p) {
    return 0.72 + 0.34 * rough(vec2(time * 3.1, p.x * 0.35 + p.y * 0.2)).g + 0.22 * rough(vec2(time * 9.0, 40.0 + p.x * 0.5)).r;
}
