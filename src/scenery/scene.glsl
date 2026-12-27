// Puts the layers of an arena together, with everything that flows, burns and drifts between them.
// Light is linear here and can be brighter than the screen. What is left over in the alpha is how
// much of the sky is in view, which the shafts of light come from.
uniform sampler2D sky, far, mid, world_fire;                 // the world behind the stage
uniform sampler2D ground, ground_fire, shape, kind, way;     // the ground under the cards
uniform sampler2D near, near_fire, near_shape, front;        // what stands on it, and close to the eye
uniform sampler2D mirror, slab;
uniform vec4 zones[16]; // the places for piles: corner and size, 0 to 1
uniform int zone_count;

in vec2 place;
out vec4 shown;

const vec2 SUN = vec2(-0.66, -0.75); // where the light comes from, on the picture
const vec3 MANA[5] = vec3[5](vec3(1.0, 0.80, 0.34), vec3(0.20, 0.66, 1.0), vec3(0.42, 1.0, 0.36), vec3(1.0, 0.27, 0.05), vec3(0.34, 1.0, 0.42));
const vec3 HAZE[5] = vec3[5](vec3(0.92, 0.74, 0.52), vec3(0.52, 0.70, 0.84), vec3(0.17, 0.20, 0.16), vec3(0.26, 0.10, 0.075), vec3(0.46, 0.56, 0.36));
const vec3 INLAY[5] = vec3[5](vec3(0.86, 0.62, 0.26), vec3(0.62, 0.72, 0.74), vec3(0.42, 0.44, 0.34), vec3(0.74, 0.42, 0.20), vec3(0.56, 0.46, 0.22));

// How much of a picture one pixel on the screen covers. Lookups in branches can't tell by themselves.
float span;
vec4 pick(sampler2D t, vec2 uv) { return textureLod(t, uv, max(0.0, log2(float(textureSize(t, 0).x) * span))); }

vec3 day(vec4 t) { return pow(t.rgb, vec3(2.2)) * 1.6; }
vec3 fire(vec4 t) { return pow(t.rgb, vec3(2.2)) * 6.0; }

// Slowly shifting cells: how far the edge of the nearest one is, and a number for each.
vec2 cells(vec2 p, float speed) {
    vec2 home = floor(p), part = fract(p);
    float first = 9.0, second = 9.0, number = 0.0;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        vec4 c = textureLod(grain, (home + vec2(x, y) + 0.5) / 256.0, 0.0);
        float away = length(vec2(x, y) + 0.5 + 0.36 * sin(time * speed * (0.35 + 0.4 * c.ba) + 6.3 * c.rg) - part);
        if (away < first) { second = first; first = away; number = c.b; } else second = min(second, away);
    }
    return vec2(second - first, number);
}

// Thin bright lines that wander and meet, as light does under waves.
float net(vec2 p) {
    p += 0.55 * vec2(hills(p * 0.9 + time * 0.1), hills(p * 0.9 + 40.0 - time * 0.08));
    return exp(-cells(p, 1.6).x * 9.0) * 0.75 + exp(-cells(p.yx * 1.7 + 11.0, 1.6).x * 8.0) * 0.35;
}

// Follows a current without stretching: two copies that take turns starting over.
vec3 crust(vec2 p, vec2 current, float heat) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 2; i++) {
        float age = fract(time * 0.055 + 0.5 * float(i));
        vec2 q = (p - current * age * 3.4) * 1.5 + 7.7 * float(i);
        q += 0.9 * vec2(hills(p * 1.1 + 3.0), hills(p * 1.1 + 31.0));
        vec2 plate = cells(q, 0.25);
        float swirl = hills(q * 1.9 + 1.7 * hills(q * 0.8 - time * 0.03));
        float open = 1.0 - smoothstep(0.02, 0.10 + 0.50 * heat, plate.x);
        float warm = clamp(0.10 + open * (0.42 + 0.72 * swirl) + 0.24 * heat * swirl + 0.10 * (plate.y - 0.5), 0.0, 1.0);
        vec3 c = mix(vec3(0.012, 0.006, 0.006), vec3(0.55, 0.035, 0.004), smoothstep(0.10, 0.36, warm));
        c = mix(c, vec3(2.6, 0.42, 0.03), smoothstep(0.34, 0.64, warm));
        c = mix(c, vec3(5.0, 1.8, 0.30), smoothstep(0.70, 1.0, warm));
        c += vec3(0.05, 0.02, 0.012) * hills(q * 9.0) * (1.0 - open);
        sum += c * (1.0 - abs(age * 2.0 - 1.0));
    }
    return sum;
}

// The depth of the water without the steps that numbers from 0 to 255 have.
float depth(vec2 uv) {
    vec2 e = 0.75 / vec2(textureSize(kind, 3));
    return 0.25 * (textureLod(kind, uv - e, 3.0).r + textureLod(kind, uv + e, 3.0).r
        + textureLod(kind, uv + vec2(e.x, -e.y), 3.0).r + textureLod(kind, uv + vec2(-e.x, e.y), 3.0).r);
}

// Rings where drops fall. Gives how the surface leans.
vec2 rings(vec2 p, float many, float amount) {
    vec2 lean = vec2(0.0);
    for (int i = 0; i < 3; i++) {
        vec2 q = p * many + 5.3 * float(i), home = floor(q);
        vec4 c = textureLod(grain, (home + 0.5) / 256.0, 0.0);
        float turn = time * (0.9 + 0.5 * c.r) + c.g * 9.0;
        vec4 d = textureLod(grain, (home + 0.5 + floor(turn) * 7.0) / 256.0, 0.0);
        if (d.a > amount) continue;
        float age = fract(turn);
        vec2 from = fract(q) - 0.3 - 0.4 * d.rg;
        float wave = length(from) - age * 0.34;
        lean += normalize(from + 1e-4) * sin(wave * 62.0) * exp(-wave * wave * 420.0) * (1.0 - age);
    }
    return lean;
}

float fog(vec2 p, float speed) {
    return hills(p + vec2(time * 0.030 * speed, 0.0) + 0.7 * hills(p * 1.6 - time * 0.02 * speed));
}

// Smoke from the crater, lit from below.
vec4 plume(vec2 w) {
    vec2 q = (w - vec2(0.185, 0.480)) * vec2(8.89, 1.0); // as wide as high
    float up = -q.y;
    if (up < -0.02) return vec4(0.0);
    q.x -= 0.55 * up * up * 4.0 + 0.10 * up;
    float wide = 0.13 + 1.25 * up;
    vec2 s = vec2(q.x / wide * 0.9, up * 3.4 - time * 0.055);
    float body = hills(s * 2.3 + 0.9 * hills(s * 3.1 + vec2(0.0, -time * 0.03)));
    float edge = 1.0 - smoothstep(0.25, 1.0, abs(q.x) / wide + 0.55 * (0.5 - body) * 2.0);
    float thick = clamp(edge * 1.5, 0.0, 1.0) * smoothstep(-0.02, 0.05, up);
    float bulge = hills(s * 2.3 + vec2(0.12, 0.10) + 0.9 * hills(s * 3.1 + vec2(0.0, -time * 0.03))) - body;
    vec3 c = vec3(0.060, 0.045, 0.055) * (0.8 + 2.6 * body * body) + vec3(0.10, 0.07, 0.09) * clamp(bulge * 6.0, 0.0, 1.0);
    c += vec3(1.7, 0.36, 0.06) * exp(-up * 6.5) * (0.35 + body) * (0.7 + 0.5 * rough(vec2(time * 0.8, 2.0)).r);
    // Now and then a soft flash inside it.
    float when = time * 0.21, strike = step(0.80, chance(floor(when) + 900.0).r) * exp(-fract(when) * 14.0);
    c += vec3(0.55, 0.50, 0.95) * strike * smoothstep(0.35, 0.75, body) * 0.9;
    return vec4(c, thick * 0.96);
}

vec3 world(vec2 uv, float rain) {
    // A band behind the far edge of the ground, never stretched, with its horizon 0.7 of the way down.
    float high = points.y / view.w * view.z / points.x * WIDE.x * 0.972 / 0.20;
    vec2 w = vec2(0.5 + (uv.x - 0.5) * 0.972, 0.7 + (uv.y - 0.245) * high);
    vec2 lean = gaze * vec2(0.6, 0.4 / 0.20);
    // Clouds drift: two copies that take turns starting over.
    vec2 s = w - lean * 0.0100;
    float age = fract(time / 70.0), other = fract(time / 70.0 + 0.5);
    vec2 drift = vec2(-0.05, -0.006);
    vec3 c = mix(day(pick(sky, s + drift * (other - 0.5))), day(pick(sky, s + drift * (age - 0.5))), 1.0 - abs(age * 2.0 - 1.0));
    float light = 1.0 - 0.35 * rain;
    c *= light;
    if (scene == MOUNTAIN) {
        vec4 smoke = plume(s);
        c = mix(c, smoke.rgb, smoke.a);
    }
    float low = smoothstep(0.25, 0.70, w.y); // toward the horizon
    float open = 1.0 - 0.6 * rain;

    vec2 q = w - lean * 0.0085;
    vec4 t = pick(far, q);
    float shade = mix(0.72, 1.18, smoothstep(0.36, 0.64, hills(q * vec2(10.0, 1.2) + time * vec2(0.018, 0.0))));
    c = mix(c, day(t) * shade * light, t.a);
    open *= 1.0 - t.a;
    vec3 hot = fire(pick(world_fire, q));
    if (scene == ISLAND || scene == FOREST) { // falling water, and lit windows
        float fall = hills(vec2(q.x * 1400.0, q.y * 34.0 - time * 0.9)) * 0.65 + hills(vec2(q.x * 520.0, q.y * 14.0 - time * 0.5)) * 0.5;
        vec3 loose = fire(textureLod(world_fire, q, 2.6));
        hot = mix(hot, loose * 1.15, 0.75) * (0.10 + 1.15 * smoothstep(0.34, 0.80, fall));
    } else {
        float run = hills(vec2(q.x * 120.0, q.y * 26.0 - time * 0.10));
        hot *= 0.62 + 0.75 * run + 0.10 * sin(time * 0.7);
    }
    float amount = scene == SWAMP ? 0.44 : scene == FOREST ? 0.20 : scene == ISLAND ? 0.24 : scene == PLAINS ? 0.30 : 0.52;
    float veil = amount * low * smoothstep(0.30, 0.78, fog(q * vec2(14.0, 2.6), 1.0) + 0.25 * low);
    c = mix(c + hot, HAZE[scene] * light, veil);

    q = w - lean * 0.0060;
    t = pick(mid, q);
    c = mix(c, day(t) * light * mix(0.86, 1.10, shade) , t.a);
    open *= 1.0 - t.a;
    veil = amount * smoothstep(0.52, 0.82, w.y) * smoothstep(0.34, 0.74, fog(q * vec2(9.2, 2.2) + 20.0, 1.7) + 0.18 * low);
    c = mix(c, HAZE[scene] * light * 1.08, veil * 0.85);
    shown.a = open * smoothstep(0.90, 0.25, w.y);
    return c;
}

// Flames, from tools/arenas: where they stand on the picture, their size, and how high.
vec3 flames(vec2 uv) {
    vec3 sum = vec3(0.0);
    for (int i = scene * 8; i < scene * 8 + 8; i++) {
        vec4 at = LAMPS[i];
        if (at.z == 0.0) continue;
        vec2 p = (uv + gaze * vec2(0.0022, 0.0014) * at.w - at.xy) * WIDE / at.z;
        if (abs(p.x) > 3.0 || abs(p.y) > 4.0) continue;
        float up = -p.y, beat = time * (at.z > 0.02 ? 1.0 : 0.6) + float(i) * 7.0;
        vec2 q = p + vec2(0.34 * up * (rough(vec2(beat * 1.7, up * 1.6 - beat * 2.2)).r - 0.5), 0.0);
        float curl = hills(vec2(q.x * 2.2 + 4.0 * float(i), q.y * 1.7 + beat * 2.6));
        float wide = 0.52 * sqrt(clamp(up + 0.30, 0.0, 1.0)) * (1.0 - smoothstep(0.1, 2.0, up)) + 0.02;
        float body = smoothstep(1.0, 0.25, abs(q.x) / wide + (1.0 - curl) * smoothstep(-0.2, 1.5, up) * 1.35) * smoothstep(-0.32, -0.12, up) * smoothstep(1.7, 0.9, up);
        sum += mix(vec3(3.4, 0.55, 0.04), vec3(7.0, 3.6, 0.9), body * smoothstep(1.3, -0.1, up)) * body;
        sum += (scene == SWAMP ? vec3(0.95, 0.55, 0.16) : vec3(1.0, 0.36, 0.07)) * 0.34 * exp(-dot(p, p) * 0.75) * flicker(vec2(float(i) * 9.0));
    }
    return sum;
}

float box(vec2 p, vec2 half_, float r) {
    vec2 q = abs(p) - half_ + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

// A hewn slab with a bed cut into it, for every pile of cards.
vec3 slabs(vec3 c, vec2 uv, float light) {
    vec2 p = place * points;
    for (int i = 0; i < zone_count; i++) {
        vec2 half_ = zones[i].zw * points * 0.5, q = p - zones[i].xy * points - half_;
        float rim = clamp(half_.x * 0.15, 5.0, 11.0);
        float d = box(q, half_ + rim, rim * 0.9);
        if (d > 30.0) continue;
        c *= mix(0.30, 1.0, smoothstep(-6.0, 20.0, box(q + SUN * rim, half_ + rim, rim)));
        if (d > 0.5) continue;
        float in_ = box(q, half_, 4.0);
        vec2 e = vec2(0.8, 0.0);
        bool deep = in_ < 0.0;
        vec3 stone = day(textureLod(slab, (p + (deep ? gaze * 3.0 + 40.0 : vec2(0.0)) + float(i) * 171.0) / 420.0, max(0.0, log2(1024.0 / 420.0 * points.x * span / view.z))));
        vec2 slope = vec2(box(q + e, half_ + rim, rim * 0.9) - box(q - e, half_ + rim, rim * 0.9), box(q + e.yx, half_ + rim, rim * 0.9) - box(q - e.yx, half_ + rim, rim * 0.9)) / 1.6;
        float bevel = smoothstep(-rim * 0.30, 0.0, d);
        float lit = 1.0 + 0.85 * bevel * dot(slope, SUN);
        vec2 cut = vec2(box(q + e, half_, 4.0) - box(q - e, half_, 4.0), box(q + e.yx, half_, 4.0) - box(q - e.yx, half_, 4.0)) / 1.6;
        lit -= 0.75 * smoothstep(-2.4, -0.4, in_) * step(in_, 0.6) * dot(cut, SUN);
        if (deep) lit *= 0.42 * mix(0.35, 1.0, smoothstep(1.0, 11.0, -box(q - SUN * 5.0, half_, 4.0)));
        stone *= max(lit, 0.0) * light;
        // Metal let into the stone, with mana running through it.
        float line = smoothstep(1.0, 0.0, abs(in_ - rim * 0.42) - 0.7);
        float glint = 0.55 + 0.9 * pow(rough(vec2((q.x - q.y) * 0.022 + gaze.x * 1.6 + time * 0.05, float(i))).r, 2.0);
        stone = mix(stone, INLAY[scene] * glint * light * 0.55, line * 0.9);
        float run = pow(hills(vec2(atan(q.y, q.x) * 1.6 + float(i) * 3.0, time * 0.13)), 3.0);
        stone += MANA[scene] * (line * 0.9 + 0.10 * exp(-abs(in_ - rim * 0.42) * 0.35)) * run * 0.9;
        stone += stone * fire(textureLod(ground_fire, uv, 4.0)) * 0.9;
        c = mix(c, stone, smoothstep(0.5, -0.5, d));
    }
    return c;
}

void main() {
    vec2 uv = view.xy + place * view.zw;
    span = abs(dFdx(uv.x));
    float rain = rainfall();
    if (scene == MOUNTAIN) { // hot air bends the light
        float heat = textureLod(kind, uv, 5.5).r * 0.8 + 0.20 * smoothstep(0.34, 0.2, uv.y);
        uv += (rough(vec2(uv.x * 34.0, uv.y * 46.0 + time * 2.4)).rg - 0.5) * 0.0026 * heat / WIDE;
    }
    float edge = abs(uv.x * 2.0 - 1.0);
    vec2 at = ground_at(uv);

    vec4 g = pick(ground, uv);
    vec3 c = vec3(0.0);
    shown.a = 0.0;
    if (g.a < 0.999) c = world(uv, rain);

    // The sun moves behind clouds, and in the forest behind branches.
    float gust = hills(at * 0.16 - time * vec2(0.22, 0.10));
    float cloud = smoothstep(0.30, 0.62, hills(at * 0.075 + time * vec2(0.030, 0.012)));
    float clear = mix(scene == MOUNTAIN || scene == SWAMP ? 0.72 : 0.42, 1.12, cloud) * (1.0 - 0.55 * rain);
    if (scene == FOREST) {
        vec2 shake = 0.20 * vec2(sin(time * 0.43), cos(time * 0.35)) + 0.5 * gust;
        clear *= mix(0.25, 1.45, smoothstep(0.44, 0.62, hills(at * 0.42 + shake)));
    }
    float glow = flicker(at) * 0.75;

    if (g.a > 0.001) {
        vec4 s = pick(shape, uv), k = pick(kind, uv), v = pick(way, uv);
        vec2 lean = s.rg * 2.0 - 1.0;
        float wet = clamp(k.b * (0.35 + 1.0 * rain) + 0.10 * rain, 0.0, 1.0);
        vec3 base = day(g), hot = fire(pick(ground_fire, uv)) * glow;
        vec3 light = base * (1.0 - s.b * (1.0 - clear));
        light = light * mix(1.0, 0.62, wet * (1.0 - 0.4 * k.b)) + hot;
        // Wet stone shows what stands over it.
        vec2 drops = rain > 0.01 && scene != MOUNTAIN ? rings(at, 1.6, 0.55 * rain) : vec2(0.0);
        if (wet > 0.02 && scene != MOUNTAIN) {
            vec2 m = uv + (lean * 0.030 + drops * 0.012) * vec2(1.0, -1.0);
            light += day(textureLod(mirror, m, 1.0 + 2.5 * (1.0 - wet))) * smoothstep(0.45, 1.0, wet) * (scene == SWAMP ? 0.07 : 0.17);
        }
        if (scene == MOUNTAIN) {
            float melt = smoothstep(0.30, 0.62, k.r + 0.10 * (hills(at * 2.4) - 0.5));
            vec2 current = v.rg * 2.0 - 1.0;
            float heat = clamp(0.35 + 0.75 * (hills(at * 0.35 + vec2(0.0, time * 0.03)) - 0.5) + 0.35 * smoothstep(0.5, 1.0, k.r), 0.05, 1.0);
            vec3 lava = crust(at, current, heat);
                        light = mix(light, lava, melt);
        } else if (k.r > 0.004) {
            // Water: the bed bent by the waves, light playing on it, and the sky on top.
            float deep = k.r, sea = scene == ISLAND ? smoothstep(0.12, 0.5, deep) : 0.0;
            vec2 current = v.rg * 2.0 - 1.0;
            float wash = scene == ISLAND ? 0.020 * sin(time * 0.6 + 4.0 * rough(at * 0.7).r) + 0.010 * sin(time * 1.3 + at.y * 3.0) : 0.0;
            float cover = smoothstep(0.012, 0.045, deep + wash * (1.0 - step(0.9, v.b)));
            vec2 q = at * vec2(1.3, 1.9) - current * time * 0.8;
            mat2 turned = mat2(0.80, 0.60, -0.60, 0.80); // so that no squares show
            vec2 wave = (rough(q * 1.2 + time * vec2(0.42, 0.27)).rg - 0.5) * 0.5 + (rough(turned * q * 3.4 - time * vec2(0.5, 0.41)).ba - 0.5) * 0.34 + (rough(turned * turned * q * 8.0 + time * 0.7).rg - 0.5) * 0.14;
            wave *= scene == SWAMP ? 0.30 : mix(0.45, 1.25, sea);
            wave += drops * 0.8;
            vec3 bed = day(textureLod(ground, uv + wave * 0.010 * min(deep * 3.0, 1.0) / WIDE, 0.0));
            vec3 through = scene == SWAMP ? vec3(4.2, 2.6, 4.6) : scene == FOREST ? vec3(3.0, 1.3, 1.7) : vec3(3.6, 0.85, 0.62);
            vec3 body = scene == SWAMP ? vec3(0.012, 0.022, 0.012) : scene == FOREST ? vec3(0.015, 0.05, 0.035) : scene == PLAINS ? vec3(0.03, 0.12, 0.14) : vec3(0.006, 0.075, 0.13);
            vec3 pass = exp(-through * deep * (scene == ISLAND ? 1.7 : 1.4));
            float bright = 1.0 - s.b * (1.0 - clear);
            bed *= 1.0 + (scene == SWAMP ? 0.0 : 2.2) * net(at * 1.5) * exp(-deep * 2.6) * smoothstep(0.02, 0.10, deep) * clear;
            vec3 water = bed * pass * bright + body * (1.0 - pass) * (0.5 + 0.8 * clear) + hot * pass * 0.6;
            float bounce = 0.05 + 0.55 * pow(clamp(1.0 - 0.80 + 0.5 * length(wave), 0.0, 1.0), 1.5);
            if (scene == SWAMP) bounce *= 0.35;
            water += day(pick(mirror, clamp(uv + wave * vec2(0.055, -0.075), 0.002, 0.998))) * bounce * (1.0 - 0.3 * rain);
            // Small, turned ripples glitter. The waves themselves are too even for it and would flash in blocks.
            vec2 fine = wave + (rough(turned * at * 17.0 + time * 0.9).rg - 0.5) * 0.9 + (rough(turned * turned * at * 31.0 - time * 1.3).ba - 0.5) * 0.7;
            float spark = pow(max(0.0, dot(normalize(vec3(-fine, 1.0)), normalize(vec3(SUN.x, -SUN.y, 1.5)))), 700.0);
            water += vec3(1.0, 0.92, 0.75) * spark * 3.0 * clear * (scene == SWAMP ? 0.15 : 1.0);
            // Fire standing over it glitters.
            water += fire(textureLod(near_fire, uv + wave * vec2(0.012, -0.04) - vec2(0.0, 0.016), 4.6)) * 0.8 * glow;
            if (scene == ISLAND) {
                float even = depth(uv), roll = even * 26.0 + time * 0.75 + 3.0 * hills(at * 0.5) + 0.8 * hills(at * 2.0);
                float crest = pow(0.5 + 0.5 * sin(roll), 10.0), trail = pow(0.5 + 0.5 * sin(roll - 0.9), 3.0);
                float lace = smoothstep(0.55, 0.92, 1.0 - abs(2.0 * hills(at * 4.6 + wave) - 1.0));
                float foam = (crest * (0.4 + 0.6 * lace) + 0.5 * trail * lace) * smoothstep(0.30, 0.62, hills(at * 0.8 + time * 0.03)) * exp(-even * 3.6) * smoothstep(0.12, 0.45, even) * sea * 1.6;
                float shore = (deep + wash - 0.035) / 0.030;
                foam += exp(-shore * shore) * (0.25 + 0.75 * lace) * smoothstep(0.03, 0.10, even) * step(v.b, 0.2) * 0.8;
                water = mix(water, vec3(0.80, 0.90, 0.92) * (0.35 + 0.65 * clear), clamp(foam, 0.0, 0.9));
            } else {
                float rim = (deep - 0.03) / 0.022;
                water += vec3(0.20, 0.24, 0.20) * exp(-rim * rim) * hills(at * 5.0 + time * 0.1) * 0.35 * clear;
            }
            light = mix(light, water, cover);
        }
        // Mana wakes in the carvings and runs outward.
        float far_ = length(at - vec2(0.0, -0.35));
        float run = pow(0.5 + 0.5 * sin(far_ * 1.15 - time * 0.55 + 3.0 * hills(at * 0.5 + time * 0.05)), 8.0);
        light += MANA[scene] * v.b * (0.035 + 0.27 * run);
        light += MANA[scene] * smoothstep(0.02, 0.5, textureLod(way, uv, 3.2).b) * run * 0.030;
        float pulse = 0.35 + 1.1 * hills(at * 0.45 + vec2(time * 0.10, -time * 0.16));
        light += (scene == MOUNTAIN ? mix(vec3(0.7, 0.07, 0.01), vec3(2.6, 0.70, 0.10), k.g) : MANA[scene]) * k.g * pulse;
        // Calm under the cards.
        light *= mix(0.80, 1.0, smoothstep(0.55, 1.05, length((uv - vec2(0.5, 0.56)) * vec2(1.7, 1.9))));
        c = mix(c, light, g.a);
        shown.a *= 1.0 - g.a;
    }

    // What stands on the ground leans with the view, from the foot up, and bends in the wind.
    vec4 stands = textureLod(near_shape, uv, 2.0);
    vec2 q = uv + gaze * vec2(0.0022, 0.0014) * stands.b * 6.0;
    float wind = scene == MOUNTAIN ? 0.4 : 1.0 + rain;
    vec2 bend = vec2(1.0, 0.35) * (gust - 0.42) * 0.0075 + vec2(0.0011, 0.0006) * sin(time * vec2(2.1, 1.7) + at.yx * 3.1 + 9.0 * rough(at * 1.7).rg);
    q -= bend * wind * stands.g * smoothstep(0.0, 0.25, stands.b) * step(uv.y, 0.999);
    vec4 n = pick(near, q);
    if (n.a > 0.002) {
        vec4 s = pick(near_shape, q);
        vec3 light = day(n) * (1.0 - s.r * (1.0 - clear)) * (1.0 + 0.35 * (gust - 0.45) * s.g);
        light *= mix(1.0, 0.74, rain * (scene == MOUNTAIN ? 0.0 : 0.7));
        c = mix(c, light + fire(pick(near_fire, q)) * glow, n.a);
        shown.a *= 1.0 - n.a;
    }
    c += flames(uv);

    // Fog lies low at the sides and the back, and drifts across.
    float amount = scene == SWAMP ? 0.46 : scene == FOREST ? 0.20 : scene == ISLAND ? 0.16 : scene == MOUNTAIN ? 0.24 : 0.07;
    float where = smoothstep(0.62, 1.02, edge) + smoothstep(0.36, 0.22, uv.y) * g.a;
    float lie = smoothstep(0.40, 0.78, fog(at * vec2(0.30, 0.42), 2.2)) * exp(-stands.b * 6.0 * n.a * 0.7);
    c = mix(c, HAZE[scene] * (0.55 + 0.45 * clear) + (scene == MOUNTAIN ? vec3(0.16, 0.03, 0.0) : vec3(0.0)), clamp(amount * where * lie * (1.0 + 0.5 * rain), 0.0, 0.8));

    q = uv + gaze * vec2(0.020, 0.014) - vec2(0.004, 0.002) * (gust - 0.4) * (scene == MOUNTAIN ? 0.0 : 1.0);
    vec4 f = pick(front, clamp(q, 0.001, 0.999));
    c = mix(c, day(f) * (0.6 + 0.4 * clear), f.a);
    shown.a *= 1.0 - f.a;

    if (zone_count > 0) c = slabs(c, uv, 0.55 + 0.35 * clear);
    shown.rgb = max(c, 0.0);
}
