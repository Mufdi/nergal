import { ownerCol } from "./cellSpan";

export function wordRangeIn(
  row: ReadonlyArray<{ ch: string }>,
  cols: number,
  col: number,
): { startCol: number; endCol: number } | null {
  const ch = row[col]?.ch;
  if (ch === undefined || ch === " ") return null;
  const owner = ownerCol(row, col);
  const ownerCh = row[owner]?.ch;
  if (ownerCh === "" || ownerCh === " ") return null;
  let startCol = owner;
  while (startCol > 0) {
    const prev = row[startCol - 1]?.ch;
    if (prev === undefined || prev === " ") break;
    startCol -= 1;
  }
  let endCol = col;
  while (endCol < cols - 1) {
    const next = row[endCol + 1]?.ch;
    if (next === undefined || next === " ") break;
    endCol += 1;
  }
  return { startCol, endCol };
}
