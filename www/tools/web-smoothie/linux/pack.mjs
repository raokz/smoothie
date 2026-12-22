// pack.mjs IMAGE RANGES_LOG OUT_DIR: splits an erofs image into 1 MiB pieces under
// OUT_DIR/img/<version>/, writes its manifest (size, piece, the blocks a boot reads)
// and OUT_DIR/img/current.json naming the version.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
const [image, rangesLog, out] = process.argv.slice(2);
const PIECE = 1 << 20;
const bytes = readFileSync(image);
const version = createHash("sha256").update(bytes).digest("hex").slice(0, 16);
const dir = `${out}/img/${version}`;
mkdirSync(dir, { recursive: true });
const pieces = Math.ceil(bytes.length / PIECE);
for (let i = 0; i < pieces; i++) {
  const file = `${dir}/${String(i).padStart(4, "0")}.bin`;
  if (!existsSync(file)) writeFileSync(file, bytes.subarray(i * PIECE, (i + 1) * PIECE));
}
const boot = new Set();
for (const line of readFileSync(rangesLog, "utf8").split("\n")) {
  const [start, count] = line.split(" ").map(Number);
  if (!count) continue;
  for (let b = Math.floor(start / PIECE); b <= Math.floor((start + count - 1) / PIECE); b++) boot.add(b);
}
const manifest = { version, size: bytes.length, piece: PIECE, pieces, boot: [...boot].sort((a, b) => a - b) };
writeFileSync(`${dir}/manifest.json`, JSON.stringify(manifest));
writeFileSync(`${out}/img/current.json`, JSON.stringify({ version }));
console.log(version, bytes.length, pieces, "pieces,", boot.size, "boot");
