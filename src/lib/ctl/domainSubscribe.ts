import { subscribe } from "@/lib/tauri";

interface DomainChanged {
  domain: string;
  session_id?: string;
}

export function onCtlDomainChanged(domain: string, sessionId: string, handler: () => void): () => void {
  return subscribe<DomainChanged>("ctl:domain-changed", (event) => {
    if (event.domain === domain && event.session_id === sessionId) handler();
  });
}
