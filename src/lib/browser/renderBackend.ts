export type RenderBackend = "webview" | "iframe";

export function chooseRender(_input: { supported: boolean; createFailed: boolean }): RenderBackend {
  throw new Error("not implemented");
}

export function colorToggleVisible(_render: RenderBackend): boolean {
  throw new Error("not implemented");
}
