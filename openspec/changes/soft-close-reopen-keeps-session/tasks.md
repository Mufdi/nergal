## 1. Reopen during the soft-close window

- [x] 1.1 Test (Red): a session reopened as a tab or only in a pane during the window is not destroyed or pruned at finalize; a session not reopened is still destroyed; "Undo" after a reopen adds no tab and no pane; a property over interleavings of close, reopen, undo and time.
- [x] 1.2 `finalizeSessionCloseAction` skips a session open in a tab or a pane: drops the pending close, clears the timer, dismisses the toast, destroys and prunes nothing.
- [x] 1.3 Test (Red), iprev round 1: a reopen drops the pending close at once (timer cleared, toast dismissed) through the real open paths; reopen-last skips a reopened session and restores the previous close; closing again replaces the pending close; the toast button names the current "reopen-tab" binding.
- [x] 1.4 A store subscription drops the pending close of a session that reappears in a tab or a pane; `softCloseSessionAction` replaces an existing pending close for the same session; the toast button reads `Undo (<binding>)` from the resolved "reopen-tab" keys.

## 2. Verification

- [x] 2.1 `npx tsc --noEmit && pnpm test`
- [x] 2.2 `~/.claude/skills/work/scripts/work-gates.sh <base> soft-close-reopen-keeps-session`
- [ ] 2.3 Manual walk (installed `.deb`): close a session tab, reopen it from the sidebar before the 5 s toast ends, wait 10 s, and confirm the terminal keeps its content and its agent process.
