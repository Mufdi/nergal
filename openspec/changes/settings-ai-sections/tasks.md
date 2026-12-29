## 1. Sections

- [x] 1.1 Test: "The AI menu holds the agent and model sections", "A translation notice opens the model section"
- [x] 1.2 `src/components/settings/SettingsPanel.tsx` (menu and mounts), `AgentControlSection.tsx` split from `McpSection.tsx`, `SummarySection.tsx` (copy)
- [x] 1.3 Links: `src/components/plan/TranslationControls.tsx`, `src/components/git/PrGuide.tsx`, `src/lib/onboarding/items.ts`; `src-tauri/src/ctl/registry_args.rs` (`settings.open` sections)

## 2. Verification

- [x] 2.1 `npx tsc --noEmit`, `npx vitest run`, `cargo test`
