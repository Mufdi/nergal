const __nergalRecorder = window.__nergalConsole;
if (typeof __nergalRecorder === "undefined") return 0;
try {
  const __nergalValue = await (async () => {
__NERGAL_AGENT_CODE__
})();
  __nergalRecorder.keep(__nergalId, __nergalRecorder.capture(__nergalValue));
} catch (error) {
  __nergalRecorder.fail(__nergalId, error);
}
return 0;
