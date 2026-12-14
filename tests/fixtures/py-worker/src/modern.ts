export function shift(d: Date): Date {
  return new Date(d.getTime() + 1);
}

export function accepts(pattern: RegExp, text: string): boolean {
  return pattern.test(text);
}

export function searchAt(n: number): RegExp {
  const pattern = /a\d+/gy;
  pattern.lastIndex = n;
  return pattern;
}

export function copyWords(words: Int16Array): Int16Array {
  return new Int16Array(words);
}

export async function twice(n: number): Promise<number> {
  if (n < 0) throw new RangeError("negative");
  return n * 2;
}

export function draw(n: number): number[] {
  return [n, Date.now(), Math.random(), Math.random()];
}

// A lazy iterator stays in JS even when the adjacent functions are ported.
export function* sequence(n: number): Generator<number> {
  yield n;
  yield n + 1;
}
