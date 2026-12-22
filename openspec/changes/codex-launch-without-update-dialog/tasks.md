## 1. Launch without the dialog

- [ ] 1.1 Test (Red): "A fresh launch skips the update dialog", "A resume skips the update dialog", "An explicit update check choice is left alone"
- [ ] 1.2 Push the `check_for_update_on_startup=false` pair in the Codex launch args unless the config sets the key to a boolean

## 2. Config edge cases

- [ ] 2.1 Test (Red): "A malformed update check choice still skips the dialog", "An explicit opt-out is respected"
- [ ] 2.2 Keep the `update_plan` opt-out independent of the new pair

## 3. Version comparison

- [ ] 3.1 Test (Red): "Versions compare as numbers", "An equal or older release stays silent", "An unreadable version stays silent"
- [ ] 3.2 Add the pure comparison between the installed version and the release tag

## 4. Notice

- [ ] 4.1 Test (Red): "A newer Codex release shows a toast", "Both update toasts stay visible", "A user who turned the check off gets no request"
- [ ] 4.2 Add the `check_codex_update` command, its registration and its ctl coverage row
- [ ] 4.3 Show the toast once per launch

## 5. Unchanged update_plan behaviour

- [ ] 5.1 Test (Red): "A fresh launch enables update_plan", "A resume enables update_plan", "A missing or malformed config enables update_plan", "CODEX_HOME decides the config path", "Fresh launch carries --no-daemon", "Resume forms carry --no-daemon", "Permission presets keep their flags", "An older Codex gets no --no-daemon", "Resume invokes codex resume", "No stored thread id", "Stored thread id resumes that thread", "Manual reopen without a thread id is unchanged" (existing tests; the two named in plan.md change)

## 6. Verification

- [ ] 6.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo fmt --check`
- [ ] 6.2 `npx tsc --noEmit`, `pnpm test`, `pnpm build`
- [ ] 6.3 Manual, with an installed Codex older than the latest release: a new Codex session starts with its prompt and shows no update dialog, and the toast appears
