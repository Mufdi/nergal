## Frontend

Scope: `git diff 1dcd0a4b..HEAD -- src/`. Static review only; no rendered checks.

### Important

None.

### Nit

1. `src/components/settings/SettingsPanel.tsx:3526` The hint's first sentence has 28 words. Split it: "Turns off Claude Code's agents view. That view opens with left arrow on an empty prompt, /background or --bg, and moves a session out of Nergal."
2. `src/components/settings/SettingsPanel.tsx:3526` The last sentence "Applies to sessions Nergal starts or resumes after the change" is stiff. Suggest: "Takes effect for sessions you start or resume from now on."
3. `src/components/settings/SettingsPanel.tsx:2160` The `agents` keywords miss "keep", "terminal" and "session". Searching "terminal" or "session" will not find the setting. "tab", "view" and "background" are covered.
4. `src/components/settings/SettingsPanel.tsx:3517` The row sits between Default Agent and the detected-agents list. It only affects Claude Code, which the label names. Acceptable; no change needed.
5. `src/stores/config.ts:22` The default `true` matches Rust (`config.rs:455`). The first paint before `get_config` resolves shows the toggle on, which is the intended state.

### Checks that passed

- Markup matches the `panel_glow` row (`SettingsPanel.tsx:2080`): same flex row, `Switch` with `id`, `aria-label`, `className="mt-0.5"`, and a `label htmlFor` matching the id.
- The id follows the `setting-<config_key>` convention.
- Saved via `handleToggleChange`, the normal `save_config` path. The key is not backend-owned: it is a plain serialized bool in `config.rs:253`.
- Type (`types.ts:52`), default (`config.ts:22`) and Rust default agree.
- Keyboard: the Radix `Switch` renders a `button`, which matches `FOCUSABLE_SELECTOR` (`SettingsPanel.tsx:2919`). The Settings nav can reach it.
- Copy is English only, with no voseo. No new colors, icons, animations or anti-slop patterns.
- SECTION_KEYWORDS: "background agents view tab" was added, so search finds the Agents section for those words.

### Needs the user's eye in the live app

- The Agents section layout: toggle spacing against the Select above and the detected-agents list below.
- The hint wraps cleanly at narrow Settings widths (it is long).
- Tab and arrow navigation lands on the switch, and Space toggles it.
- Search "agents view" and "background" in the Settings rail and confirm the Agents section appears.
- The toggle persists across a restart.

### Verdict

🟢 No Important findings. Nits are copy and search keywords only.
