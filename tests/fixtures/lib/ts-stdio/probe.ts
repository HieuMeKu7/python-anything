export function echo(text: string): string { return text }
export async function later(text: string): Promise<string> { return text }
export class Counter {
  private value: number
  constructor(seed: number) { this.value = seed }
  add(n: number): number {
    this.value += n
    return this.value
  }
}
