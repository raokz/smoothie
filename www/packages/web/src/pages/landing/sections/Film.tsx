import { film } from "../../../lib/film";
import { Container, Heading, Kicker } from "../../../ui/Section";

export function Film() {
	return (
		<section
			id="film"
			className="scroll-mt-8 border-t border-hairline pt-20 pb-10 sm:pt-28 sm:pb-16"
		>
			<Container>
				<div className="flex max-w-[48rem] flex-col gap-6 pb-10 sm:pb-14">
					<Kicker>The film</Kicker>
					<Heading className="max-w-[18ch]">A short intro to Smoothie.</Heading>
				</div>
				<video
					controls
					playsInline
					preload="metadata"
					poster={film.poster}
					width={film.width}
					height={film.height}
					aria-label={film.description}
					className="squircle mx-auto aspect-[16/10] w-full max-w-[80rem] rounded-card bg-space-2 shadow-[0_60px_160px_-50px_rgb(0_0_0/0.95)] ring-1 ring-hairline"
				>
					{film.sources.map((source) => (
						<source key={source.src} src={source.src} type={source.type} />
					))}
					<track
						kind="captions"
						src={film.captions}
						srcLang="en"
						label="English"
					/>
				</video>
			</Container>
		</section>
	);
}
