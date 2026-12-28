## 1. Quote on Shift drag

- [ ] 1.1 Test (Red), new `src/components/terminal/shiftQuote.test.ts`: "Shift drag pastes two rows as a quote", "Drag without Shift alone still copies", "Shift click without movement stays a click"
- [ ] 1.2 Add the formatter and route module, and wire the press flag (`detail === 1`) and release path in `terminalService.ts`

## 2. Gestures and selection shapes

- [ ] 2.1 Test (Red), same file: "Shift double and triple click only copy", "Second Shift press that moves does not quote", "Blank selection does nothing", "Blank rows at both ends are dropped"
- [ ] 2.2 Make 2.1 pass
- [ ] 2.3 Test (Red), same file: "Wrapped rows quote as separate lines", "Scrolled back rows are quoted as shown", "Split pane receives its own quote"
- [ ] 2.4 Make 2.3 pass
- [ ] 2.5 Test (Red), same file: "Window blur during the drag cancels the quote"
- [ ] 2.6 Clear the press flag in the window blur handler

## 3. Unsafe targets

- [ ] 3.1 Test (Red), same file: "Shell pane keeps the plain copy", "Waiting session copies instead". Each case sets only its records; the root-`blocked` case uses a Codex session
- [ ] 3.2 Add the shell route (plain copy and its `success` toast) and the waiting rule (copy with an `info` toast)
- [ ] 3.3 Test (Red): "Bracketed paste off copies instead", in `pty_user_paste_tests.rs` (required and off is an error; required and on is wrapped; not required is unchanged) and in `shiftQuote.test.ts` (a rejected paste copies)
- [ ] 3.4 Add `require_bracketed` to `terminal_paste` and the fallback copy in the frontend
- [ ] 3.5 Test (Red), in `pty_user_paste_tests.rs`: "The only newline after the quote is inside the paste" (it pins today's encoder, so it may pass at once)

## 4. Hostile text

- [ ] 4.1 Test (Red), in `shiftQuote.test.ts`, through the real drag: "Hostile characters cannot leave the paste"
- [ ] 4.2 Remove the characters in the formatter, before it trims rows and drops blank ones

## 5. Verification

- [ ] 5.1 `npx tsc --noEmit` and `npx vitest run src/components/terminal`
- [ ] 5.2 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [ ] 5.3 Manual, running app with Claude Code: Shift drag over output puts the quote in the prompt and sends nothing
- [ ] 5.4 Manual: in Claude Code, Shift drag in the WebKitGTK window opens no native menu and keeps the keyboard in the terminal
- [ ] 5.5 Manual: during a Codex approval where the session shows the attention state (root `blocked`), Shift drag copies and pastes nothing. A paste without that state is the accepted gap: tell the user if an ordinary approval shows no attention state
