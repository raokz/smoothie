import { useSyncExternalStore } from "react";

function subscribe(changed: () => void) {
	window.addEventListener("resize", changed);
	return () => window.removeEventListener("resize", changed);
}

const read = () => window.innerWidth / window.innerHeight;

export function useWindowAspect(prerendered: number) {
	return useSyncExternalStore(subscribe, read, () => prerendered);
}
