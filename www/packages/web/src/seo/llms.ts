import { introText, site } from "../lib/about";
import { introFilm } from "../lib/intro";
import { release } from "../lib/release";
import {
	madeOf,
	needs,
	sendsHome,
	talksTo,
	testedOn,
} from "../pages/landing/sections/facts/facts";
import { everything } from "../pages/landing/sections/index/everything";

const at = (path: string) => `${site.origin}${path}`;
const list = (lines: string[]) => lines.map((line) => `- ${line}`).join("\n");

function head() {
	return [
		`# ${site.name}`,
		`> ${introText}`,
		`Also called ${site.alsoCalled.join(", ")}. Website: ${site.origin}.`,
		"## What it is",
		list([
			"A Linux distribution with its own ISO and package repository, not dotfiles or a theme to copy onto an existing Arch install",
			"In scope it is closer to a desktop environment than to a rice: the shell, its system services and its apps are new programs written for Smoothie, not configuration of other people's tools",
			"Arch Linux underneath: the same packages, pacman and the AUR",
			"Updates can be undone: before every system update a Btrfs snapshot is kept with the kernel it ran on, and if the updated system fails to start three times it starts the snapshot by itself. Settings > About lists past updates and can go back to an earlier one",
			"For people who want Arch and a tiling Wayland desktop without assembling and maintaining one",
		]),
		"## How it is built",
		list([
			"Hyprland is the compositor, extended by Smoothie's own Hyprland plugins in C++ (workspace swipes and pinch to overview that follow the fingers, glass window edges, launch cards, window motion and resizing)",
			"smoothie-core: one Rust daemon holding the desktop's system logic in about seventy supervised modules (audio, Bluetooth, Wi-Fi, power, VPN, notifications, polkit and keyring prompts, the launcher, the Store, files and more). A module that crashes restarts alone",
			"smoothie-ui: one Qt Quick program that draws the bar, panels, launcher, lock screen, Settings, Store, file manager and image viewer from a shared design system. It talks to smoothie-core over a Unix socket and draws what the core publishes",
			"Separate programs where they need to be: smoothie-link (the phone and tablet link, with an Android app), smoothie-inbox (WhatsApp, Telegram, Slack and Gmail), smoothie-dictate (speech to text on the laptop's graphics chip), and small root helpers that ask for your password through polkit",
			"Packaged as Arch packages in Smoothie's own [smoothie] repository, installed under /usr. The ISO is an installed Smoothie built from that repository and a fixed day of the Arch archive",
			"Your files stay yours: Smoothie's defaults live under /usr/share/smoothie, and an update never writes into a file in your home folder",
		]),
		"## Facts",
		list([
			`Release: ${site.name} ${release.version}`,
			`Made of: ${madeOf.join("; ")}`,
			`Needs: ${needs.join("; ")}`,
			`Tested on: ${testedOn.map(({ text }) => text).join("; ")}`,
			`Sends home: ${sendsHome}`,
			"Price: free",
		]),
	];
}

function links() {
	const { iso } = release;
	return [
		"## Links",
		list([
			`[${site.name}](${at("/")}): the home page, with what it does and what it needs`,
			`[Try it in your browser](${at(release.tryUrl)}): the desktop itself, running in a browser tab with nothing to install`,
			`[The intro](${at(introFilm.mp4)}): 4.6 seconds, sound but no speech. ${introFilm.description}`,
			...(iso
				? [
						`[Download ISO](${at(iso.url)}): ${site.name} ${release.version}, ${iso.size} ([SHA-256](${at(iso.sha256Url)}))`,
					]
				: []),
			`[Source](${release.repoUrl}): all of it, ${release.licence}`,
			`[Report a bug](${release.issuesUrl})`,
		]),
	];
}

export function llmsText() {
	return `${[
		...head(),
		...links(),
		"## Optional",
		list([
			`[Everything in it](${at("/llms-full.txt")}): the whole feature list and the plain facts, as text`,
		]),
	].join("\n\n")}\n`;
}

export function llmsFullText() {
	return `${[
		...head(),
		...links(),
		"## Servers it talks to, and why",
		list(talksTo.map(([name, why]) => `${name}: ${why}`)),
		"## Everything in it",
		...everything.flatMap((group) => [`### ${group.name}`, list(group.items)]),
	].join("\n\n")}\n`;
}
