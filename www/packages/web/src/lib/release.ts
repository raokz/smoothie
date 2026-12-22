type Iso = { url: string; size: string; sha256Url: string };

const iso: Iso | null = {
	url: "/download",
	sha256Url: "/download.sha256",
	size: "2.5 GB",
};

export const release: {
	version: string;
	requirements: string;
	licence: string;
	iso: Iso | null;
	tryUrl: string;
	repoUrl: string;
	issuesUrl: string;
} = {
	version: "1.0 Beta",
	requirements: "64-bit PC with UEFI",
	licence: "GPL-3.0",
	iso,
	tryUrl: "/try/",
	repoUrl: "https://github.com/raokz/smoothie",
	issuesUrl: "https://github.com/raokz/smoothie/issues",
};
