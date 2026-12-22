#version 440
#extension GL_GOOGLE_include_directive : require
#include "roundedbox.glsl"

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float turn;
    float spin;
    float radius;
};

const vec3 PLUM = vec3(0.105, 0.05, 0.12);
const vec3 PLUM_LIGHT = vec3(0.2, 0.055, 0.19);
const vec3 SHADE = vec3(0.4, 0.2, 0.36);
const vec3 CREAM = vec3(1.0, 0.965, 0.925);
const vec3 RASPBERRY = vec3(1.0, 0.302, 0.553);
const int RIBBONS = 7;

const float SLOPE = 0.62;
const float LOWER = 0.13;
const float LENGTH = 1.5;
const float FIRST = -0.22;
const float APART = 0.066;
const float HALF_WIDTH = 0.072;
const float SWELL = 0.03;
const float SWAY = 0.075;
const float RIPPLE = 0.022;
const vec3 LIGHT = vec3(-0.35, -0.8, 0.62);
const float GLOSS_POWER = 44.0;
const float GLOSS = 0.5;
const float SHADOW = 0.5;
const float SHADOW_FALL = 22.0;
const vec4 WORDS = vec4(-0.1, -0.1, 0.42, 0.38);
const vec4 FACT = vec4(0.78, 0.82, 1.1, 1.1);
const vec2 FOOT = vec2(0.8, 1.0);

vec3 flavourOf(float k)
{
    if (k < 0.5 || k > 6.5)
        return vec3(0.545, 0.361, 1.0);
    if (k < 1.5)
        return vec3(0.8, 0.27, 0.92);
    if (k < 2.5)
        return RASPBERRY;
    if (k < 3.5)
        return vec3(1.0, 0.47, 0.38);
    if (k < 4.5)
        return vec3(1.0, 0.71, 0.2);
    if (k < 5.5)
        return CREAM * 0.9;
    return RASPBERRY;
}

void pour(inout vec3 color, vec2 p, float a, float px)
{
    vec3 light = normalize(LIGHT);
    vec3 between = normalize(light + vec3(0.0, 0.0, 1.0));
    float x = p.x * LENGTH;
    for (int i = 0; i < RIBBONS; i++) {
        float k = float(i);
        float halfWidth = HALF_WIDTH + SWELL * sin(x * 1.3 + k * 0.9 + a);
        float sway = x * 1.25 + k * 0.42 + a;
        float ripple = x * 2.9 - k * 0.7 - 2.0 * a;
        float middle = FIRST + k * APART + SWAY * sin(sway) + RIPPLE * sin(ripple);
        float slope = LENGTH * (SWAY * 1.25 * cos(sway) + RIPPLE * 2.9 * cos(ripple));
        float d = (p.y - middle) / sqrt(1.0 + slope * slope);
        float inside = halfWidth - abs(d);

        float below = max(-inside, 0.0);
        color *= 1.0 - SHADOW * exp(-below * SHADOW_FALL) * smoothstep(0.0, 0.01, below) * step(0.0, d);

        float across = clamp(d / halfWidth, -1.0, 1.0);
        vec3 n = normalize(vec3(-slope * across * 0.7, across, 1.1 * sqrt(1.0 - across * across) + 0.12));
        vec3 flavour = mix(flavourOf(k), flavourOf(k + 1.0), smoothstep(-0.6, 0.9, sin(x * 1.7 + k * 1.9)) * 0.4);
        float streak = 0.5 + 0.5 * sin(across * 9.0 + x * 1.4 + k * 2.0);
        flavour = mix(flavour, CREAM, 0.1 * streak);
        flavour *= mix(SHADE, vec3(1.14), max(dot(n, light), 0.0));
        flavour += CREAM * pow(max(dot(n, between), 0.0), GLOSS_POWER) * GLOSS;
        color = mix(color, flavour, smoothstep(-px, px, inside));
    }
}

float calm(vec2 at, vec4 words, float fade)
{
    vec2 outside = max(max(words.xy - at, at - words.zw), 0.0);
    return smoothstep(fade, 0.0, length(outside));
}

void main()
{
    vec2 p = qt_TexCoord0 * size;
    vec2 at = (p - size * 0.5) / size.y;
    float c = cos(SLOPE), s = sin(SLOPE);
    vec2 along = vec2(c * at.x - s * at.y, s * at.x + c * at.y) - vec2(0.0, LOWER);

    vec3 color = mix(PLUM, PLUM_LIGHT, smoothstep(-0.6, 0.6, along.y));
    pour(color, along, turn + spin, 0.6 / size.y);

    color = mix(color, PLUM, calm(qt_TexCoord0, WORDS, 0.3) * 0.9);
    color = mix(color, PLUM, calm(qt_TexCoord0, FACT, 0.2) * 0.86);
    color = mix(color, PLUM, smoothstep(FOOT.x, FOOT.y, qt_TexCoord0.y) * 0.75);

    float cover = screenEdgeCover(roundedBox(p, size * 0.5, size * 0.5, radius));
    fragColor = vec4(min(color, 1.0), 1.0) * cover * qt_Opacity;
}
