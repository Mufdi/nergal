export function shouldReportReady(listenersAttached: boolean, hydrated: boolean): boolean {
  return listenersAttached && hydrated;
}
