## 1. Order by schema

- [ ] 1.1 Test (Red): "Spec-lean change shows its tabs in schema order", "Spec-driven-impl change keeps the default order", "Custom schema sets its own order"
- [ ] 1.2 Read the schema name and its definition, and fill `tabs` in the change listing (plan, decisions 1, 2, 4 and 9)

## 2. Files decide which tabs exist

- [ ] 2.1 Test (Red): "Files outside the schema stay reachable", "Missing artifact has no tab", "Archived change follows its schema"
- [ ] 2.2 Append the unlisted files and `specs` in default order; give `_master` the tab `specs`

## 3. Default order

- [ ] 3.1 Test (Red): "Change without a declared schema uses the default order", "Schema without a definition uses the default order", "Schema name with a path is ignored"
- [ ] 3.2 Validate the schema name before the join and fall back to the default order

## 4. Active tab

- [ ] 4.1 Test (Red): "A change opens on its first tab", "The first tab is not remembered", "Remembered tab is kept"
- [ ] 4.2 Derive the active tab and remove the fallback effect (plan, decision 6 and step 3)

## 5. Reads and missing changes

- [ ] 5.1 Test (Red): "Remembered tab that the change does not have", "A late read of an earlier tab is ignored", "A change missing from the list ends the wait". Use promises that the test settles by hand
- [ ] 5.2 Wait for the list, drop replaced reads and show the message for a missing change (plan, step 3)

## 6. Single-spec panel and sessions

- [ ] 6.1 Test (Red): "A chosen spec wins over the remembered tab", "A tab choice stays with the single-spec panel", "A session switch shows the new session's panel". The session test renders the wrapper
- [ ] 6.2 Keep the tab choice of a single-spec panel in its panel tab data (plan, decision 7 and steps 3 and 4)
- [ ] 6.3 Move the wrapper to its own file and key the panel by session (plan, decision 8 and step 3)

## 7. Tab bar

- [ ] 7.1 Test (Red): "Change with only specs opens on the specs list", "Keyboard cycles in the displayed order"
- [ ] 7.2 Build the tab bar from `tabs` and give `plan` its own icon

## 8. Verification

- [ ] 8.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [ ] 8.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 8.3 Walk W1: in the running app, open the archived `2026-12-22-base-ui-toasts`. The tabs read Proposal, Specs, Plan, Tasks, and Plan has its own icon
- [ ] 8.4 Walk W2: open an archived spec-driven-impl change with design and implementation. The tabs read Proposal, Design, Implementation, Tasks, Specs
- [ ] 8.5 Walk W3: with the panel focused, `Shift+←/→` cycles the W1 tabs in the displayed order and wraps (WebKitGTK keys)
