import { SmoothieMark } from "../../../brand/SmoothieMark";
import { release } from "../../../lib/release";
import { Container } from "../../../ui/Section";
import { HeroActions } from "../hero/HeroActions";
import { Swirl } from "../hero/swirl/Swirl";

export function Closing() {
	return (
		<section
			id="download"
			className="tone-night relative isolate flex min-h-[85svh] flex-col justify-center overflow-hidden border-t border-hairline pt-28 pb-48"
		>
			<Swirl still className="absolute inset-0 -z-10 size-full" />
			<Container className="flex flex-col items-center text-center">
				<SmoothieMark size={72} />
				<h2 className="mt-10 max-w-[14ch] font-display text-[clamp(2.75rem,7vw,6rem)] leading-[0.98] font-[640] tracking-[-0.04em] text-balance text-cream">
					Smoothie is open.
				</h2>
				<p className="mt-6 max-w-[32rem] text-[1.0625rem] leading-7 text-balance text-cream-2">
					This is {release.version}: the first one for everybody. If something
					breaks,{" "}
					<a
						href={release.issuesUrl}
						className="text-cream underline decoration-cream-3 underline-offset-4 hover:decoration-berry"
					>
						tell us
					</a>
					.
				</p>
				<HeroActions align="center" className="mt-10" />
			</Container>
		</section>
	);
}
