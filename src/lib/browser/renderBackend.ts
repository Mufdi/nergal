export type RenderBackend = "webview" | "iframe";

export function chooseRender(input: { supported: boolean; createFailed: boolean }): RenderBackend {
  return input.supported && !input.createFailed ? "webview" : "iframe";
}

export function colorToggleVisible(render: RenderBackend): boolean {
  return render === "iframe";
}

export function effectiveRender(tabRender: RenderBackend | undefined, supported: boolean | null): RenderBackend {
  return chooseRender({ supported: supported !== false, createFailed: tabRender === "iframe" });
}
