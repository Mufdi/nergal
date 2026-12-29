// Loaded by the `@/lib/tauri` mock factory, so it imports no app module.
import { invoke as baseInvoke } from "./prGuideTauri";

export * from "./prGuideTauri";

export interface Description {
  body: string;
  cut: boolean;
}

export interface TranslateRequest {
  passages: string[];
  resolve: (answers: string[]) => void;
}

export const next = {
  descriptions: {} as Record<number, Description>,
  descriptionFailures: 0,
  holdDescription: false,
  heldDescriptions: [] as { resolve: (value: Description) => void; reject: (error: string) => void }[],
  diffError: null as string | null,
  holdDiff: false,
  translations: [] as TranslateRequest[],
  sent: [] as string[][],
  clipboard: [] as string[],
  summary: null as Record<string, unknown> | null,
};

export function resetNext() {
  next.descriptions = {};
  next.descriptionFailures = 0;
  next.holdDescription = false;
  next.heldDescriptions = [];
  next.diffError = null;
  next.holdDiff = false;
  next.translations = [];
  next.sent = [];
  next.clipboard = [];
  next.summary = null;
}

export async function invoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  // The base records every call; a generate_pr_guide promise is returned as it is.
  const base = baseInvoke(cmd, args);
  switch (cmd) {
    case "get_pr_diff":
      if (next.diffError) throw next.diffError;
      return next.holdDiff ? new Promise<string>(() => {}) : base;
    case "get_pr_description":
      if (next.descriptionFailures > 0) {
        next.descriptionFailures -= 1;
        throw "gh failed";
      }
      if (next.holdDescription) {
        return new Promise<Description>((resolve, reject) => next.heldDescriptions.push({ resolve, reject }));
      }
      return next.descriptions[args.prNumber as number] ?? { body: "", cut: false };
    case "translation_language":
      return "Spanish";
    case "translate_passages":
      return new Promise<string[]>((resolve) => {
        next.sent.push(args.passages as string[]);
        next.translations.push({ passages: args.passages as string[], resolve });
      });
    case "terminal_clipboard_write":
      next.clipboard.push(args.text as string);
      return null;
    case "summary_get_settings":
      return next.summary;
    default:
      return base;
  }
}
