import posterUrl from "../assets/images/film-poster.webp";

export const film = {
	name: "Smoothie in a minute and a half",
	description:
		"A tour of the Smoothie desktop: the launcher, tiling, floating and scrolling layouts, the file explorer, Wi-Fi and hotspot, and the phone and tablet working with the laptop.",
	duration: "PT1M46S",
	uploaded: "2026-12-14",
	width: 1920,
	height: 1200,
	poster: posterUrl,
	captions: "/smoothie-film.vtt",
	mp4: "/smoothie-film.mp4",
	sources: [
		{
			src: "/smoothie-film.webm",
			type: 'video/webm; codecs="av01.0.08M.10, opus"',
		},
		{ src: "/smoothie-film.mp4", type: "video/mp4" },
	],
};
