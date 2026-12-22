import { SmoothieMark } from "../brand/SmoothieMark";
import { release } from "../lib/release";

const links = [
	{ label: "Try it", href: release.tryUrl },
	...(release.iso ? [{ label: "Download", href: release.iso.url }] : []),
	{ label: "Report a bug", href: release.issuesUrl },
	{ label: "Source", href: release.repoUrl },
];

export function SiteFooter() {
	return (
		<footer className="border-t border-hairline">
			<div className="mx-auto flex w-full max-w-[90rem] flex-col gap-8 px-5 py-12 sm:flex-row sm:items-center sm:justify-between sm:px-10">
				<a href="/" className="flex items-center gap-2.5">
					<SmoothieMark size={22} />
					<span className="font-display text-[1.125rem] font-semibold tracking-[-0.03em] text-cream">
						Smoothie
					</span>
				</a>
				<nav className="flex flex-wrap gap-x-6 gap-y-2 text-[0.875rem] text-cream-2">
					{links.map((link) => (
						<a
							key={link.label}
							href={link.href}
							className="transition-colors hover:text-cream"
						>
							{link.label}
						</a>
					))}
				</nav>
				<p className="font-mono text-[0.6875rem] tracking-[0.04em] text-cream-3">
					{release.licence}
				</p>
			</div>
		</footer>
	);
}
