/// Git lists a nested repository as `dir/`, so the last segment alone would be an empty name.
export function fileName(path: string): string {
  const cut = path.lastIndexOf("/", path.endsWith("/") ? path.length - 2 : path.length);
  return path.slice(cut + 1) || path;
}
