export function peerDetail(peer: string | null | undefined): string | null {
  const text = peer?.trim();
  return text ? `Process: ${text}` : null;
}
