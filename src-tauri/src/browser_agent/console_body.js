try {
  if (typeof window.__nergalConsole === "undefined") {
    return '{"ok":false,"error":"no_runtime"}';
  }
  return window.__nergalConsole.readCapped(after, __NERGAL_LEVEL__, limit);
} catch (error) {
  throw typeof window.__nergalConsole === "undefined"
    ? "script error: the page runtime is not installed"
    : window.__nergalConsole.scriptError(error);
}
