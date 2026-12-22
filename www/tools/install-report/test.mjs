import assert from "node:assert/strict";
import { deflateRawSync } from "node:zlib";
import {
	decodeReport,
	issueUrl,
	ReportError,
	summary,
} from "../../packages/web/public/r.js";

const report = `Smoothie install report
version: 2026.12.17
machine: AVITA NS14A1
failed: machine_packages tool_failed
tool: /usr/bin/pacman-key --init exited 1
  ==> ERROR: <user>@<host> ünïcode
--- log
write_image done
`;
const code = (text) =>
	`1.${deflateRawSync(Buffer.from(text)).toString("base64url")}`;

assert.equal(await decodeReport(code(report)), report);
assert.equal(await decodeReport(code(report.repeat(200))), report.repeat(200));

const info = summary(report);
assert.deepEqual(info, {
	version: "2026.12.17",
	machine: "AVITA NS14A1",
	failed: "machine_packages tool_failed",
});

const url = new URL(issueUrl(report));
assert.equal(
	url.origin + url.pathname,
	"https://github.com/raokz/smoothie/issues/new",
);
assert.equal(
	url.searchParams.get("title"),
	"Install failed: machine_packages tool_failed",
);
assert.ok(url.searchParams.get("body").includes("```\nSmoothie install report"));
assert.equal(
	new URL(issueUrl("x")).searchParams.get("title"),
	"Install failed: install report",
);

const kind = async (fragment) =>
	decodeReport(fragment).then(
		() => "ok",
		(e) => (e instanceof ReportError ? e.kind : "other"),
	);
assert.equal(await kind(""), "empty");
assert.equal(await kind("2.abc"), "version");
assert.equal(await kind("1.!!!"), "damaged");
assert.equal(await kind(code(report).slice(0, 30)), "damaged");
assert.equal(await kind("1."), "damaged");

const repeated = `${report}${"error: failed retrieving file\n".repeat(400)}`;
const capped = issueUrl(repeated);
assert.ok(capped.length <= 7000, `${capped.length}`);
const cappedBody = new URL(capped).searchParams.get("body");
assert.ok(cappedBody.includes("failed: machine_packages tool_failed"));
assert.ok(cappedBody.includes("(older lines left out)"));

assert.equal(
	summary("version: 1\n--- log\nfailed: a log line").failed,
	"",
);

const engineLink =
	"https://raokz.github.io/smoothie/r#1.AWkAlv92ZXJzaW9uOiAyMDI2LTEyLTE4IChlbmdpbmUgMC4xLjApCmZhaWxlZDogbWFjaGluZV9wYWNrYWdlcyB0b29sX2ZhaWxlZAotLS0gbG9nCjE0OjA2OjU3IENhZsOpIOKckyA8aG9zdD4";
assert.equal(await decodeReport(engineLink.split("#")[1]),
	"version: 2026-12-18 (engine 0.1.0)\nfailed: machine_packages tool_failed\n--- log\n14:06:57 Café ✓ <host>",
);

const browserInflate = globalThis.DecompressionStream;
globalThis.DecompressionStream = class {
	constructor() {
		throw new TypeError("deflate-raw");
	}
};
assert.equal(await kind(code(report)), "unsupported");
globalThis.DecompressionStream = browserInflate;

console.log("install report decode: ok");
