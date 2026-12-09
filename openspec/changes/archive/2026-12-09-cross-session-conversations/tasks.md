## 1. Backend conversations

- [x] 1.1 Test (Red): Rust tests for `group_conversations` and the last-message query: scenarios "Two threads of one pair make one row", "A different set is a different row", status rule, sort by last message, preview truncation at 120 `chars()` with a multibyte test and newlines collapsed, summary = newest non-empty, unread flag and `unread_by` per receiving session, 3-participant key; messages-by-key orders threads by last message (reopened old thread lands last); mark-conversation-seen clears every thread.
- [x] 1.2 Add `cross_session_last_messages` in `src-tauri/src/db/cross_session.rs`.
- [x] 1.3 Add `group_conversations` and the commands `cross_session_conversations`, `cross_session_conversation_messages`, `cross_session_mark_conversation_seen`, `cross_session_live_sessions` in `src-tauri/src/mcp/messaging.rs`; add `participants` to the `crossmsg:new` payload; register the commands in `src-tauri/src/lib.rs`.
- [x] 1.4 Test (Red) + implement: `session:liveness` is emitted at each of the five `live_ptys` transitions (reserve, rollback, aborted spawn, agent EOF, kill) — tests drive each transition through the existing PTY/agent-state test harness with a recording emitter; both `crossmsg:new` emitters carry `participants`; `cross_session_mark_conversation_seen` emits `crossmsg:human-seen`.

## 2. Session colors

- [x] 2.1 Test (Red): vitest for `assignSessionColors`: scenarios "Three live sessions get three colors", "No repeats up to the palette size", repeat order past 8, non-live → neutral.
- [x] 2.2 Add `src/stores/sessionColors.ts` (palette, pure assignment, `liveSessionIdsAtom`, `sessionColorMapAtom`).

## 3. Store

- [x] 3.1 Test (Red): vitest for the store: conversation loader and message fetch drop stale responses; the open map stores conversation keys; a list load without the open key returns the session to the list ("A conversation that disappears returns to the list"); `crossmsg:new` with 3 participants writes the exact key; `session:liveness` refetches live sessions; `crossSessionActiveParticipantsAtom` still reflects active threads. The test-writer also updates the existing suites that assume thread ids in the map (crossSessionThreadScope*, crossSessionThreadSwitch*, crossSessionThreadsDeleted*, recorded as a contract-change ruling).
- [x] 3.2 Implement the conversation atoms, loaders and refresh wiring in `src/stores/crossSession.ts`.

## 4. Panel

- [x] 4.1 Test (Red): vitest for the pure helpers the panel uses: `rowLabel(conversation, activeSessionId, nameOf)`, `summaryLine(conversation)` ("Active conversation previews the last message", "Closed conversation shows the summary"), `goToTarget(conversation, activeSessionId, messages)` ("G jumps to the other side", newest other author), `isGoToKey(e, leaderPending)` (KeyG or key g; rejects Shift/Ctrl/Alt/Meta, defaultPrevented, leader pending, fields), `shouldStickToBottom(prevScrollTop, prevScrollHeight, clientHeight)` with the 8 px threshold, `scrollActionFor(prevKey, nextKey, stick)` (key change → bottom), and `goToTarget` fallback to the first other participant and no-op for an unknown session.
- [x] 4.2 Rewrite `CrossSessionPanel.tsx`: conversation rows with liveness dots and tooltips, detail with thread separators, bottom anchoring, stronger bubbles with sender colors, `G`, `PanelHintFooter` hints.

## 5. Walk revision (2026-12-09)

- [x] 5.1 Test (Red): vitest: `rowLabel` lists every participant, others first and the active session last (scenario "A group conversation lists every participant"); a pure `rowParticipants` (or the same order) drives one liveness dot per participant; a pure `messageClock(epochSecs)` returns local `HH:MM` 24 h and the own-message footer reads `15:32 · ✓✓ seen` (scenario "A message shows its clock time"); a pure `goToTargets(conversation, activeSessionId, knownSessions)` returns one id for a pair and every other known participant for a group, and `goToHintLabel` returns the name for one and "go to…" for several (scenario "G in a group conversation asks where to go").
- [x] 5.2 Panel: all participants with a dot each; clock time in every message footer; `G` opens a session picker dialog for groups (shared picker component with the Clear chats dialog) and switches through the sidebar open path.

## 6. Verification

- [x] 6.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`
- [x] 6.2 `npx tsc --noEmit && pnpm test`
- [x] 6.3 The /work gates script: `work-gates.sh main cross-session-conversations`
- [x] 6.4 Manual (walk): each row shows every participant with a liveness dot, the last message time and the summary line. The old-plus-new thread grouping is covered by the Rust test "Two threads of one pair make one row"; the user ruled the manual case unnecessary (one thread per pair now, 2026-12-09).
- [x] 6.5 Manual (walk): opening a long conversation lands at the newest message; separators mark each thread; received bubbles use the sender's color; `G` jumps to the other session.
