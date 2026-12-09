export function cellSpan(_cells: ReadonlyArray<{ ch: string }>, _x: number): 1 | 2 {
  return 1;
}

export function ownerCol(_cells: ReadonlyArray<{ ch: string }>, col: number): number {
  return col;
}
