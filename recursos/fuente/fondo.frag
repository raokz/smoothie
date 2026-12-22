#version 300 es
precision highp float;
in vec2 at;
out vec4 color;
uniform vec2 size;
uniform vec3 bg, deep, one, two, three, cream;
uniform float seed;
uniform bool depth;

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) { return noise(p) * 0.68 + noise(p * 2.03 + 11.0) * 0.26 + noise(p * 4.1 + 5.0) * 0.06; }

// The drink's surface seen from above: arms wound around one point, bent by slow noise.
// x: the arm's phase, y: distance from the vortex, z: the fold
vec3 swirl(vec2 p) {
    vec2 centre = vec2(0.52 + 0.22 * sin(seed * 2.1), -0.2 + 0.1 * cos(seed * 1.7));
    vec2 q = p - centre;
    q += 0.22 * (vec2(fbm(p * 1.3 + seed), fbm(p * 1.3 + seed + 31.0)) - 0.5);
    float r = length(q);
    float a = atan(q.y, q.x);
    float turn = mod(seed, 2.0) < 1.0 ? 1.0 : -1.0;
    float fold = fbm(q * 1.7 + seed * 3.0);
    return vec3(2.0 * a * turn + 7.5 * log(r + 0.12) + 3.2 * (fold - 0.5), r, fold);
}
float relief(vec3 s) { return 0.55 * sin(s.x) + 0.3 * sin(2.0 * s.x + 4.0 * s.z + 1.3); }

void main() {
    vec2 p = (at * 2.0 - 1.0) * vec2(size.x / size.y, 1.0);
    vec3 s = swirl(p);
    float wave = 0.5 + 0.5 * sin(s.x);
    float vein = 0.5 + 0.5 * sin(2.0 * s.x + 4.0 * s.z + 1.3);
    // the arms fade into the table away from the vortex, so windows and the bar sit on calm ground
    float near = smoothstep(1.75, 0.35, s.y + 0.35 * (s.z - 0.5));
    if (depth) { color = vec4(vec3(clamp(0.08 + near * (0.55 + 0.3 * relief(s)), 0.0, 1.0)), 1.0); return; }

    vec3 drink = mix(one, two, smoothstep(0.62, 0.9, wave));
    drink = mix(drink, three, smoothstep(0.42, 0.12, wave));
    drink = mix(drink, cream, smoothstep(0.84, 0.99, vein) * 0.8);
    float e = 0.0016;
    vec2 slope = vec2(relief(swirl(p + vec2(e, 0))) - relief(s), relief(swirl(p + vec2(0, e))) - relief(s)) / e;
    vec3 n = normalize(vec3(-slope * 0.06, 1.0));
    vec3 light = normalize(vec3(-0.55, 0.65, 0.62));
    float lit = clamp(dot(n, light), 0.0, 1.0);
    drink *= 0.3 + 0.85 * lit;
    drink += cream * pow(max(dot(n, normalize(light + vec3(0, 0, 1))), 0.0), 60.0) * 0.12;

    vec3 ground = mix(bg, deep, smoothstep(-1.0, 1.4, p.x * 0.4 - p.y * 0.7));
    ground += one * 0.05 * smoothstep(2.6, 0.2, s.y);
    vec3 c = mix(ground, drink, near * 0.93);
    c += (hash(at * size) - 0.5) / 160.0;
    color = vec4(clamp(c, 0.0, 1.0), 1.0);
}
