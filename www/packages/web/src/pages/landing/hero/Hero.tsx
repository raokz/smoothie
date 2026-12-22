import { SiteHeader } from "../../../components/SiteHeader";
import { HeroActions } from "./HeroActions";
import type { AudienceId } from "./headline/audiences";
import { Headline } from "./headline/Headline";
import { ReleaseChip } from "./ReleaseChip";
import { Swirl } from "./swirl/Swirl";

export function Hero({ only }: { only?: AudienceId }) {
	return (
		<section className="tone-night relative isolate flex min-h-svh flex-col overflow-hidden bg-ink">
			<Swirl className="absolute inset-0 -z-10 size-full will-change-transform" />
			<SiteHeader />
			<div className="mx-auto flex w-full max-w-[90rem] flex-1 flex-col items-center justify-center px-5 pt-28 pb-40 text-center sm:px-10">
				<ReleaseChip />
				<Headline
					only={only}
					size="text-[clamp(1.875rem,min(4.4vw,7dvh),4rem)]"
					wordSize="text-[clamp(3.25rem,min(12.5vw,19dvh),10.5rem)]"
					className="mt-8 w-full"
				/>
				<p className="mt-7 max-w-[34rem] text-[1.0625rem] leading-7 text-balance text-cream-2">
					<span className="block">Everything already works.</span>
					<span className="block">Everything can still be changed.</span>
				</p>
				<HeroActions align="center" className="mt-9" />
			</div>
		</section>
	);
}
