// node --experimental-wasm-jspi record.mjs IMAGE BOOT_FILES RANGES KERNEL: boots IMAGE on KERNEL
// as the page does, over HTTP range reads, and writes the files the started machine has open or
// mapped (BOOT_FILES) and every range a boot read ("START COUNT" a line, RANGES)
import { closeSync, openSync, readSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createKernel } from "unkernel";

const [image, bootFilesOut, rangesOut, kernel] = process.argv.slice(2);
const CORE_SOCKET = "/run/smoothie/smoothie-dev/core.sock";
const CORE_WAIT_STEP_MS = 100;
const CORE_WAIT_STEPS = 600;
const SETTLE_MS = 5000;
const CPUS = 2;
const MEMORY_MIB = 768;

const size = statSync(image).size;
const descriptor = openSync(image, "r");
const ranges = [];
const server = createServer((request, response) => {
  const asked = /bytes=(\d+)-(\d*)/.exec(request.headers.range ?? "");
  const start = asked ? Number(asked[1]) : 0;
  const end = asked?.[2] ? Math.min(Number(asked[2]), size - 1) : size - 1;
  const bytes = Buffer.alloc(end - start + 1);
  readSync(descriptor, bytes, 0, bytes.length, start);
  if (request.method !== "HEAD") ranges.push(`${start} ${bytes.length}`);
  response.writeHead(asked ? 206 : 200, {
    "Accept-Ranges": "bytes",
    "Content-Length": bytes.length,
    ...(asked ? { "Content-Range": `bytes ${start}-${end}/${size}` } : {}),
  });
  response.end(request.method === "HEAD" ? undefined : bytes);
});
await new Promise((listening) => server.listen(0, "127.0.0.1", listening));

const vm = await createKernel({
  kernel,
  distro: `http://127.0.0.1:${server.address().port}/smoothieweb.erofs`,
  cpus: CPUS,
  memoryMiB: MEMORY_MIB,
  sound: { onChunk: () => {} },
  log: () => {},
});
const pause = (ms) => new Promise((resume) => setTimeout(resume, ms));
let started = false;
for (let step = 0; step < CORE_WAIT_STEPS && !started; step++) {
  started = (await vm.exec("test", ["-S", CORE_SOCKET], { user: "user" })).exitCode === 0;
  if (!started) await pause(CORE_WAIT_STEP_MS);
}
if (!started) throw new Error(`${CORE_SOCKET} never appeared`);
await pause(SETTLE_MS);

const listing = await vm.exec(
  "sh",
  [
    "-c",
    "{ cat /proc/[0-9]*/maps | awk '$6 ~ /^\\//{print $6}'; for p in /proc/[0-9]*; do readlink $p/exe; ls -l $p/fd 2>/dev/null | awk '{print $NF}'; done; } | grep '^/' | grep -v -E '^/(proc|sys|dev|run|tmp)' | sort -u",
  ],
  { user: "root" },
);
writeFileSync(bootFilesOut, listing.stdout);
writeFileSync(rangesOut, `${ranges.join("\n")}\n`);
closeSync(descriptor);
process.exit(0);
