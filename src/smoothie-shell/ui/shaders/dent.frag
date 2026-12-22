#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec2 centre;
    float radius;
    float amount;
};

layout(binding = 1) uniform sampler2D source;

void main()
{
    vec2 p = qt_TexCoord0 * size;
    vec2 d = p - centre;
    float r = length(d) / radius;
    if (r >= 1.0) {
        fragColor = texture(source, qt_TexCoord0) * qt_Opacity;
        return;
    }
    float k = 1.0 - r * r;
    vec2 q = centre + d * (1.0 + amount * k * k);
    fragColor = texture(source, clamp(q / size, vec2(0.0), vec2(1.0))) * qt_Opacity;
}
