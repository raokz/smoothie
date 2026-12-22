const bucket = "https://raokz.github.io/smoothie/iso";
const isoName = /^smoothie-\d{4}(\.\d+)+(-[0-9a-f]{12})?-x86_64\.iso$/;
const suffixes: Record<string, string> = {
	"/download": "",
	"/download.sha256": ".sha256",
};

type Env = { ASSETS: { fetch(request: Request): Promise<Response> } };

async function newestIso() {
	const answer = await fetch(`${bucket}/latest.json`, {
		signal: AbortSignal.timeout(5000),
	});
	if (!answer.ok) throw new Error(`latest.json: ${answer.status}`);
	const { file } = (await answer.json()) as { file?: unknown };
	if (typeof file !== "string" || !isoName.test(file))
		throw new Error("latest.json names no ISO");
	return file;
}

export default {
	async fetch(request: Request, env: Env) {
		const suffix = suffixes[new URL(request.url).pathname];
		if (suffix === undefined) return env.ASSETS.fetch(request);
		const headers = { "cache-control": "no-store" };
		try {
			const location = `${bucket}/${await newestIso()}${suffix}`;
			return new Response(null, {
				status: 302,
				headers: { ...headers, location },
			});
		} catch (error) {
			console.error(error);
			return new Response(
				"The download isn't available right now. Please try again in a few minutes.\n",
				{ status: 503, headers: { ...headers, "retry-after": "300" } },
			);
		}
	},
};
