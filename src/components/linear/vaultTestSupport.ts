export function installDomShims() {
  const rect = {
    x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, width: 0, height: 0,
    toJSON: () => ({}),
  };
  const emptyRects = Object.assign([], { item: () => null });
  const proto = Range.prototype as unknown as Record<string, unknown>;
  proto.getClientRects ??= () => emptyRects;
  proto.getBoundingClientRect ??= () => rect;
  if (!document.elementFromPoint) document.elementFromPoint = () => null;
}

export const FRI_469_NOTE = {
  id: "FRI-469",
  title: "Skills browser integrado",
  projectDir: "Nergal",
  project: "Nergal",
  linearStatus: "Backlog",
  linearStatusType: "backlog",
  linearPriority: "Low",
  milestone: "4 · Integraciones",
  estimate: 5,
  labels: ["Feature"],
  assignee: "mufdidev",
  body: "\nOriginal body.\n",
  hash: "hash-1",
  editable: true,
};
