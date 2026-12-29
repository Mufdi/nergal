export interface GuideSection {
  title: string;
  explanation: string;
  chunks: number[];
}

export interface GuideResult {
  head: string;
  diff: string;
  sections: GuideSection[];
  partly_read: number[];
  not_read: number[];
}

export interface Run {
  args: Record<string, unknown>;
  resolve: (result: GuideResult) => void;
  reject: (error: { code: string; message?: string }) => void;
}

export const backend = {
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  diffs: {} as Record<number, string>,
  prs: [] as Record<string, unknown>[],
  branches: {} as Record<string, string>,
  runs: [] as Run[],
};

export const callsOf = (cmd: string) => backend.calls.filter((call) => call.cmd === cmd);

export async function invoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  backend.calls.push({ cmd, args });
  if (cmd === "get_pr_description") return { body: "", cut: false };
  if (cmd === "get_pr_diff") return backend.diffs[args.prNumber as number];
  if (cmd === "list_prs") return backend.prs;
  if (cmd === "get_session_git_info") {
    const branch = backend.branches[args.sessionId as string] ?? "main";
    return { branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 };
  }
  if (cmd === "generate_pr_guide") {
    return new Promise<GuideResult>((resolve, reject) => {
      backend.runs.push({ args, resolve, reject });
    });
  }
  if (cmd === "cancel_pr_guide") {
    backend.runs.find((run) => run.args.requestId === args.requestId)?.reject({ code: "cancelled" });
  }
  return null;
}

export const listen = async () => () => {};
export const subscribe = () => () => {};
export const generateId = (prefix = "id") => `${prefix}-${backend.calls.length}-${backend.runs.length}`;
