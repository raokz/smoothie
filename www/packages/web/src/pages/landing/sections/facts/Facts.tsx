import { type ReactNode, useId, useState } from "react";
import { Icon } from "../../../../ui/Icon";
import { Container, Heading, Kicker } from "../../../../ui/Section";
import { madeOf, needs, sendsHome, talksTo, testedOn } from "./facts";

function Column({ title, children }: { title: string; children: ReactNode }) {
	return (
		<div className="flex flex-col gap-4">
			<h3 className="border-b border-hairline pb-2 font-mono text-[0.75rem] tracking-[0.08em] text-cream uppercase">
				{title}
			</h3>
			{children}
		</div>
	);
}

function Lines({ children }: { children: ReactNode }) {
	return (
		<ul className="flex flex-col gap-2 text-[0.9375rem] leading-6 text-cream-2">
			{children}
		</ul>
	);
}

export function Facts() {
	const [serversShown, setServersShown] = useState(false);
	const servers = useId();

	return (
		<section
			id="facts"
			className="scroll-mt-8 border-t border-hairline py-24 sm:py-32"
		>
			<Container>
				<div className="flex flex-col gap-6 pb-14 sm:pb-20">
					<Kicker>Plain facts</Kicker>
					<Heading className="max-w-[18ch]">Before you install it.</Heading>
				</div>
				<div className="grid gap-12 sm:grid-cols-2 lg:grid-cols-4">
					<Column title="It needs">
						<Lines>
							{needs.map((line) => (
								<li key={line}>{line}</li>
							))}
						</Lines>
					</Column>
					<Column title="Tested on">
						<Lines>
							{testedOn.map(({ text, notYet }) => (
								<li key={text} className={notYet ? "text-cream-3" : undefined}>
									{text}
								</li>
							))}
						</Lines>
					</Column>
					<Column title="Made of">
						<Lines>
							{madeOf.map((line) => (
								<li key={line}>{line}</li>
							))}
						</Lines>
					</Column>
					<Column title="Sends home">
						<p className="text-[0.9375rem] leading-6 text-cream-2">
							{sendsHome}
						</p>
						<button
							type="button"
							aria-expanded={serversShown}
							aria-controls={servers}
							onClick={() => setServersShown((shown) => !shown)}
							className="flex items-center gap-1.5 self-start text-[0.9375rem] leading-6 text-berry transition-colors hover:text-berry-light"
						>
							The servers it does talk to, and why
							<Icon
								name="arrowRight"
								size={16}
								className={serversShown ? "rotate-90" : undefined}
							/>
						</button>
					</Column>
				</div>
				<dl
					id={servers}
					hidden={!serversShown}
					className="mt-14 gap-x-12 border-t border-hairline pt-8 sm:columns-2 lg:columns-3"
				>
					{talksTo.map(([name, why]) => (
						<div
							key={name}
							className="mb-5 break-inside-avoid text-[0.9375rem] leading-6"
						>
							<dt className="text-cream">{name}</dt>
							<dd className="text-cream-2">{why}</dd>
						</div>
					))}
				</dl>
			</Container>
		</section>
	);
}
