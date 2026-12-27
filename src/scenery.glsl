// Lights and moves a table drawn by tools/make_scenes.py, which says what the pictures hold.
uniform sampler2D colors;
uniform sampler2D relief;
uniform sampler2D traits;
uniform sampler2D grain; // random numbers
uniform vec4 view;       // the part of the picture on the screen: corner and size
uniform vec2 pointer;    // where it is on the picture
uniform vec2 gaze;       // how far the view leans after the pointer, -1 to 1
uniform float time;
uniform int scene;       // in the order of SCENES

in vec2 place;
out vec4 shown;

const vec2 WIDE = vec2(16.0 / 9.0, 1.0);
const vec3 SUN = vec3(-0.52, -0.60, 0.61); // where the light in the pictures comes from

// Smooth random numbers from 0 to 1.
vec4 rough(vec2 p) {
    vec2 cell = floor(p), part = fract(p);
    return texture(grain, (cell + 0.5 + part * part * (3.0 - 2.0 * part)) / 256.0);
}

float hills(vec2 p) {
    float sum = 0.0, weight = 0.5;
    p = mat2(0.80, 0.60, -0.60, 0.80) * p; // so that no lines show along the picture
    for (int i = 0; i < 4; i++) {
        sum += weight * rough(p).r;
        p = mat2(1.62, 1.22, -1.22, 1.62) * p + 17.3;
        weight *= 0.5;
    }
    return sum / 0.9375;
}

// Slowly shifting cells: how far the edge of the nearest one is, and a number for each.
vec2 cells(vec2 p) {
    vec2 home = floor(p), part = fract(p);
    float first = 9.0, second = 9.0, number = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec4 chance = texture(grain, (home + vec2(x, y) + 0.5) / 256.0);
            vec2 at = vec2(x, y) + 0.5 + 0.36 * sin(time * (0.35 + 0.4 * chance.ba) + 6.3 * chance.rg) - part;
            float away = length(at);
            if (away < first) {
                second = first;
                first = away;
                number = chance.b;
            } else {
                second = min(second, away);
            }
        }
    }
    return vec2(second - first, number);
}

// Thin bright lines that wander and meet, as light does under waves.
float net(vec2 p) {
    p += 0.55 * vec2(hills(p * 0.9 + time * 0.1), hills(p * 0.9 + 40.0 - time * 0.08));
    float a = cells(p).x, b = cells(p.yx * 1.7 + 11.0).x;
    return exp(-a * 9.0) * 0.75 + exp(-b * 8.0) * 0.35;
}

// What flows, without the steps that the small picture has.
float level(vec2 uv) {
    vec2 size = vec2(textureSize(traits, 3));
    vec2 at = uv * size - 0.5, f = fract(at);
    at -= f;
    vec2 a = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0, d = f * f * f / 6.0;
    vec2 b = 2.0 / 3.0 - 0.5 * f * f * (2.0 - f), c = 1.0 - a - b - d;
    vec2 low = (at - 0.5 + b / (a + b)) / size, high = (at + 1.5 + d / (c + d)) / size;
    vec2 k = c + d;
    return mix(
        mix(textureLod(traits, low, 3.0).g, textureLod(traits, vec2(high.x, low.y), 3.0).g, k.x),
        mix(textureLod(traits, vec2(low.x, high.y), 3.0).g, textureLod(traits, high, 3.0).g, k.x),
        k.y);
}

// Glowing points that wander. Gives their light at p, and in `glow` what falls on the ground.
float motes(vec2 p, float many, vec2 drift, float size, float alive, out float glow) {
    float light = 0.0;
    glow = 0.0;
    vec2 q = p * many - drift * time;
    vec2 home = floor(q);
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 cell = home + vec2(x, y);
            vec4 chance = texture(grain, (cell + 0.5) / 256.0);
            if (chance.a > alive) continue;
            vec2 at = cell + 0.5 + 0.38 * sin(time * (0.3 + 0.5 * chance.rg) + 6.3 * chance.ba * 9.0);
            float away = length(q - at) / many;
            float blink = 0.55 + 0.45 * sin(time * (0.7 + chance.r) + 40.0 * chance.g);
            light += blink * (smoothstep(size, size * 0.35, away) + 0.35 * exp(-away * away / (size * size * 7.0)));
            glow += blink * max(0.0, 1.0 - away * many * 0.9);
        }
    }
    return light;
}

void main() {
    vec2 uv = view.xy + place * view.zw;
    float height = texture(relief, uv).b;
    // High things shift more than low ones when the view leans.
    uv -= gaze * (height - 0.38) * 0.0075 / WIDE;
    vec2 p = uv * WIDE;
    float edge = abs(uv.x * 2.0 - 1.0);

    // Wind bends whatever sways, in gusts that cross the table.
    float sway = textureLod(traits, uv, 3.0).b;
    float gust = hills(p * 2.2 - time * vec2(0.24, 0.10));
    if (scene == 1 || scene == 5) {
        float strong = scene == 1 ? 1.0 : 0.62;
        vec2 bend = vec2(1.0, 0.4) * (gust - 0.45) * 0.022;
        bend += vec2(0.0016, 0.0009) * sin(time * vec2(2.3, 1.9) + p.yx * 26.0 + 9.0 * rough(p * 9.0).rg);
        uv -= bend * strong * sway / WIDE;
    } else if (scene == 3) {
        uv += 0.0022 * sway * sin(time * vec2(0.6, 0.5) + p.yx * 9.0) / WIDE;
    }

    vec4 trait = texture(traits, uv);
    vec3 color = texture(colors, uv).rgb;
    vec2 lean = texture(relief, uv).rg * 2.0 - 1.0;
    float rugged = trait.r, flow = trait.g;
    vec3 shine = vec3(0.0); // light that is not reflected by the ground's own color
    float wet = 0.0;

    if (scene == 2) { // Island
        // How far out in the water, with the edge washing up and down the beach.
        float wash = 0.010 * sin(time * 0.55 + 5.0 * rough(p * 2.6).r) + 0.004 * sin(time * 1.1 + 30.0 * p.y);
        float ragged = 0.014 * (hills(p * 9.0) - 0.5);
        float deep = level(uv) * 0.4 + 0.04 - 0.094 + wash + ragged;
        float damp = smoothstep(-0.028, 0.0, deep);
        color *= 1.0 - 0.28 * damp * (1.0 - smoothstep(0.0, 0.02, deep));
        rugged = mix(rugged, 0.25, damp);
        wet = smoothstep(0.0, 0.007, deep);
        vec2 swell = p * vec2(7.0, 11.0) + time * vec2(0.35, 0.22);
        vec2 chop = p * vec2(23.0, 31.0) - time * vec2(0.5, 0.36);
        vec2 wave = (rough(swell).rg - 0.5) * 0.55 + (rough(chop).ba - 0.5) * 0.40;
        vec3 water = texture(colors, uv + wave * 0.010 / WIDE).rgb;
        water = mix(water, vec3(0.30, 0.62, 0.62), 0.55 * smoothstep(0.03, 0.0, deep));
        water *= 0.92 + 0.32 * (hills(p * 3.0 + time * 0.05) - 0.5);
        water += vec3(0.42, 0.78, 0.72) * net(p * 13.0) * 0.62 * exp(-max(deep, 0.0) * 15.0);
        color = mix(color, water, wet);
        lean = mix(lean, wave, wet);
        rugged = mix(rugged, 0.10, wet);
        // Waves roll in, break up and leave lace behind.
        float roll = deep * 62.0 + time * 0.62 + 3.0 * hills(p * 3.0) + 0.7 * hills(p * 11.0);
        float crest = pow(max(0.5 + 0.5 * sin(roll), 0.0), 9.0);
        float trail = pow(max(0.5 + 0.5 * sin(roll - 0.9), 0.0), 3.0);
        float lace = smoothstep(0.62, 0.95, 1.0 - abs(2.0 * hills(p * 30.0 + wave) - 1.0));
        float broken = smoothstep(0.30, 0.62, hills(p * 5.0 + time * 0.03));
        float foam = (crest * (0.45 + 0.55 * lace) + 0.45 * trail * lace) * broken * 0.8 * exp(-max(deep, 0.0) * 9.0);
        float rim = (deep - 0.004) / mix(0.002, 0.009, hills(p * 7.0 + 3.0));
        foam += exp(-rim * rim) * (0.25 + 0.75 * lace);
        color = mix(color, vec3(0.86, 0.94, 0.94), clamp(foam * wet, 0.0, 0.92));
        rugged = mix(rugged, 0.8, clamp(foam, 0.0, 1.0));
    } else if (scene == 3) { // Swamp
        wet = smoothstep(0.35, 0.75, flow);
        vec2 wave = (rough(p * vec2(9.0, 14.0) + time * vec2(0.12, 0.07)).rg - 0.5) * 0.30
            + (rough(p * vec2(28.0, 40.0) - time * vec2(0.16, 0.12)).ba - 0.5) * 0.14;
        // Rings spread where something touches the water.
        vec2 q = p * 5.0;
        vec4 chance = texture(grain, (floor(q) + 0.5 + floor(time * 0.16 + texture(grain, (floor(q) + 0.5) / 256.0).r) * 7.0) / 256.0);
        float age = fract(time * 0.16 + texture(grain, (floor(q) + 0.5) / 256.0).r);
        vec2 from = fract(q) - 0.35 - 0.3 * chance.gb;
        float far = length(from) - age * 0.26;
        wave += normalize(from + 1e-4) * 0.30 * sin(far * 150.0) * exp(-far * far * 1500.0) * (1.0 - age) * step(chance.a, 0.45);
        lean = mix(lean, wave, wet);
        // A pale sky, broken up by the ripples.
        shine += vec3(0.17, 0.21, 0.22) * wet * smoothstep(0.40, 0.72, hills(p * 4.0 + wave * 2.2));
    } else if (scene == 4) { // Mountain
        // Plates of crust drift on the lava. More of it is open where it is hotter.
        float bright = dot(color, vec3(0.4, 0.45, 0.15));
        vec2 q = p * vec2(15.0, 12.0) - vec2(0.0, time * 0.16);
        q += 1.6 * vec2(hills(p * 5.0 + time * 0.03), hills(p * 5.0 + 9.0 - time * 0.04));
        q += 0.35 * vec2(hills(p * 40.0), hills(p * 40.0 + 5.0));
        vec2 plate = cells(q);
        float heat = 0.55 * hills(q * 0.35 + vec2(time * 0.05, 3.0)) + 0.75 * bright;
        float open = 1.0 - smoothstep(0.0, 0.06 + 0.62 * heat * heat, plate.x);
        float swirl = hills(p * vec2(16.0, 11.0) + 2.0 * hills(p * 7.0 - time * 0.05) - vec2(0.0, time * 0.20));
        float warm = clamp(open * (0.16 + 0.35 * heat + 0.95 * swirl * swirl) + 0.12 * swirl + 0.18 * heat, 0.0, 1.0);
        vec3 lava = mix(vec3(0.10, 0.035, 0.028), vec3(0.62, 0.09, 0.02), smoothstep(0.08, 0.36, warm));
        lava = mix(lava, vec3(0.96, 0.34, 0.05), smoothstep(0.34, 0.66, warm));
        lava = mix(lava, vec3(1.0, 0.76, 0.30), smoothstep(0.66, 1.0, warm));
        lava *= 0.82 + 0.36 * hills(p * 60.0);
        float melt = smoothstep(0.08, 0.22, flow);
        color = mix(color, lava, melt);
        flow = melt;
        wet = flow; // its own light, so the sun changes little
        rugged = mix(rugged, 0.75, flow);
    }

    // The sun moves a little, and clouds or branches pass before it. The colors already have
    // daylight on them, so only the difference counts.
    vec3 face = normalize(vec3(lean, sqrt(max(0.05, 1.0 - dot(lean, lean)))));
    vec3 sun = normalize(SUN + vec3(0.30 * sin(time * 0.07), 0.24 * cos(time * 0.053), 0.0));
    float turned = clamp((0.25 + max(dot(face, sun), 0.0)) / (0.25 + max(dot(face, normalize(SUN)), 0.0)), 0.55, 1.6);
    float relit = mix(turned, 1.0 + 0.9 * (dot(face, sun) - sun.z), step(0.5, wet) * float(scene != 4));
    float cloud = smoothstep(0.34, 0.66, hills(p * 1.3 + time * vec2(0.035, 0.014)));
    float day = mix(0.74, 1.12, cloud);
    if (scene == 3 || scene == 4) day = mix(0.88, 1.05, cloud);
    if (scene == 5) { // Forest: light falls through the leaves above
        float gap = smoothstep(0.42, 0.66, hills(p * 4.2 + 0.35 * vec2(sin(time * 0.4), cos(time * 0.31)) + 0.5 * gust));
        day *= mix(0.84, 1.24, gap * mix(0.45, 1.0, smoothstep(0.35, 0.8, edge)));
    }
    if (scene == 1) day *= 1.0 + 0.75 * (gust - 0.47) * sway; // grain shows its pale side
    color *= mix(relit * day, 1.0, scene == 4 ? flow : 0.0);

    vec3 between = normalize(sun + vec3(0.0, 0.0, 1.0));
    float smooth_ = 1.0 - rugged;
    float tight = mix(7.0, 130.0, smooth_ * smooth_);
    vec3 sunny = scene == 3 ? vec3(0.62, 0.72, 0.85) : vec3(1.0, 0.94, 0.82);
    shine += sunny * day * smooth_ * smooth_ * 0.85 * pow(max(dot(face, between), 0.0), tight);

    // Lava lights the rock beside it, and glows up through the cracks.
    if (scene == 4) {
        float near = textureLod(traits, uv, 5.0).g, far = textureLod(traits, uv, 6.6).g;
        vec2 gap = vec2(0.030, 0.0) / WIDE.x;
        vec2 toward = vec2(textureLod(traits, uv + gap, 6.0).g - textureLod(traits, uv - gap, 6.0).g,
            textureLod(traits, uv + gap.yx * WIDE.x, 6.0).g - textureLod(traits, uv - gap.yx * WIDE.x, 6.0).g);
        float flicker = 0.82 + 0.36 * rough(vec2(time * 1.3, p.y * 2.0)).r * rough(vec2(time * 0.5, 7.0 + p.x)).g * 2.0;
        vec3 beside = normalize(vec3(toward * 3.0, 0.42));
        float lit = max(dot(face, beside), 0.0) * (0.7 * near + 1.0 * far) * flicker * (1.0 - flow);
        color += (color * 2.6 + 0.05) * vec3(1.0, 0.34, 0.08) * lit;
        shine += vec3(1.0, 0.45, 0.12) * lit * smooth_ * 0.35;
        float pulse = 0.35 + 0.9 * hills(p * 3.0 + vec2(time * 0.10, -time * 0.16));
        shine += mix(vec3(0.9, 0.16, 0.02), vec3(1.0, 0.62, 0.20), trait.b) * trait.b * pulse * 1.25;
        shine += vec3(1.0, 0.25, 0.04) * textureLod(traits, uv, 3.6).b * pulse * 0.55;
        float unused;
        float sparks = motes(p, 9.0, vec2(0.10, -0.75), 0.0021, 0.34, unused);
        shine += vec3(1.0, 0.58, 0.20) * sparks * smoothstep(0.46, 0.88, edge);
    }
    if (scene == 3) {
        float glow;
        float flies = motes(p, 5.5, vec2(0.05, -0.04), 0.0030, 0.30, glow);
        float where = smoothstep(0.44, 0.80, edge);
        shine += vec3(0.62, 1.0, 0.42) * flies * where;
        color += (color * 1.6 + 0.012) * vec3(0.45, 1.0, 0.32) * glow * glow * 0.5 * where;
        float mist = smoothstep(0.38, 0.82, hills(p * vec2(1.5, 2.6) + vec2(time * 0.045, 0.6 * hills(p * 2.0 - time * 0.03))));
        color = mix(color, vec3(0.40, 0.36, 0.52), 0.40 * mist * smoothstep(0.30, 0.95, edge));
    }
    if (scene == 1 || scene == 5) { // pollen in the sun
        float unused;
        float dust = motes(p, 7.0, vec2(0.16, -0.06), 0.0016, 0.32, unused);
        shine += vec3(1.0, 0.92, 0.62) * dust * 0.42 * smoothstep(0.35, 0.85, edge) * cloud;
    }

    // A soft lamp at the pointer brings out the ground under it.
    vec3 lamp = vec3((pointer - uv) * WIDE, 0.10);
    float strength = 0.020 / (0.028 + dot(lamp, lamp));
    lamp = normalize(lamp);
    color += color * vec3(1.0, 0.86, 0.66) * max(dot(face, lamp), 0.0) * strength * 0.9;
    shine += vec3(1.0, 0.86, 0.66) * strength * smooth_ * 0.20 * pow(max(dot(face, normalize(lamp + vec3(0.0, 0.0, 1.0))), 0.0), tight);

    color += shine;
    color = mix(color, 0.72 + 0.28 * tanh((color - 0.72) / 0.28), step(0.72, color)); // no hard white
    color += (texture(grain, gl_FragCoord.xy / 256.0).r - 0.5) / 255.0;
    shown = vec4(clamp(color, 0.0, 1.0), 1.0);
}
