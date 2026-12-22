import { useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { blendOf, useScheme } from "../../../../lib/palette";
import { cn } from "../../../../utils/cn";
import { type SwirlHandle, startSwirl } from "./engine";

export function Swirl({
	still = false,
	className,
}: {
	still?: boolean;
	className?: string;
}) {
	const canvasRef = useRef<HTMLCanvasElement>(null);
	const handle = useRef<SwirlHandle | null>(null);
	const resting = Boolean(useReducedMotion()) || still;
	const scheme = useScheme();
	const schemeRef = useRef(scheme);
	schemeRef.current = scheme;
	const [failed, setFailed] = useState(false);

	useEffect(() => {
		const canvas = canvasRef.current;
		if (!canvas) return;
		const started = startSwirl(canvas, {
			blend: blendOf(schemeRef.current),
			still: resting,
			onFail: () => setFailed(true),
		});
		handle.current = started;
		return () => {
			started.stop();
			handle.current = null;
		};
	}, [resting]);

	useEffect(() => {
		handle.current?.setBlend(blendOf(scheme));
	}, [scheme]);

	if (failed) {
		return (
			<div
				aria-hidden
				className={cn(
					"bg-[radial-gradient(60%_60%_at_50%_54%,var(--color-ink)_60%,transparent),conic-gradient(from_200deg_at_50%_54%,var(--color-berry),var(--color-mango),var(--color-blueberry),var(--color-berry))]",
					className,
				)}
			/>
		);
	}

	return (
		<canvas ref={canvasRef} aria-hidden className={cn("block", className)} />
	);
}
