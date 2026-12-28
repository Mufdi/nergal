# Plan: shift-select-quote

## Decisions

```mermaid
flowchart TD
  P[left press] --> Q{first press, Shift only, not a shell pane}
  Q -- no --> C[release: copy, as today]
  Q -- yes --> R{release: real drag, left button, window kept focus}
  R -- click --> K[click, as today]
  R -- blur or other button --> C
  R -- yes --> B{quote empty}
  B -- yes --> N[nothing]
  B -- no --> D{session waiting}
  D -- yes --> F[copy raw text + toast]
  D -- no --> S[terminal_paste with requireBracketed]
  S -- error --> F
```

- **The backend checks bracketed paste.** `terminal_paste` gets an optional `require_bracketed`. It checks under the same session lock that builds the payload. Alternative: mirror the mode into grid updates. That value can be stale, and every grid fixture would change.
- **The frontend builds the quote in a pure module** (`quoteSelection.ts`: format the text, pick the route). Alternative: a quote flag in Rust. The frontend owns the selection, and `terminal_paste` stays a paste.
- **Waiting rule**: plan review `pending_review` or `undelivered`, or `isAwaitingSession` (`src/lib/sessionIndicatorState.ts:17-19`): pending question, any attention record or root `blocked`. The reason is in the proposal. Alternative: let an `idle` root clear the records, as message delivery does. A record would then be a signal that Nergal ignores.
- **Arm on `detail === 1` only.** A Shift drag that starts as a second click in place then copies. That is the safe direction.
- **Shell panes are recognised by `::` in the terminal key**, as the backend does. Alternative: paste there too. A later Enter would run `> word` and truncate a file.
- **The quote is not sent to the owner agent from a shell pane.** It would type into a terminal the user is not looking at.
- **One trailing LF, inside the paste** (orchestrator default). Typing and a second quote start on a new line. Alternative: none, which joins two quotes on one line. Shell panes are excluded and `requireBracketed` holds, so the LF is inserted, not run.

## Verified codebase facts (do not re-assume)

- A left press always starts a local selection, with mouse tracking too: `src/components/terminal/terminalService.ts:1299-1335`. It calls `preventDefault`. A third press (`detail === 3`) selects the line and returns: `src/components/terminal/terminalService.ts:1320-1323`.
- While dragging, no mouse report reaches the app: `src/components/terminal/terminalService.ts:1344-1350`.
- Release: a selection with equal ends is a click (`routeClick`), else copy and toast: `src/components/terminal/terminalService.ts:1371-1406`.
- A release outside the canvas is finished by a `window` listener, for any button: `src/components/terminal/terminalService.ts:1445-1453`.
- Double click copies the word: `src/components/terminal/terminalService.ts:1455-1473`. Triple click copies the logical line: `src/components/terminal/terminalService.ts:1530-1538`.
- `serializeSelection` reads only rows on screen, trims trailing spaces and joins every row with LF, wrapped rows too: `src/components/terminal/terminalService.ts:1788-1805`.
- A global `window` blur handler already walks all entries: `src/components/terminal/terminalService.ts:276-282`.
- `Entry.sessionId` is the terminal key; `ownerSessionId` is the session: `src/components/terminal/terminalService.ts:105-113`. Shell keys hold `::`: `src/lib/shellPane.ts:13-19`, `src-tauri/src/pty.rs:3051`.
- `terminal_paste` delegates to `terminal_paste_inner`: `src-tauri/src/pty.rs:3029-3044`. Without bracketed paste, LF becomes CR, which runs lines: `src-tauri/src/pty.rs:3123-3129`.
- The bracketed encoder keeps LF as LF and writes `ESC[200~`, the body, `ESC[201~`: `src-tauri/src/pty.rs:3123-3126`. `terminal_paste_inner` writes only that payload, with no later byte: `src-tauri/src/pty.rs:3082-3086`. `note_input` writes nothing: `src-tauri/src/pty.rs:3926-3939`.
- The bracketed encoder removes paste markers only, not other controls: `src-tauri/src/pty.rs:3159-3169`.
- A paste snaps a scrolled view to the bottom: `src-tauri/src/pty.rs:3060-3067`. The text is read before that.
- Rust paste tests have a `session()` helper with no PTY: `src-tauri/src/pty_user_paste_tests.rs:5-12`. The module is mounted at `src-tauri/src/pty.rs:4757-4759`.
- The signals are keyed by session: `pendingAsksAtom`, `pendingAttentionAtom` (`src/stores/askUser.ts:3-9`), `planReviewStatusMapAtom` (`src/stores/plan.ts:33-35`), `programStatusMapAtom` (`src/stores/programStatus.ts:3-18`).
- Writers: questions from `ask:user-pending` (`src/stores/hooks.ts:399-405`, `src-tauri/src/hooks/server.rs:1960-1973`). Attention from every notification except `agent_completed` (`src/stores/hooks.ts:472-481`, `src-tauri/src/hooks/server.rs:1985-2025`).
- Plan review: `pending_review` comes from a plan with a decision path (`src/stores/planReady.ts:16-28`), `undelivered` from a failed decision (`src/components/plan/PlanPanel.tsx:128`).
- Root status comes from `session:program-status` for any agent (`src/stores/hooks.ts:283-289`, `src-tauri/src/pty.rs:661-664`).
- The hook events that mean "needs attention" are plan review, question, notification and permission denial: `src-tauri/src/hooks/events.rs:299-302`. A denial is not a wait; it clears the record (`src/stores/hooks.ts:464-465`).
- Records clear on turn events and can outlive the dialog: `src/stores/hooks.ts:167-180`, `:270-272`.
- Both fallback toasts use type `info`. The shell route keeps the `success` copy toast.
- Toast types include `info`: `src/stores/toast.ts:11`.
- A happy-dom harness that mounts real terminals with mocked `invoke` exists: `src/components/terminal/terminalTextSize.test.ts:1-80`.

## Execution order

1. `src-tauri/src/pty.rs`: add a pure payload check that errors when bracketed paste is required and off. Call it before the snap and before any write. `terminal_paste_inner` keeps its signature and passes `false`. Risk: other paste callers change behaviour. Mitigation: the argument is optional and defaults to `false`.
2. `src/components/terminal/quoteSelection.ts` (new): formatter and route. Remove characters before the split into lines, after the newline forms become LF.
3. `terminalService.ts`: one `Entry` flag set at every left press, true only for `detail === 1`; the blur handler clears it. `finishSelectionDrag` quotes only when the flag is set and the release is button 0. Reuse `serializeSelection` and `copyWithToast` (it needs a message and type for the fallback). Read the four signals at release with `ownerSessionId`. Risk: a change to plain copy. Mitigation: the plain path stays as it is and has its own scenario.

Edge verdicts, no extra code:

- A record can outlive its dialog, under any root status: after "Chat about this", or while an approved tool runs. Shift drag then copies. Accepted: the text is kept and the toast says "may be".
- A wait with no record, or one whose record has not arrived, receives the paste. It holds no CR.
- A Codex approval sends an OSC 9 notice (`openspec/specs/desktop-notification-policy/spec.md:162-165`). It reaches `terminal:alert` and only notifies (`src/stores/hooks.ts:531-544`). Without an applied `blocked` report, the quote is pasted. Alternative: record the notice. It is free text with no closing event, so the record would never clear reliably.
- A background agent that needs input holds its record through `PostToolUse` and `Stop` (`src/lib/agentTelemetry.ts:29-30`). It clears on `agent_completed`, a prompt submit or session end. Shift drag copies meanwhile, possibly across turns.
- PTY output can clear or replace the root status. The hook records still count.
- The app can turn bracketed paste off between the check and the write. The window is microseconds; accepted.
- The main pane can hold a plain shell after the agent exits. With bracketed paste on, the shell inserts the text and does not run it. Enter is the user's act.
- A crashed agent can leave the mode on while a shell without bracketed paste reads. The LF would run `> word`. The `bash` and `zsh` prompts set the mode themselves; accepted.
- A selection scrolled partly off screen quotes only the visible rows, as drag copy does.
