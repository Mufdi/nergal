## 1. Instructions in AGENTS.md

- [x] 1.1 Test (Red): "Rotation is documented in CLAUDE.md", "Rotation procedure cuts an unverifiable-from-old-keys release" (doc check: `AGENTS.md` has `## Release commands` and `### Key rotation` with the old-AppImage trade-off; fails before the move because `AGENTS.md` is missing)
- [x] 1.2 Test (Red): "Unsigned app opens with the OS bypass on each platform", "Tauri updater integrity works without OS-level signing" (doc check: `AGENTS.md` states macOS and Windows bundles are unsigned)
- [x] 1.3 Test (Red): "contributor follows hooks.md reinstall", "IPC debugging finds the sockets", "fresh clone builds a working AppImage" (doc check: `AGENTS.md` keeps the `pnpm tauri build` + `dpkg -i` reinstall row)
- [x] 1.4 `git mv CLAUDE.md AGENTS.md`
- [x] 1.5 New `CLAUDE.md` with `@AGENTS.md` and the Claude Code skills of the repo
- [x] 1.6 `openspec/config.yaml` context names `AGENTS.md`

## 2. Verification

- [x] 2.1 `openspec validate agents-md-instructions`
- [x] 2.2 `git log --follow --oneline AGENTS.md` shows the commits of the old `CLAUDE.md`
- [x] 2.3 A fresh `claude -p` session in the repo answers a question only `AGENTS.md` answers
