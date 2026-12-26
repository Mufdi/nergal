// `frame-src 'none'` on the outer document stops every navigation of the inner frame, whatever
// markup the page holds; rewriting its links would miss shadow roots.
const POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-src 'none'";
const STYLE = "html,body{margin:0;height:100%}iframe{display:block;border:0;width:100%;height:100%;background:#fff}";

function attribute(value: string): string {
  return value.replaceAll("&", "&amp;").replaceAll('"', "&quot;");
}

export function previewDocument(page: string): string {
  return `<meta http-equiv="Content-Security-Policy" content="${POLICY}"><style>${STYLE}</style><iframe sandbox="" title="Artifact page" srcdoc="${attribute(page)}"></iframe>`;
}
