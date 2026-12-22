export const vertexShader = `#version 300 es
in vec2 aPosition;
void main() {
	gl_Position = vec4(aPosition, 0.0, 1.0);
}`;

export const fragmentShader = `#version 300 es
precision highp float;

out vec4 outColor;

uniform vec2 uResolution;
uniform float uTime;
uniform float uPour;
uniform float uCssPixel;
uniform vec2 uLean;
uniform vec3 uBase;
uniform vec3 uCream;
uniform vec3 uFruits[3];

const float TAU = 6.2831853;

float hash(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

float noise(vec2 p) {
	vec2 cell = floor(p);
	vec2 f = fract(p);
	f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	return mix(
		mix(hash(cell), hash(cell + vec2(1.0, 0.0)), f.x),
		mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), f.x),
		f.y
	);
}

float layered(vec2 p) {
	float sum = 0.0;
	float weight = 0.5;
	for (int i = 0; i < 3; ++i) {
		sum += weight * noise(p);
		p = mat2(1.6, 1.2, -1.2, 1.6) * p + 7.1;
		weight *= 0.5;
	}
	return sum / 0.875;
}

vec2 turned(vec2 p, float angle) {
	float c = cos(angle);
	float s = sin(angle);
	return mat2(c, s, -s, c) * p;
}

struct Drink {
	vec3 color;
	float height;
};

Drink drinkAt(vec2 p) {
	float radius = length(p);
	vec2 stirred = turned(p, 1.5 / (radius + 0.3) - uTime * 0.05);
	vec2 drift = vec2(layered(stirred * 1.5 + uTime * 0.02), layered(stirred * 1.5 + 19.0 - uTime * 0.016));
	float grain = layered(stirred * 1.9 + drift * 2.6);

	float arm = atan(stirred.y, stirred.x) / TAU * 6.0 + log(radius + 0.08) * 1.8 + (grain - 0.5) * 4.2;
	float lane = mod(arm, 3.0);
	int fruit = int(lane);
	float across = fract(lane);
	float edge = min(fwidth(arm), fwidth(mod(arm + 1.5, 3.0))) + 0.008;

	vec3 color = uFruits[fruit];
	color = mix(color, uFruits[(fruit + 1) % 3], smoothstep(0.55, 0.8, across) * 0.35);
	float ribbon = max(smoothstep(0.78 - edge, 0.78 + edge, across), 1.0 - smoothstep(0.0, edge * 2.0, across));
	float thread = 1.0 - smoothstep(0.018, 0.018 + edge * 1.6, abs(across - 0.3 - (drift.x - 0.5) * 0.5));
	color = mix(color, uCream, max(ribbon * 0.94, thread * 0.7));
	return Drink(color, sin(across * TAU) * 0.5 + grain * 1.4);
}

float surfaceAt(vec2 screen, float aspect) {
	float wide = smoothstep(0.7, 1.4, aspect);
	vec2 sway = vec2(
		layered(screen * vec2(aspect, 1.0) * 2.2 + uTime * 0.05),
		layered(screen * vec2(aspect, 1.0) * 2.2 + 31.0 - uTime * 0.04)
	) - 0.5;
	vec2 at = screen + sway * vec2(0.1, 0.12);
	float middle = 1.0 - 100.0 * uCssPixel / uResolution.y;
	float beside = smoothstep(mix(0.24, 0.2, wide), mix(0.6, 0.57, wide), abs(at.x - 0.5));
	float top = mix(middle, mix(0.64, 0.08, wide), pow(beside, 1.9)) + (1.0 - uPour) * 1.05;
	return at.y - top;
}

void main() {
	vec2 screen = vec2(gl_FragCoord.x, uResolution.y - gl_FragCoord.y) / uResolution;
	float aspect = uResolution.x / uResolution.y;

	vec2 p = (screen - vec2(0.5, 0.55) - uLean) * vec2(aspect, 1.0);
	Drink drink = drinkAt(p * mix(1.5, 1.0, smoothstep(0.7, 1.4, aspect)));
	vec2 slope = vec2(dFdx(drink.height), dFdy(drink.height)) * uResolution.y / 900.0;
	vec3 normal = normalize(vec3(-slope * 22.0, 1.0));
	float light = dot(normal, normalize(vec3(-0.45, 0.6, 0.75)));
	vec3 color = drink.color * mix(0.84, 1.04, smoothstep(0.4, 0.95, light));

	float surface = surfaceAt(screen, aspect);
	float inside = surface / max(length(vec2(dFdx(surface), dFdy(surface))), 1e-5);
	float under = inside / uCssPixel;
	color = mix(color, uCream, 1.0 - smoothstep(6.0, 7.5, under));
	color *= mix(0.8, 1.0, smoothstep(7.0, 26.0, under) + step(under, 7.0));
	outColor = vec4(mix(uBase, color, smoothstep(-0.7, 0.7, inside)), 1.0);
}`;
