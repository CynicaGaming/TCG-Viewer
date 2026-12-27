// Makes a picture half as large (step 0), spreads light back out (step 1), or draws shafts of light
// away from the brightest part of the sky (step 2).
uniform sampler2D from;
uniform vec2 pixel; // of the picture it reads
uniform int stage;
in vec2 place;
out vec4 shown;

const vec2 LIGHT[5] = vec2[5](vec2(0.12, -0.10), vec2(0.20, -0.16), vec2(0.62, -0.05), vec2(0.30, 0.02), vec2(0.16, -0.22));

vec4 at(float x, float y) { return texture(from, vec2(place.x, 1.0 - place.y) + vec2(x, y) * pixel); }

void main() {
    if (stage == 0) {
        vec4 a = at(-1.0, -1.0) + at(1.0, -1.0) + at(-1.0, 1.0) + at(1.0, 1.0);
        vec4 b = at(-2.0, 0.0) + at(2.0, 0.0) + at(0.0, -2.0) + at(0.0, 2.0);
        vec4 c = at(-2.0, -2.0) + at(2.0, -2.0) + at(-2.0, 2.0) + at(2.0, 2.0);
        shown = min(a * 0.125 + b * 0.0625 + c * 0.03125 + at(0.0, 0.0) * 0.125, vec4(24.0));
    } else if (stage == 1) {
        shown = (at(-1.0, -1.0) + at(1.0, -1.0) + at(-1.0, 1.0) + at(1.0, 1.0)) * 0.0625
            + (at(-1.0, 0.0) + at(1.0, 0.0) + at(0.0, -1.0) + at(0.0, 1.0)) * 0.125 + at(0.0, 0.0) * 0.25;
    } else {
        vec2 light = (LIGHT[scene] - view.xy) / view.zw;
        vec2 to = (light - place) * (scene == FOREST ? 0.92 : 0.80);
        vec3 sum = vec3(0.0);
        float jitter = texture(grain, gl_FragCoord.xy / 256.0).r;
        for (int i = 0; i < 40; i++) {
            vec2 p = place + to * (float(i) + jitter) / 40.0;
            if (p.y < 0.0) p.y = 0.004; // the sky goes on above the picture
            vec4 c = textureLod(from, vec2(p.x, 1.0 - p.y), 0.0);
            sum += c.rgb * c.a * (1.0 - float(i) / 52.0);
        }
        // Dust makes the shafts uneven, as leaves and clouds do.
        float angle = atan(place.y - light.y, (place.x - light.x) * WIDE.x);
        float broken = 0.25 + 1.5 * smoothstep(0.32, 0.72, hills(vec2(angle * (scene == FOREST ? 13.0 : 8.0), time * 0.045)));
        shown = vec4(sum / 40.0 * broken, 1.0);
    }
}
