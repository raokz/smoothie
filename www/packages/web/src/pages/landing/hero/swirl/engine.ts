import { springConstants } from "../../../../lib/feels";
import type { Blend } from "../../../../lib/palette";
import { hexToRgb } from "../../../../utils/cssColor";
import { fragmentShader, vertexShader } from "./shader";

const pixelsPerCssPixel = 0.8;
const mostPixels = 1_100_000;
const frameMs = 1000 / 30;
const pourSeconds = 1.6;
const stillAt = 80;
const leanReach: [number, number] = [0.02, 0.014];
const scrollLag = 0.3;
const { stiffness, damping } = springConstants("NUDGE");

export type SwirlOptions = {
	blend: Blend;
	still: boolean;
	onFail: () => void;
};

export type SwirlHandle = {
	stop: () => void;
	setBlend: (blend: Blend) => void;
};

const idle: SwirlHandle = { stop: () => {}, setBlend: () => {} };

function compile(gl: WebGL2RenderingContext, type: number, source: string) {
	const shader = gl.createShader(type);
	if (!shader) throw new Error("shader");
	gl.shaderSource(shader, source);
	gl.compileShader(shader);
	if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
		throw new Error(gl.getShaderInfoLog(shader) ?? "shader");
	}
	return shader;
}

function link(gl: WebGL2RenderingContext) {
	const program = gl.createProgram();
	gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, vertexShader));
	gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, fragmentShader));
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		throw new Error(gl.getProgramInfoLog(program) ?? "program");
	}
	return program;
}

function easeOut(x: number) {
	const t = Math.min(1, Math.max(0, x));
	return 1 - (1 - t) ** 3;
}

export function startSwirl(
	canvas: HTMLCanvasElement,
	{ blend, still, onFail }: SwirlOptions,
): SwirlHandle {
	const context = canvas.getContext("webgl2", {
		alpha: false,
		antialias: false,
		powerPreference: "low-power",
	});
	if (!context) {
		onFail();
		return idle;
	}
	const gl: WebGL2RenderingContext = context;
	let program: WebGLProgram;
	try {
		program = link(gl);
	} catch {
		onFail();
		return idle;
	}
	// biome-ignore lint/correctness/useHookAtTopLevel: WebGL call, not a React hook
	gl.useProgram(program);

	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	gl.bufferData(
		gl.ARRAY_BUFFER,
		new Float32Array([-1, -1, 3, -1, -1, 3]),
		gl.STATIC_DRAW,
	);
	const position = gl.getAttribLocation(program, "aPosition");
	gl.enableVertexAttribArray(position);
	gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0);

	const uniform = (name: string) => gl.getUniformLocation(program, name);
	const resolution = uniform("uResolution");
	const time = uniform("uTime");
	const pour = uniform("uPour");
	const cssPixel = uniform("uCssPixel");
	const leanLocation = uniform("uLean");
	const base = uniform("uBase");
	const cream = uniform("uCream");
	const fruits = uniform("uFruits");

	const target: [number, number] = [0, 0];
	const lean: [number, number] = [0, 0];
	const speed: [number, number] = [0, 0];
	const startedAt = performance.now();
	let stirredFor = stillAt;
	let disposed = false;
	let visible = true;
	let frame = 0;
	let lastAt = startedAt;

	const paint = (next: Blend) => {
		gl.uniform3fv(base, hexToRgb(next.base));
		gl.uniform3fv(cream, hexToRgb(next.cream));
		gl.uniform3fv(
			fruits,
			next.fruits.flatMap((hex) => hexToRgb(hex)),
		);
	};

	const draw = (now: number) => {
		const area = canvas.parentElement ?? canvas;
		const wanted =
			area.clientWidth * area.clientHeight * pixelsPerCssPixel ** 2;
		const scale =
			pixelsPerCssPixel * Math.min(1, Math.sqrt(mostPixels / wanted));
		const width = Math.max(1, Math.round(area.clientWidth * scale));
		const height = Math.max(1, Math.round(area.clientHeight * scale));
		if (canvas.width !== width || canvas.height !== height) {
			canvas.width = width;
			canvas.height = height;
		}
		gl.viewport(0, 0, width, height);
		gl.uniform2f(resolution, width, height);
		gl.uniform1f(cssPixel, scale);
		gl.uniform1f(time, stirredFor);
		gl.uniform1f(
			pour,
			still ? 1 : easeOut((now - startedAt) / 1000 / pourSeconds),
		);
		gl.uniform2f(leanLocation, lean[0], lean[1]);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
	};

	const step = (seconds: number) => {
		for (const axis of [0, 1] as const) {
			const force =
				stiffness * (target[axis] - lean[axis]) - damping * speed[axis];
			speed[axis] += force * seconds;
			lean[axis] += speed[axis] * seconds;
		}
	};

	const tick = (now: number) => {
		frame = requestAnimationFrame(tick);
		if (now - lastAt < frameMs - 2) return;
		const seconds = Math.min(0.05, (now - lastAt) / 1000);
		lastAt = now;
		stirredFor += seconds;
		step(seconds);
		draw(now);
	};

	const run = () => {
		if (still || disposed || frame || !visible) return;
		lastAt = performance.now();
		frame = requestAnimationFrame(tick);
	};
	const pause = () => {
		cancelAnimationFrame(frame);
		frame = 0;
	};

	const onPointer = (event: PointerEvent) => {
		if (event.pointerType === "touch") return;
		target[0] = (event.clientX / window.innerWidth - 0.5) * 2 * leanReach[0];
		target[1] = (event.clientY / window.innerHeight - 0.5) * 2 * leanReach[1];
	};
	const onLeave = () => {
		target[0] = 0;
		target[1] = 0;
	};
	const onScroll = () => {
		const ratio = window.devicePixelRatio || 1;
		const lag = Math.round(window.scrollY * scrollLag * ratio) / ratio;
		canvas.style.transform = `translate3d(0, ${lag}px, 0)`;
	};

	paint(blend);
	draw(startedAt);

	const resizer = new ResizeObserver(() => draw(performance.now()));
	resizer.observe(canvas.parentElement ?? canvas);
	const watcher = new IntersectionObserver(([entry]) => {
		visible = entry?.isIntersecting ?? true;
		if (visible) run();
		else pause();
	});
	watcher.observe(canvas);
	if (!still) {
		onScroll();
		run();
		window.addEventListener("pointermove", onPointer, { passive: true });
		window.addEventListener("scroll", onScroll, { passive: true });
		document.documentElement.addEventListener("pointerleave", onLeave);
	}

	return {
		stop() {
			disposed = true;
			pause();
			resizer.disconnect();
			watcher.disconnect();
			window.removeEventListener("pointermove", onPointer);
			window.removeEventListener("scroll", onScroll);
			document.documentElement.removeEventListener("pointerleave", onLeave);
		},
		setBlend(next) {
			if (disposed) return;
			paint(next);
			if (!frame) draw(performance.now());
		},
	};
}
