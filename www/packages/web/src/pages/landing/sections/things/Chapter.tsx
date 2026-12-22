import type { ReactNode } from "react";
import { cn } from "../../../../utils/cn";

export function Chapter({
	id,
	verb,
	title,
	body,
	note,
	stage,
}: {
	id?: string;
	verb: string;
	title: string;
	body: ReactNode;
	note?: ReactNode;
	stage: ReactNode;
}) {
	return (
		<article
			id={id}
			className="grid scroll-mt-24 gap-10 border-t border-hairline py-16 sm:py-24 lg:grid-cols-12 lg:gap-12"
		>
			<div className="flex flex-col gap-5 lg:col-span-4 lg:pt-2">
				<p className="font-mono text-[0.75rem] tracking-[0.08em] text-cream-3 uppercase">
					{verb}
				</p>
				<h3 className="font-display text-[clamp(1.875rem,3vw,2.625rem)] leading-[1.04] font-[640] tracking-[-0.032em] text-balance text-cream">
					{title}
				</h3>
				<p className="max-w-[30rem] text-[1.0625rem] leading-7 text-pretty text-cream-2">
					{body}
				</p>
				{note ? (
					<p className="font-mono text-[0.8125rem] leading-6 text-cream-3">
						{note}
					</p>
				) : null}
			</div>
			<div className="lg:col-span-8">{stage}</div>
		</article>
	);
}

export function Stage({
	className,
	children,
}: {
	className?: string;
	children: ReactNode;
}) {
	return (
		<div
			className={cn(
				"squircle relative aspect-[16/10] w-full overflow-hidden rounded-card bg-ink-2 ring-1 ring-hairline ring-inset",
				className,
			)}
		>
			{children}
		</div>
	);
}

export function StageHint({
	className,
	children,
}: {
	className?: string;
	children: ReactNode;
}) {
	return (
		<p
			className={cn(
				"pointer-events-none absolute bottom-4 left-4 z-20 flex items-center gap-2 rounded-full bg-ink/80 px-3 py-1.5 font-mono text-[0.75rem] text-cream-2 ring-1 ring-hairline backdrop-blur-xl ring-inset",
				className,
			)}
		>
			{children}
		</p>
	);
}
