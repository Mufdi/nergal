export function visiblePorts(ports: number[], appPort: number | null): number[] {
  return ports.filter((port) => port !== appPort);
}
