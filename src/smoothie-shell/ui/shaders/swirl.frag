#version 440
#extension GL_GOOGLE_include_directive : require
#include "roundedbox.glsl"

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec3 dome;
    vec3 sun;
    float turn;
    float spin;
    float radius;
};

const float AXIS_ROLL = -0.32;
const float AXIS_TILT = 0.62;
const vec3 RASPBERRY = vec3(1.0, 0.302, 0.553);
const vec3 MANGO = vec3(1.0, 0.71, 0.2);
const vec3 BLUEBERRY = vec3(0.545, 0.361, 1.0);
const vec3 CREAM = vec3(1.0, 0.965, 0.925);
const float ARMS = 3.0;
const float TWIST = 3.4;
const float WARP = 1.1;
const float RIPPLE = 0.16;
const vec3 HALO = vec3(1.0, 0.45, 0.68);
const float HALO_NEAR_PX = 6.0;
const float HALO_NEAR = 0.34;
const float HALO_FAR_PX = 46.0;
const float HALO_FAR = 0.12;
const float SHADE_FROM = -0.02;
const float SHADE_TO = 1.0;
const float AMBIENT = 0.035;
const float GLOSS_POWER = 46.0;
const float GLOSS = 0.2;
const float SHEEN_POWER = 2.8;
const float SHEEN = 0.3;
const float EDGE_PX = 1.2;

vec3 aroundX(vec3 v, float a)
{
    float c = cos(a), s = sin(a);
    return vec3(v.x, c * v.y - s * v.z, s * v.y + c * v.z);
}

vec3 aroundY(vec3 v, float a)
{
    float c = cos(a), s = sin(a);
    return vec3(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

vec3 aroundZ(vec3 v, float a)
{
    float c = cos(a), s = sin(a);
    return vec3(c * v.x - s * v.y, s * v.x + c * v.y, v.z);
}

float hash(vec3 p)
{
    p = fract(p * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

float noise(vec3 p)
{
    vec3 i = floor(p);
    vec3 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x),
                   mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
               mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x),
                   mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

// b is a point of the unit ball in the swirl's own frame, the vortex around +y. The arms use the
// longitude only through whole multiples, so nothing jumps where it wraps
vec2 bands(vec3 b)
{
    float lon = atan(b.x, b.z);
    float fold = noise(b * 2.3) * 0.65 + noise(b * 5.1 + 7.0) * 0.35;
    float phase = ARMS * lon + TWIST * acos(clamp(b.y, -1.0, 1.0)) * 2.0 + WARP * (fold - 0.5) * 4.0;
    return vec2(phase, fold);
}

vec3 drink(vec2 band)
{
    float a = 0.5 + 0.5 * sin(band.x);
    float c = 0.5 + 0.5 * sin(band.x * 2.0 + 1.3 + band.y * 4.0);
    vec3 col = mix(RASPBERRY, MANGO, smoothstep(0.68, 0.88, a));
    col = mix(col, BLUEBERRY, smoothstep(0.34, 0.14, a));
    return mix(col, CREAM, smoothstep(0.82, 0.985, c) * 0.85);
}

void main()
{
    vec2 p = qt_TexCoord0 * size;
    vec3 light = normalize(sun);
    vec2 d = vec2(p.x - dome.x, dome.y - p.y) / dome.z;
    float r = length(d);

    float facing = dot(d / max(r, 1e-4), normalize(light.xy + 1e-4));
    float lit = smoothstep(-0.7, 0.7, facing);
    float above = max(r - 1.0, 0.0) * dome.z;
    float glow = (exp(-above / HALO_NEAR_PX) * HALO_NEAR + exp(-above / HALO_FAR_PX) * HALO_FAR) * lit;
    vec4 color = vec4(HALO * glow, glow);

    if (r < 1.0) {
        float angle = turn + spin;
        vec3 n = vec3(d, sqrt(1.0 - r * r));
        vec3 b = aroundY(aroundX(aroundZ(n, AXIS_ROLL), AXIS_TILT), angle);
        vec2 band = bands(b);
        vec3 col = drink(band);

        float height = sin(band.x) * 0.5 + sin(band.x * 2.0 + 1.3 + band.y * 4.0) * 0.35;
        vec2 slope = vec2(dFdx(height), -dFdy(height)) * dome.z * RIPPLE * 0.05;
        vec3 folded = normalize(n - vec3(clamp(slope, -0.8, 0.8), 0.0));

        float shade = smoothstep(SHADE_FROM, SHADE_TO, dot(folded, light));
        col *= AMBIENT + (1.0 - AMBIENT) * shade;
        vec3 between = normalize(light + vec3(0.0, 0.0, 1.0));
        col += CREAM * pow(max(dot(folded, between), 0.0), GLOSS_POWER) * GLOSS * shade;
        float sheen = pow(1.0 - n.z, SHEEN_POWER) * SHEEN * smoothstep(-0.3, 0.7, dot(n, light));
        col = mix(col, CREAM, sheen);
        float edge = clamp((1.0 - r) * dome.z / EDGE_PX, 0.0, 1.0);
        color = mix(color, vec4(min(col, 1.0), 1.0), edge);
    }

    float cover = screenEdgeCover(roundedBox(p, size * 0.5, size * 0.5, radius));
    fragColor = color * cover * qt_Opacity;
}
