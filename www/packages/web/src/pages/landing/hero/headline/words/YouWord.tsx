import { motion } from "motion/react";
import { spring } from "../../../../../lib/feels";
import type { WordProps } from "./types";

const tiles = [
	{
		id: "berry",
		tone: "text-(--word-berry)",
		empty: "inset(110% 53.5% -20% -10%)",
		full: "inset(-20% 53.5% -20% -10%)",
	},
	{
		id: "mango",
		tone: "text-(--word-mango)",
		empty: "inset(50% -10% 50% 49%)",
		full: "inset(-20% -10% 50% 49%)",
	},
	{
		id: "blueberry",
		tone: "text-(--word-blueberry)",
		empty: "inset(110% -10% -20% 49%)",
		full: "inset(53.5% -10% -20% 49%)",
	},
];

const letterStagger = 0.05;
const tileStagger = 0.09;

function Letters({ text, reduced }: { text: string; reduced: boolean }) {
	return text.split("").map((letter, index) => (
		<motion.span
			// biome-ignore lint/suspicious/noArrayIndexKey: letters come from a fixed word and never reorder
			key={`${letter}-${index}`}
			className="inline-block"
			initial={reduced ? false : { y: "0.5em", opacity: 0 }}
			animate={{ y: 0, opacity: 1 }}
			transition={{
				y: spring("ENTER", index * letterStagger),
				opacity: spring("FADE", index * letterStagger),
			}}
		>
			{letter}
		</motion.span>
	));
}

export function YouWord({ text, reduced, onEntered }: WordProps) {
	const pourDelay = text.length * letterStagger + 0.12;
	const last = tiles.length - 1;
	return (
		<span className="relative inline-block pr-[0.04em]">
			<motion.span
				className="block text-ink-3"
				initial={reduced ? false : { opacity: 1 }}
				animate={{ opacity: 0 }}
				transition={spring("FADE", pourDelay + tiles.length * tileStagger)}
			>
				<Letters text={text} reduced={reduced} />
			</motion.span>
			{tiles.map((tile, index) => (
				<motion.span
					key={tile.id}
					aria-hidden
					className={`absolute inset-0 block ${tile.tone}`}
					initial={reduced ? false : { clipPath: tile.empty }}
					animate={{ clipPath: tile.full }}
					transition={spring("NUDGE", pourDelay + index * tileStagger)}
					onAnimationComplete={index === last ? onEntered : undefined}
				>
					<Letters text={text} reduced={reduced} />
				</motion.span>
			))}
		</span>
	);
}
