---
type: review
feature: spec-tabs-by-schema
reviewer: adversarial
reviewed_at: 2026-12-26T08:40:00
verdict: PASS_WITH_NOTES
---

# Review — spec-tabs-by-schema

## Diff scope

- Files changed: 5 tracked (+198 / -111 against 256fd8a1, tasks.md included), 5 new source or test files

Method: vitest ran in a copy of the worktree outside the repo (12 existing panel tests and 4 probes, all pass). The same probes ran on the base versions of the three frontend files. The parsing functions `declared_tabs` and `order_tabs` ran in a standalone rustc program. `tsc --noEmit` on the worktree printed no error. The Rust test suite was NOT run (cargo is reserved) and the app was not walked.

## Pass 1 — Bugs

- [Nit] `src/components/spec/SpecPanel.tsx:383` — Reproduced, new in this change. While the change list is pending, the path is null and the effect sets `loading` to false. When the list arrives, one commit renders the tab bar over an empty body, before the read effect sets `loading` to true. Input: open any change. DOM commits: `Loading...`, then tabs with no content, then the text; the base has no empty commit. Whether the eye sees it depends on the paint → leave `loading` true while `!listSettled`.
- [Nit] `src/components/spec/SpecContentWrapper.tsx:33` — Reproduced, new in this change. Input: the same change open in sessions A and B, annotation mode on in A, "my draft" typed in the global comment box, switch to B and back to A. The box and the text are gone; the base keeps them. Saved annotations are not affected. The proposal asks for a clean start, but plan decision 8 lists only choice, spec, change list and reads, not typed text → accept it on record, or keep the draft outside the component.
- [Nit] `src-tauri/src/commands/openspec.rs:29` — Reproduced on the functions. YAML comments are kept as part of the value. `schema: lean # note` gives the default order (`proposal, tasks, plan, specs`); `generates: plan.md # the plan` moves Plan after Tasks. Also, a top-level `description: |` block with a line `generates: tasks.md` at indent 2, above artifacts at indent 4, wins the smallest-indent rule and puts Tasks first. No file in this repo has these forms, and no tab is lost → cut an unquoted value at ` #`, and read only after the `artifacts:` line.
- [Nit] `src/components/spec/SpecPanel.tsx:420` — Reproduced, pre-existing (same on the base). In the panel of spec `alpha`, choose Tasks and then Specs: the list of specs shows. Choose Tasks, leave the panel, return, then choose Specs: the text of `alpha` shows. The same click gives two results → in a single-spec panel, keep `activeSpec` on a tab switch.
- [Nit] `src-tauri/src/commands/openspec.rs:86` — Tab keys reproduced on the function, panel effect read; pre-existing. A top-level `specs.md` shares the key `specs` with the capability tab, so its text is never reachable. Without a `specs/` directory, its tab shows "No capability specs". This misses "one tab for each top-level Markdown file" for that one name. None of the 158 changes in this repo has such a file → record a verdict; a fix needs a distinct key.

## Pass 2 — Security

- No finding. The schema name is checked before the join (`openspec.rs:42-49`), and the definition only reorders keys that already exist (`openspec.rs:90`).

## Pass 3 — Compliance

Every requirement of the delta spec has an implementing path:

- [x] Artifact tabs follow the order of the change's schema — `openspec.rs:33-97`, `openspec.rs:173`, archived changes through the same scan, `SpecPanel.tsx:423`
- [x] Default order of the artifact tabs — `openspec.rs:47-56`, `openspec.rs:81-97`
- [x] The active tab always belongs to the change — `SpecPanel.tsx:89-96` (derived), `:124-134` (wait for the list), `:378-405` (replaced reads), `:659` (missing change), `:440-448` (cycling)
- [x] A panel opened from a single spec shows that spec — `SpecPanel.tsx:90-100`, `rightPanel.ts:345`, `SpecContentWrapper.tsx:33` (session key)

Inputs that behave correctly: CRLF in both files, quoted names, `generates` as a list (that tab falls back to the default position), inline `artifacts` (default order), `_master`, change without a schema, a failed list, reopening a closed single-spec panel.

Docs: `docs/patterns.md:212` cites `SpecPanel.tsx:389` for the cycling handler, now at line 440. The anchor was already stale on the base; the contract it describes still holds.

## Harness entropy check

- Speculative abstractions: no. WHAT-comments: none that needs a fix. New dependencies: none.
- `SpecContentWrapper.tsx` repeats the markup of the private `PlaceholderView` of `RightPanel.tsx`; small, no action needed.

## Verdict

PASS_WITH_NOTES — No Important finding. The order, the derived tab, the dropped reads and the session reset match the delta spec. Two nits are new behaviour in the panel (an empty commit on open, a lost comment draft on a session switch), one is a parsing limit, two existed before. The Rust suite and walks W1 to W3 are still open (tasks 8.1 to 8.5).
