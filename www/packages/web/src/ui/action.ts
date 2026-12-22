import { cva, type VariantProps } from "class-variance-authority";

export const actionVariants = cva(
	"squircle inline-flex cursor-pointer items-center justify-center gap-2 rounded-control font-text font-medium whitespace-nowrap outline-none transition-[background-color,color,transform] duration-150 active:scale-[0.97] focus-visible:ring-2 focus-visible:ring-cream focus-visible:ring-offset-2 focus-visible:ring-offset-ink",
	{
		variants: {
			tone: {
				berry: "bg-berry text-ink hover:bg-berry-light",
				ghost:
					"bg-cream/[0.06] text-cream ring-1 ring-hairline ring-inset hover:bg-cream/[0.12]",
				cream: "bg-cream text-ink hover:bg-berry",
			},
			size: {
				lg: "h-13 px-6 text-base",
				md: "h-11 px-5 text-[0.9375rem]",
				sm: "h-9 px-4 text-sm",
			},
		},
		defaultVariants: { tone: "berry", size: "lg" },
	},
);

export type ActionVariants = VariantProps<typeof actionVariants>;
