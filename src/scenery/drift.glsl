in vec2 on;
flat in vec4 tint;
flat in ivec2 look;
flat in float soft;
out vec4 shown;

void main() {
    float d = length(on), body = smoothstep(1.0, 1.0 - soft, d);
    if (look.x == 1) body = smoothstep(1.0, 0.6, d + 0.5 * (rough(on * 1.7 + float(look.y)).r - 0.5));
    if (look.x == 2) body = (1.0 - abs(on.x)) * smoothstep(1.0, 0.2, abs(on.y));
    if (look.x == 3) { // two wings that beat
        float x = abs(on.x), wing = -0.55 * soft * x * (1.4 - x) + 0.10 * soft;
        body = smoothstep(0.17 * (1.05 - x) + 0.05, 0.02, abs(on.y - wing)) * step(x, 0.96);
        body = max(body, smoothstep(1.0, 0.7, length(on * vec2(6.5, 4.0) - vec2(0.0, 0.4 * soft))));
    }
    if (look.x == 4) body = smoothstep(0.22, 0.08, d) + 0.16 * exp(-d * d * 5.0) * smoothstep(1.0, 0.7, d);
    if (look.x == 5) {
        float x = on.x * 0.5 + 0.5, half_ = 0.95 * pow(max(x, 0.0), 0.6) * pow(max(1.0 - x, 0.0), 0.75) * 1.6;
        body = smoothstep(0.0, soft, half_ - abs(on.y)) * (1.0 - 0.25 * smoothstep(0.10, 0.0, abs(on.y)));
    }
    shown = vec4(tint.rgb * body, tint.a * body);
}
