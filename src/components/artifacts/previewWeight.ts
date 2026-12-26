/// 100,000 elements drawn through nested `<use>` blocked the window for 4 s in WebKitGTK, and a
/// 1.5 KB page with more levels took 15 GB. The frame shares the web process of the whole window.
export const MAX_REFERENCED_ELEMENTS = 20_000;
const MAX_DEPTH = 1_000;
const USE_TAG = /<(\w+:)?use\b/i;

function referencedElements(tree: ParentNode): number {
  const ids = new Map<string, Element>();
  for (const el of tree.querySelectorAll("[id]")) if (!ids.has(el.id)) ids.set(el.id, el);
  const sizes = new Map<Element, number>();

  function target(use: Element): Element | undefined {
    const href = use.getAttribute("href") ?? use.getAttribute("xlink:href") ?? "";
    const id = href.slice(href.indexOf("#") + 1);
    let decoded = id;
    try {
      decoded = decodeURIComponent(id);
    } catch {
      // A stray `%` is a literal part of the id.
    }
    return ids.get(id) ?? ids.get(decoded);
  }

  function size(el: Element | undefined, depth: number): number {
    if (!el) return 0;
    if (depth > MAX_DEPTH) return Infinity;
    const known = sizes.get(el);
    if (known !== undefined) return known;
    // A cycle draws nothing, so an element under measurement counts as empty.
    sizes.set(el, 0);
    let total = 1;
    for (const child of el.children) total += size(child, depth + 1);
    if (el.localName === "use") total += size(target(el), depth + 1);
    sizes.set(el, total);
    return total;
  }

  let total = 0;
  for (const el of tree.querySelectorAll("use")) total += size(target(el), 0);
  // The browser turns some templates into shadow roots, and queries do not enter a template.
  for (const el of tree.querySelectorAll("template")) total += referencedElements(el.content);
  return total;
}

function hasReferencingImage(value: string): boolean {
  if (!/data:image\/svg/i.test(value)) return false;
  const text = value.replace(/%([0-9a-f]{2})/gi, (_, hex: string) => String.fromCharCode(parseInt(hex, 16)));
  if (USE_TAG.test(text)) return true;
  for (const [, encoded] of text.matchAll(/data:image\/svg[^,"')]{0,200};\s*base64\s*,([A-Za-z0-9+/=\s]*)/gi)) {
    try {
      if (USE_TAG.test(atob(encoded))) return true;
    } catch {
      // The browser cannot decode it either, so it draws nothing.
    }
  }
  return false;
}

function imagesReference(tree: ParentNode): boolean {
  for (const el of tree.querySelectorAll("*")) {
    if (el.localName === "style" && hasReferencingImage(el.textContent ?? "")) return true;
    for (const { value } of el.attributes) if (hasReferencingImage(value)) return true;
    if (el instanceof HTMLTemplateElement && imagesReference(el.content)) return true;
  }
  return false;
}

/// True when drawing the page multiplies its SVG elements past the limit. An SVG image that holds
/// a `<use>` counts as past it: its content is not measured.
export function tooHeavyToPreview(page: string): boolean {
  const doc = new DOMParser().parseFromString(page, "text/html");
  return referencedElements(doc) > MAX_REFERENCED_ELEMENTS || imagesReference(doc);
}
