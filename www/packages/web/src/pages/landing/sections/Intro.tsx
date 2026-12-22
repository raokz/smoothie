import { introFilm } from "../../../lib/intro";
import { Container, Heading, Kicker, Lede } from "../../../ui/Section";

export function Intro() {
	return (
		<section
			id="intro"
			className="scroll-mt-8 border-t border-hairline pt-20 pb-10 sm:pt-28 sm:pb-16"
		>
			<Container className="grid items-center gap-10 lg:grid-cols-12 lg:gap-12">
				<div className="flex flex-col gap-6 lg:col-span-5">
					<Kicker>The name</Kicker>
					<Heading className="max-w-[12ch]">Three windows in a glass.</Heading>
					<Lede>
						The drink is a tiled desktop, and the lid is the bar along the top.
						Press play to see it put together, with sound.
					</Lede>
				</div>
				<video
					controls
					playsInline
					preload="metadata"
					poster={introFilm.poster}
					width={introFilm.width}
					height={introFilm.height}
					aria-label={introFilm.description}
					className="squircle aspect-video w-full rounded-card bg-ink ring-1 ring-hairline lg:col-span-7"
				>
					<source src={introFilm.mp4} type="video/mp4" />
					<track
						kind="captions"
						src={introFilm.captions}
						srcLang="en"
						label="English"
					/>
				</video>
			</Container>
		</section>
	);
}
