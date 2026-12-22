import { SiteFooter } from "../../components/SiteFooter";
import { Hero } from "./hero/Hero";
import { Closing } from "./sections/Closing";
import { ShakeToFind } from "./sections/details/ShakeToFind";
import { SmallThings } from "./sections/details/SmallThings";
import { Film } from "./sections/Film";
import { Facts } from "./sections/facts/Facts";
import { Everything } from "./sections/index/Everything";
import { LiveSmoothie } from "./sections/live/LiveSmoothie";
import { Things } from "./sections/things/Things";

export function LandingPage() {
	return (
		<>
			<main>
				<Hero />
				<Film />
				<LiveSmoothie />
				<Things />
				<SmallThings />
				<Everything />
				<Facts />
				<Closing />
			</main>
			<SiteFooter />
			<ShakeToFind />
		</>
	);
}
