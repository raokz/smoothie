import { release } from "../../../lib/release";
import { Icon } from "../../../ui/Icon";
import { cn } from "../../../utils/cn";

export function ReleaseChip({
	tone = "night",
	className,
}: {
	tone?: "night" | "day";
	className?: string;
}) {
	const day = tone === "day";
	return (
		<a
			href="#download"
			className={cn(
				"squircle group inline-flex items-center gap-2.5 rounded-full py-1.5 pr-3 pl-1.5 font-mono text-[0.8125rem] ring-1 transition-colors ring-inset",
				day
					? "bg-ink/10 text-ink ring-ink/15 hover:bg-ink/15"
					: "bg-cream/[0.04] text-cream-2 ring-hairline hover:bg-cream/[0.08] hover:text-cream",
				className,
			)}
		>
			<span
				className={cn(
					"rounded-full px-2 py-0.5 text-[0.6875rem] font-semibold tracking-[0.12em] uppercase",
					day ? "bg-ink text-berry" : "bg-berry text-ink",
				)}
			>
				New
			</span>
			Smoothie {release.version} is here
			<Icon
				name="arrowRight"
				size={15}
				className="transition-transform group-hover:translate-x-0.5"
			/>
		</a>
	);
}
