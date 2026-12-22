#version 300 es
precision highp float;
in vec2 at;
out vec4 color;
uniform vec2 size;
uniform vec3 bg, deep, one, two, three, cream;
uniform float seed;
uniform bool depth;

// Ribbons of smoothie poured across the screen, the Welcome's own drawing
// (src/smoothie-shell/ui/shaders/swirl.frag) in the scheme's colours, `seed` apart in their fold.
const int RIBBONS = 7;
const float SLOPE = 0.42;
const vec3 LIGHT = vec3(-0.35, -0.8, 0.62);

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }

vec3 flavour(int i) {
    vec3 all[RIBBONS] = vec3[](three, mix(three, one, 0.55), one, mix(one, two, 0.5), two, cream * 0.9, one);
    return all[i % RIBBONS];
}

void main() {
    vec2 p = (at - 0.5) * vec2(size.x / size.y, -1.0);
    float c = cos(SLOPE), s = sin(SLOPE);
    vec2 q = vec2(c * p.x - s * p.y, s * p.x + c * p.y) - vec2(0.0, 0.07);
    vec3 light = normalize(LIGHT);
    vec3 between = normalize(light + vec3(0, 0, 1));
    float x = q.x * 1.3;

    vec3 ground = mix(bg, deep, smoothstep(-0.7, 0.7, q.y));
    vec3 drink = ground;
    float far = 0.06;
    for (int i = 0; i < RIBBONS; i++) {
        float k = float(i);
        float wide = 0.082 + 0.036 * sin(x * 1.3 + k * 0.9 + seed);
        float sway = x * 1.25 + k * 0.42 + seed;
        float ripple = x * 2.9 - k * 0.7 - 2.0 * seed;
        float middle = -0.28 + k * 0.079 + 0.105 * sin(sway) + 0.03 * sin(ripple);
        float slope = 1.3 * (0.105 * 1.25 * cos(sway) + 0.03 * 2.9 * cos(ripple));
        float d = (q.y - middle) / sqrt(1.0 + slope * slope);
        float inside = wide - abs(d);
        float below = max(-inside, 0.0);
        drink *= 1.0 - 0.5 * exp(-below * 22.0) * smoothstep(0.0, 0.01, below) * step(0.0, d);

        float across = clamp(d / wide, -1.0, 1.0);
        float round = sqrt(1.0 - across * across);
        vec3 n = normalize(vec3(-slope * across * 0.7, across, 1.1 * round + 0.12));
        vec3 f = mix(flavour(i), flavour(i + 1), smoothstep(-0.6, 0.9, sin(x * 1.7 + k * 1.9)) * 0.4);
        f = mix(f, cream, 0.1 * (0.5 + 0.5 * sin(across * 9.0 + x * 1.4 + k * 2.0)));
        f *= mix(mix(deep, vec3(0.4), 0.75), vec3(1.08), max(dot(n, light), 0.0));
        f += cream * pow(max(dot(n, between), 0.0), 44.0) * 0.38;
        float cover = smoothstep(-0.7 / size.y, 0.7 / size.y, inside);
        drink = mix(drink, f, cover);
        far = mix(far, 0.35 + 0.07 * k + 0.12 * round, cover);
    }
    if (depth) { color = vec4(vec3(clamp(far, 0.0, 1.0)), 1.0); return; }
    drink += (hash(at * size) - 0.5) / 200.0;
    color = vec4(clamp(drink, 0.0, 1.0), 1.0);
}
