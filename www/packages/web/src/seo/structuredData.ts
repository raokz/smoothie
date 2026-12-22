import storeUrl from "../assets/images/screens/store.webp";
import { introText, site } from "../lib/about";
import { introFilm } from "../lib/intro";
import { release } from "../lib/release";
import { everything } from "../pages/landing/sections/index/everything";

const at = (path: string) => `${site.origin}${path}`;

export function structuredData() {
	const project = { "@id": at("/#project") };
	const { iso } = release;
	return {
		"@context": "https://schema.org",
		"@graph": [
			{
				"@type": "WebSite",
				"@id": at("/#website"),
				url: at("/"),
				name: site.name,
				alternateName: site.alsoCalled,
				description: site.tagline,
				inLanguage: "en",
				publisher: project,
			},
			{
				"@type": "Organization",
				...project,
				name: site.name,
				url: at("/"),
				logo: at("/apple-touch-icon.png"),
				sameAs: [release.repoUrl],
			},
			{
				"@type": "SoftwareApplication",
				"@id": at("/#software"),
				name: site.name,
				alternateName: site.alsoCalled,
				description: introText,
				applicationCategory: "OperatingSystem",
				applicationSubCategory: site.kind,
				operatingSystem: "Linux",
				softwareVersion: release.version,
				softwareRequirements: release.requirements,
				license: `https://spdx.org/licenses/${release.licence}.html`,
				isAccessibleForFree: true,
				offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
				url: at("/"),
				...(iso ? { downloadUrl: at(iso.url), fileSize: iso.size } : {}),
				image: at("/og.png"),
				screenshot: at(storeUrl),
				featureList: everything.flatMap((group) => group.items),
				sameAs: [release.repoUrl],
				publisher: project,
			},
			{
				"@type": "VideoObject",
				"@id": at("/#intro"),
				name: introFilm.name,
				description: introFilm.description,
				thumbnailUrl: at(introFilm.poster),
				uploadDate: introFilm.uploaded,
				duration: introFilm.duration,
				contentUrl: at(introFilm.mp4),
				width: introFilm.width,
				height: introFilm.height,
				publisher: project,
			},
		],
	};
}
