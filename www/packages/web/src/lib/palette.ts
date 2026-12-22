import { useSyncExternalStore } from "react";
import { hexToRgb } from "../utils/cssColor";
import { type Scheme, smoothieScheme } from "./schemes";

function toHex([r, g, b]: [number, number, number]) {
	return `#${[r, g, b]
		.map((channel) =>
			Math.round(Math.min(1, Math.max(0, channel)) * 255)
				.toString(16)
				.padStart(2, "0"),
		)
		.join("")}`;
}

function mix(from: string, to: string, amount: number) {
	const a = hexToRgb(from);
	const b = hexToRgb(to);
	return toHex([
		a[0] + (b[0] - a[0]) * amount,
		a[1] + (b[1] - a[1]) * amount,
		a[2] + (b[2] - a[2]) * amount,
	]);
}

function withAlpha(hex: string, alpha: number) {
	const [r, g, b] = hexToRgb(hex).map((channel) => Math.round(channel * 255));
	return `rgb(${r} ${g} ${b} / ${alpha})`;
}

function tokensOf(scheme: Scheme): Record<string, string> {
	return {
		"--color-ink": scheme.bg,
		"--color-ink-2": scheme.bgAlt,
		"--color-ink-3": scheme.surface,
		"--color-cream": scheme.fg,
		"--color-cream-2": mix(scheme.fg, scheme.bg, 0.18),
		"--color-cream-3": mix(scheme.fg, scheme.bg, 0.42),
		"--color-hairline": withAlpha(scheme.fg, 0.12),
		"--color-berry": scheme.accent,
		"--color-berry-light": mix(scheme.accent, scheme.fg, 0.4),
		"--color-mango": mix(scheme.accent, scheme.fg, 0.55),
		"--color-blueberry": mix(scheme.accent, scheme.bg, 0.4),
		"--color-berry-deep": mix(scheme.accent, scheme.bg, 0.7),
		"--color-glass": withAlpha(scheme.bgAlt, 0.85),
	};
}

export type Blend = {
	base: string;
	cream: string;
	fruits: [string, string, string];
};

const smoothieFruits: Blend["fruits"] = ["#ff4d8d", "#ffb533", "#8b5cff"];

export function blendOf(scheme: Scheme): Blend {
	const tokens = tokensOf(scheme);
	return {
		base: scheme.bg,
		cream: scheme.fg,
		fruits:
			scheme.id === smoothieScheme.id
				? smoothieFruits
				: [
						scheme.accent,
						tokens["--color-mango"] ?? scheme.fg,
						tokens["--color-blueberry"] ?? scheme.accent,
					],
	};
}

let current: Scheme = smoothieScheme;
const listeners = new Set<() => void>();

export function applyScheme(scheme: Scheme) {
	if (scheme.id === current.id) return;
	current = scheme;
	const root = document.documentElement;
	const tokens = tokensOf(smoothieScheme);
	for (const name of Object.keys(tokens)) root.style.removeProperty(name);
	if (scheme.id !== smoothieScheme.id) {
		for (const [name, value] of Object.entries(tokensOf(scheme))) {
			root.style.setProperty(name, value);
		}
	}
	root
		.querySelector('meta[name="theme-color"]')
		?.setAttribute("content", scheme.bg);
	for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

export function useScheme() {
	return useSyncExternalStore(
		subscribe,
		() => current,
		() => smoothieScheme,
	);
}
