export function cellSpan(cells: ReadonlyArray<{ ch: string }>, x: number): 1 | 2 {
  return cells[x + 1]?.ch === "" && cells[x]?.ch !== "" ? 2 : 1;
}

export function ownerCol(cells: ReadonlyArray<{ ch: string }>, col: number): number {
  return col > 0 && cells[col]?.ch === "" ? col - 1 : col;
}
