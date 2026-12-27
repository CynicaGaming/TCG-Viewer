// Adds the glow and the shafts, and brings the light to what a screen can show.
uniform sampler2D lit, bloom, shafts;
in vec2 place;
out vec4 shown;

const float GLOW[5] = float[5](0.045, 0.045, 0.055, 0.050, 0.055);
const float RAYS[5] = float[5](0.42, 0.24, 0.30, 0.28, 0.72);

void main() {
    vec2 at = vec2(place.x, 1.0 - place.y);
    vec3 c = texture(lit, at).rgb;
    vec3 spread = texture(bloom, at).rgb;
    c = mix(c, spread / 6.0, GLOW[scene] * 1.6) + spread * GLOW[scene] * 0.35;
    c += texture(shafts, at).rgb * RAYS[scene];
    vec2 p = (place - 0.5) * vec2(1.05, 1.15);
    c *= mix(1.0, 0.62, smoothstep(0.30, 0.85, length(p))); // darker toward the corners
    c = c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
    c = pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2));
    c += (texture(grain, gl_FragCoord.xy / 256.0).rgb - 0.5) * (1.6 / 255.0);
    shown = vec4(c, 1.0);
}
