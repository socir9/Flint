const digits = [
  "111101101101111",
  "010110010010111",
  "111001111100111",
  "111001111001111",
  "101101111001001",
  "111100111001111",
  "111100111101111",
  "111001001001001",
  "111101111101111",
  "111101111001111",
];

export function badgeBitmap(count: number): Buffer {
  const bitmap = Buffer.alloc(32 * 32 * 4);
  const text = String(Math.min(99, Math.max(0, Math.trunc(count))));
  for (let row = 0; row < 32; row += 1) {
    for (let column = 0; column < 32; column += 1) {
      if ((row - 15.5) ** 2 + (column - 15.5) ** 2 > 15.5 ** 2) continue;
      const offset = (row * 32 + column) * 4;
      bitmap.set([50, 55, 205, 255], offset);
    }
  }
  const start = Math.floor((32 - (text.length * 8 - 2)) / 2);
  [...text].forEach((digit, index) => {
    const pattern = digits[Number(digit)]!;
    [...pattern].forEach((pixel, position) => {
      if (pixel !== "1") return;
      for (let row = 0; row < 2; row += 1) {
        for (let column = 0; column < 2; column += 1) {
          const offset =
            ((11 + Math.floor(position / 3) * 2 + row) * 32 +
              start +
              index * 8 +
              (position % 3) * 2 +
              column) *
            4;
          bitmap.set([255, 255, 255, 255], offset);
        }
      }
    });
  });
  return bitmap;
}
