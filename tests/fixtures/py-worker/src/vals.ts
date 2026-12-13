export function clamp(n: number, low: number, high: number): number {
  return Math.min(Math.max(n, low), high);
}

export function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .toUpperCase();
}

export function pushTwice(list: number[], x: number): number {
  list.push(x);
  list.push(x);
  return list.length;
}

export function greet(name: string): void {
  console.log("hi " + name);
}

export function addBig(a: bigint, b: bigint): bigint {
  return a + b;
}

export function counts(words: string[]): Map<string, number> {
  const m = new Map<string, number>();
  for (const w of words) m.set(w, (m.get(w) ?? 0) + 1);
  return m;
}

export function unique(xs: number[]): Set<number> {
  return new Set(xs);
}

export function checksum(bytes: Uint8Array): number {
  let sum = 0;
  for (const b of bytes) sum = (sum * 31 + b) % 65521;
  return sum;
}

export function sorted(xs: number[]): number[] {
  return [...xs].sort();
}

export function label(n: number): string {
  return `n=${n}`;
}
