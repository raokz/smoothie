import storeUrl from "../../../../assets/images/screens/store.webp";
import { Container, Heading, Kicker, Lede } from "../../../../ui/Section";
import { useBrowserValue } from "../../../../utils/useBrowserValue";
import { LauncherAsk } from "./ask/LauncherAsk";
import { Chapter } from "./Chapter";
import { PhoneEdge } from "./link/PhoneEdge";
import { WorkspaceSwipe } from "./swipe/WorkspaceSwipe";
import { SchemePicker } from "./yours/SchemePicker";

const builtIn = [
	{
		label: "Inbox.",
		text: "WhatsApp, Telegram, Slack and Gmail in one panel. Calls ring there too.",
	},
	{
		label: "Dictation.",
		text: "Hold a key and talk. It types, and the audio never leaves the laptop.",
	},
	{
		label: "Store.",
		text: "Arch and the AUR, with pictures. It shows the plan before it asks for your password.",
	},
	{
		label: "Circle to search.",
		text: "Circle anything on screen. Search it, translate it or scan it.",
	},
];

function timeZone() {
	return Intl.DateTimeFormat().resolvedOptions().timeZone || null;
}

export function Things() {
	const zone = useBrowserValue(timeZone, null);
	return (
		<section id="features" className="scroll-mt-8 pt-24 pb-12 sm:pt-32">
			<Container>
				<div className="flex flex-col gap-6 pb-16 sm:pb-20">
					<Kicker>Five things</Kicker>
					<Heading className="max-w-[16ch]">
						Most of them work on this page.
					</Heading>
					<Lede>
						The first four are how Smoothie behaves, rebuilt small enough for a
						web page. Go ahead and touch them.
					</Lede>
				</div>

				<Chapter
					verb="Move"
					title="It follows your fingers."
					body="Swipe between workspaces and the desktop moves with your hand, not after it. Let go and it carries on at your speed. Behind it, the near waves slide against the far ones, then rest."
					note="The depth is worked out once per wallpaper, on your machine."
					stage={<WorkspaceSwipe />}
				/>
				<Chapter
					verb="Ask"
					title="Say it the way you'd say it."
					body="The launcher reads times the way people write them. It says back when it will ring before it sets anything."
					note={`This box runs the launcher's own rules, in your time zone${zone ? `: ${zone}` : ""}.`}
					stage={<LauncherAsk />}
				/>
				<Chapter
					verb="Connect"
					title="Your phone is one more screen."
					body="Push the pointer past the edge of the laptop and it carries on onto the phone. The phone's camera can be the laptop's webcam, and its speaker one more speaker."
					note="Android only, for now."
					stage={<PhoneEdge />}
				/>
				<Chapter
					id="schemes"
					verb="Change"
					title="Everything can still be changed."
					body="One colour scheme reaches the bar, your apps, the terminal, the editor and the browser at once. Wallpapers that weren't made for it are recoloured to match. Pick one: this page follows it too."
					note="Sixteen schemes. Every shortcut can be rebound."
					stage={<SchemePicker />}
				/>

				<div className="grid gap-10 border-t border-hairline py-16 sm:py-24 lg:grid-cols-12 lg:gap-12">
					<div className="flex flex-col gap-5 lg:col-span-4">
						<p className="font-mono text-[0.75rem] tracking-[0.08em] text-cream-3 uppercase">
							Already there
						</p>
						<h3 className="font-display text-[clamp(1.875rem,3vw,2.625rem)] leading-[1.04] font-[640] tracking-[-0.032em] text-balance text-cream">
							Nothing to add on day one.
						</h3>
					</div>
					<div className="flex flex-col gap-12 lg:col-span-8">
						<dl className="grid gap-x-10 gap-y-8 sm:grid-cols-2">
							{builtIn.map((item) => (
								<div key={item.label} className="flex flex-col gap-1.5">
									<dt className="font-display text-[1.375rem] leading-tight font-[600] tracking-[-0.02em] text-cream">
										{item.label}
									</dt>
									<dd className="text-[1.0625rem] leading-7 text-pretty text-cream-2">
										{item.text}
									</dd>
								</div>
							))}
						</dl>
						<figure className="flex flex-col gap-4">
							<img
								src={storeUrl}
								alt="The Store's Today page, with KeePassXC as app of the day, two apps of the week and lists of editing apps"
								width={1256}
								height={785}
								loading="lazy"
								decoding="async"
								className="squircle aspect-[16/10] w-full rounded-card object-cover ring-1 ring-hairline"
							/>
							<figcaption className="px-1 text-[0.9375rem] leading-6 text-cream-2">
								The Store. A new front page every day.
							</figcaption>
						</figure>
					</div>
				</div>
			</Container>
		</section>
	);
}
