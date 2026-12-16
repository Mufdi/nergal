try {
  if (typeof window.__nergalConsole === "undefined") {
    throw "the page runtime is not installed, so the result cannot be bounded";
  }
  const __nergalValue = await (async () => {
__NERGAL_AGENT_CODE__
})();
  return window.__nergalConsole.capture(__nergalValue);
} catch (error) {
  throw typeof window.__nergalConsole === "undefined"
    ? "script error: the page runtime is not installed, so the result cannot be bounded"
    : window.__nergalConsole.scriptError(error);
}
