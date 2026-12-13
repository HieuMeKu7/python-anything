// Regression cases from the review of the py-worker bridge (P0-01, P0-02, P0-04, P1-05 to P1-09).

export function shout(x: string): string {
  if (typeof x !== "string") throw new TypeError("want a string");
  return x.toUpperCase() + "!";
}

export function present(xs: number[]): number {
  let n = 0;
  for (let i = 0; i < xs.length; i++) if (i in xs) n++;
  return n;
}

export function mixedKeys(): Set<unknown> {
  return new Set<unknown>([true, 1, 1n]);
}

export function bump(o: { n: number }): { n: number } {
  o.n += 1;
  return o;
}

// The result holds the argument itself, and one object at two places: a copy splits both.
export function wrap(o: { n: number }): { o: { n: number } } {
  return { o };
}

export function twice(n: number): { n: number }[] {
  const x = { n };
  return [x, x];
}

export function halves(n: number): Int16Array {
  return Int16Array.of(n, -n);
}

export class Tally {
  private total: number;
  constructor(start: number) {
    this.total = start;
  }
  // Prints and changes `seen` through aliases that the source scan does not follow, so the class
  // is bridged and only the recorded effects of each step can tell a port that skips them.
  add(n: number, seen: number[]): number {
    const out = globalThis["console"];
    out["log"]("add " + n);
    const list = seen;
    list.push(n);
    this.total += n;
    return this.total;
  }
}
