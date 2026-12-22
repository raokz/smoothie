import { useRef, useState } from "react";
import wavesUrl from "../../../../assets/images/waves.webp";
import { SmoothieMark } from "../../../../brand/SmoothieMark";
import { release } from "../../../../lib/release";
import { actionVariants } from "../../../../ui/action";
import { Icon } from "../../../../ui/Icon";
import { Container, Heading, Kicker, Lede } from "../../../../ui/Section";
import { cn } from "../../../../utils/cn";
import { useWindowAspect } from "../../../../utils/useWindowAspect";

const keys: [string, string][] = [
	["Alt Space", "Find anything"],
	["Alt Enter", "Open a terminal"],
	["Alt W", "Close a window"],
	["Alt 0–4", "Change workspace"],
	["Esc", "Get your pointer back"],
];

export function LiveSmoothie() {
	const [running, setRunning] = useState(false);
	const frame = useRef<HTMLIFrameElement>(null);
	const aspect = useWindowAspect(16 / 10);

	return (
		<section
			id="live"
			className="scroll-mt-8 border-t border-hairline pt-16 sm:pt-20"
		>
			<Container>
				<div className="grid gap-6 pb-10 lg:grid-cols-12">
					<div className="flex flex-col gap-6 lg:col-span-7">
						<Kicker>Not a video</Kicker>
						<Heading className="max-w-[16ch]">
							Smoothie runs right here. Press Start.
						</Heading>
					</div>
					<Lede className="self-end lg:col-span-5">
						It's the real shell, compiled for the web. The terminal is a real
						Linux too, booted in this tab. Break whatever you like.
					</Lede>
				</div>

				<div
					style={{ aspectRatio: aspect }}
					className="squircle relative mx-auto w-full max-w-[80rem] overflow-hidden rounded-card bg-ink-2 shadow-[0_40px_120px_-30px_rgb(0_0_0/0.8)]"
				>
					<img
						src={wavesUrl}
						alt=""
						width={1920}
						height={1200}
						loading="lazy"
						decoding="async"
						className="absolute inset-0 size-full object-cover"
					/>
					{running ? (
						<iframe
							ref={frame}
							src={release.tryUrl}
							title="Smoothie, running in this page"
							allow="fullscreen; clipboard-write; autoplay"
							onLoad={() => frame.current?.focus()}
							className="absolute inset-0 size-full border-0"
						/>
					) : (
						<div className="absolute inset-0 flex flex-col items-center justify-center gap-7 bg-ink/45 p-6">
							<SmoothieMark size={112} className="max-sm:size-16" />
							<button
								type="button"
								onClick={() => setRunning(true)}
								className={cn(
									actionVariants({ tone: "berry" }),
									"pointer-coarse:hidden",
								)}
							>
								<Icon name="play" size={18} />
								Start Smoothie
							</button>
							<p className="hidden max-w-[18rem] text-center text-[1.0625rem] leading-7 text-balance text-cream pointer-coarse:block">
								Smoothie wants a keyboard and a pointer. Open this page on a
								computer to start it.
							</p>
						</div>
					)}
					<div className="squircle pointer-events-none absolute inset-0 rounded-card ring-1 ring-hairline ring-inset" />
				</div>

				<div className="mx-auto flex min-h-9 max-w-[80rem] flex-wrap items-center gap-x-7 gap-y-3 pt-5 pb-4 text-[0.875rem] text-cream-2 pointer-coarse:hidden">
					{keys.map(([key, what]) => (
						<p key={key} className="flex items-center gap-2">
							<kbd className="rounded-small bg-cream/[0.06] px-2 py-0.5 font-mono text-[0.75rem] text-cream ring-1 ring-hairline ring-inset">
								{key}
							</kbd>
							{what}
						</p>
					))}
					<div className="ml-auto flex items-center gap-3">
						<button
							type="button"
							disabled={!running}
							onClick={() => setRunning(false)}
							className={cn(
								actionVariants({ tone: "ghost", size: "sm" }),
								!running && "invisible",
							)}
						>
							Stop
						</button>
						<a
							href={release.tryUrl}
							className={actionVariants({ tone: "ghost", size: "sm" })}
						>
							Open full page
							<Icon name="arrowRight" size={16} />
						</a>
					</div>
				</div>
			</Container>
		</section>
	);
}
