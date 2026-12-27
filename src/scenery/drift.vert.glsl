// Everything small in the air. Each one works out from its number and the time where it is.
uniform sampler2D kind; // rough places, water and lava
out vec2 on;
flat out vec4 tint;     // light, and how much of what is behind it hides
flat out ivec2 look;    // what it is, and its number
flat out float soft;

void put(vec2 uv, vec2 size, float turn) {
    vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
    on = corner;
    float a = sin(turn), b = cos(turn);
    vec2 p = uv + mat2(b, a, -a, b) * (corner * size) / WIDE;
    gl_Position = vec4((p - view.xy) / view.zw * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

void main() {
    int i = gl_InstanceID;
    vec4 a = chance(float(i)), b = chance(float(i) + 4000.0), c = chance(float(i) + 9000.0);
    float rain = rainfall();
    look = ivec2(0, i);
    soft = 0.35;
    tint = vec4(0.0);
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    on = vec2(0.0);
    if (i >= 2600) { // birds, far away and few
        int flock = (i - 2600) / 9;
        if (scene == MOUNTAIN && flock > 0) return;
        vec4 f = chance(float(flock) + 700.0), g = chance(float(flock) + 720.0 + floor(time / 90.0 + f.r));
        float way = g.r > 0.5 ? 1.0 : -1.0, go = fract(time / 90.0 + f.r);
        vec2 p = vec2(0.5 + way * (go * 1.5 - 0.75), 0.195 + 0.03 * g.g + 0.006 * sin(time * 0.13 + 6.0 * f.b));
        p += vec2(a.r - 0.5, (b.g - 0.5) * 0.3) * 0.06 + 0.003 * sin(time * vec2(0.6, 0.8) + 40.0 * a.gb);
        float size = mix(0.0030, 0.0055, f.a) * mix(0.8, 1.2, a.a);
        look.x = 3;
        soft = sin(time * (7.0 + 3.0 * a.r) + 20.0 * a.g) * smoothstep(-0.3, 0.4, sin(time * 0.5 + 9.0 * a.b));
        tint = vec4(scene == MOUNTAIN ? vec3(0.015) : scene == SWAMP ? vec3(0.02, 0.022, 0.02) : vec3(0.05, 0.055, 0.07), 0.9);
        put(p - gaze * 0.008, vec2(size * 1.5, size), 0.12 * way);
        return;
    }
    if (i >= 1600) { // rain, or ash on the mountain
        if (float(i - 1600) / 1000.0 > rain) return;
        float close = a.a * a.a;
        if (scene == MOUNTAIN) {
            float t = fract(b.r + time * mix(0.018, 0.05, close));
            vec2 p = vec2(fract(a.r + 0.10 * t + 0.03 * sin(time * 0.5 + 40.0 * a.g)) * 1.1 - 0.05, t * 1.2 - 0.1);
            tint = vec4(vec3(0.10, 0.085, 0.085) * mix(0.7, 1.2, b.b), 0.75);
            look.x = 1;
            put(p + gaze * 0.012 * close, vec2(mix(0.0010, 0.0034, close)), time * b.g + 6.0 * b.a);
        } else {
            float t = fract(b.r + time * mix(0.9, 1.7, close));
            vec2 fall = vec2(-0.13, 1.0);
            vec2 p = vec2(a.r * 1.3 - 0.05, -0.15) + fall * t * 1.35;
            tint = vec4(vec3(0.30, 0.34, 0.38) * mix(0.10, 0.26, close), 0.0);
            look.x = 2;
            put(p, vec2(mix(0.0004, 0.0011, close), mix(0.018, 0.055, close)), -0.128);
        }
        return;
    }

    // Embers, pollen, spray, fireflies and leaves, at every distance from the ground to the eye.
    float close = a.a * a.a * a.a, life = mix(7.0, 16.0, b.a), turn = time / life + b.r;
    float t = fract(turn);
    vec4 d = chance(mod(float(i) + floor(turn) * 131.0, 16384.0) + 20000.0);
    vec2 start = d.rg * vec2(1.1, 1.05) - 0.05;
    float edge = abs(start.x * 2.0 - 1.0), fade = smoothstep(0.0, 0.12, t) * smoothstep(1.0, 0.7, t);
    float side = smoothstep(0.55, 0.85, edge) + smoothstep(0.32, 0.2, start.y);
    vec2 p = start;
    float size = mix(0.0008, 0.0024, b.g) * mix(1.0, 3.6, close);
    vec2 wander = vec2(sin(time * (0.3 + 0.5 * c.r) + 40.0 * c.g), cos(time * (0.25 + 0.4 * c.b) + 40.0 * c.a));
    soft = mix(0.30, 0.95, close);
    if (scene == MOUNTAIN) {
        float from = textureLod(kind, start, 2.0).r + smoothstep(0.90, 1.0, edge);
        if (i > 1100 || from < 0.4) return;
        p += vec2(0.05 * wander.x * t + (0.5 - start.x) * 0.10 * t, -t * mix(0.16, 0.55, c.r));
        float cool = pow(1.0 - t, 1.5);
        tint = vec4(mix(vec3(1.6, 0.12, 0.01), vec3(6.0, 1.9, 0.30), cool) * (0.5 + 0.5 * sin(time * 9.0 * c.g + 40.0 * c.b)) * fade / (1.0 + 3.0 * close), 0.0);
        size *= 0.8;
        put(p + gaze * 0.018 * close, vec2(size, size * 1.5), wander.x * 0.6);
    } else if (scene == ISLAND) {
        if (i > 240) return;
        p += vec2(0.10 * t, -0.03 * t) + wander * 0.012;
        tint = vec4(vec3(0.75, 0.9, 1.0) * 0.26 * fade * side, 0.0);
        put(p + gaze * 0.018 * close, vec2(size * 0.9), 0.0);
    } else if (scene == SWAMP) {
        if (i > 190) return;
        p += wander * vec2(0.035, 0.028) + 0.014 * sin(time * vec2(0.9, 1.1) + 30.0 * c.rg);
        float blink = smoothstep(0.1, 0.8, sin(time * (0.5 + 0.7 * c.b) + 40.0 * c.r));
        tint = vec4(vec3(0.62, 1.5, 0.22) * 2.4 * blink * fade * (0.15 + side), 0.0);
        look.x = 4;
        put(p + gaze * 0.018 * close, vec2(size * 5.5), 0.0);
    } else {
        bool leaf = i < (scene == FOREST ? 46 : 60);
        if (leaf) {
            p = vec2(start.x + 0.10 * sin(t * 9.0 + 40.0 * c.r) + 0.18 * t, -0.08 + t * 1.2);
            float light = 0.35 + 0.65 * abs(sin(t * 14.0 * (0.5 + c.g) + 9.0 * c.b));
            tint = vec4((scene == FOREST ? mix(vec3(0.20, 0.26, 0.04), vec3(0.42, 0.20, 0.03), c.a) : vec3(0.95, 0.88, 0.78)) * light, 0.95);
            look.x = 5;
            size = mix(0.0036, 0.0125, close) * (scene == FOREST ? 1.0 : 0.62);
            soft = mix(0.12, 0.55, close);
            put(p + gaze * 0.018 * close, vec2(size, size * mix(0.25, 1.0, abs(sin(t * 11.0 + 20.0 * c.a)))), t * 7.0 * (c.r - 0.5) + 6.0 * c.g);
        } else {
            if (i > 380) return;
            p += vec2(0.09 * t, -0.05 * t) + wander * 0.016;
            tint = vec4((scene == FOREST ? vec3(0.95, 1.0, 0.45) : vec3(1.0, 0.86, 0.50)) * 0.9 * fade * (0.10 + 0.90 * min(side, 1.0)) * (0.4 + 0.6 * abs(sin(time * 0.8 * c.r + 40.0 * c.g))) * (1.0 - 0.8 * rain), 0.0);
            put(p + gaze * 0.018 * close, vec2(size * 0.70), 0.0);
        }
    }
}
