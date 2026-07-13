import { deflateSync } from "node:zlib";
import { mkdir, writeFile } from "node:fs/promises";

const sizes = [16, 32, 48, 64, 128, 256, 512];
const target = new URL("../build/icons/", import.meta.url);
await mkdir(target, { recursive: true });

const crcTable = Array.from({ length: 256 }, (_, value) => {
  let current = value;
  for (let bit = 0; bit < 8; bit += 1)
    current = (current & 1) !== 0 ? 0xedb88320 ^ (current >>> 1) : current >>> 1;
  return current >>> 0;
});

function crc32(input) {
  let crc = 0xffffffff;
  for (const byte of input) crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(name, data) {
  const type = Buffer.from(name);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(Buffer.concat([type, data])));
  return Buffer.concat([length, type, data, checksum]);
}

function pixel(x, y, size) {
  const nx = (x + 0.5) / size;
  const ny = (y + 0.5) / size;
  const cx = nx - 0.5;
  const cy = ny - 0.5;
  const radius = Math.hypot(cx, cy);
  const ring = Math.abs(radius - 0.285) < 0.052;
  const core = Math.hypot(cx + 0.08, cy - 0.05) < 0.105;
  const satellite = Math.hypot(cx - 0.27, cy + 0.19) < 0.047;
  if (ring || core || satellite) return [103, 232, 202, 255];
  const glow = Math.max(0, 1 - radius / 0.72);
  return [Math.round(18 + glow * 21), Math.round(26 + glow * 27), Math.round(46 + glow * 39), 255];
}

function png(size) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y += 1) {
    const row = y * (size * 4 + 1);
    raw[row] = 0;
    for (let x = 0; x < size; x += 1) Buffer.from(pixel(x, y, size)).copy(raw, row + 1 + x * 4);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const images = await Promise.all(
  sizes.map(async (size) => {
    const buffer = png(size);
    await writeFile(new URL(`${size}x${size}.png`, target), buffer);
    return { size, buffer };
  }),
);
await writeFile(new URL("icon.png", target), images.at(-1).buffer);

const icoImages = images.filter(({ size }) => size <= 256);
const directory = Buffer.alloc(6 + icoImages.length * 16);
directory.writeUInt16LE(0, 0);
directory.writeUInt16LE(1, 2);
directory.writeUInt16LE(icoImages.length, 4);
let offset = directory.length;
icoImages.forEach(({ size, buffer }, index) => {
  const entry = 6 + index * 16;
  directory[entry] = size === 256 ? 0 : size;
  directory[entry + 1] = size === 256 ? 0 : size;
  directory[entry + 2] = 0;
  directory[entry + 3] = 0;
  directory.writeUInt16LE(1, entry + 4);
  directory.writeUInt16LE(32, entry + 6);
  directory.writeUInt32LE(buffer.length, entry + 8);
  directory.writeUInt32LE(offset, entry + 12);
  offset += buffer.length;
});
await writeFile(
  new URL("icon.ico", target),
  Buffer.concat([directory, ...icoImages.map(({ buffer }) => buffer)]),
);
