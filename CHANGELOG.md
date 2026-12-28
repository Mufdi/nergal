# Changelog

## v0.6.1 — 2026-12-28

### Security

* Fixed AI summaries sending a local file to the model provider when the summarized text contained `@` followed by that file's path. Only setups with AI summaries turned on and Claude Code as the summary command were affected

### Fixed

* Fixed a freeze that used up all the memory when you typed in a long file or note while the cursor was scrolled out of view

## v0.6.0 — 2026-12-22

**Linux is the supported platform; macOS and Windows builds remain experimental.** Those bundles build and pass CI, but they were never validated on a real machine, ship unsigned, and won't receive fixes. Some features below are Linux-only. Development now focuses on Linux, Claude Code and Codex.

### Breaking

* Changed `Ctrl+Shift+F` to find in the terminal (the Files panel moved to `leader Shift+F`), and `Ctrl+Enter` on a sidebar session to open it beside the current one
* Changed right and middle click to reach the terminal program when it uses the mouse, as Claude Code does; `Shift`+right-click or `Shift+F10` opens the context menu
* Changed desktop notifications to fire by default only when an agent waits for you or goes idle; a new setting offers All or None
* Changed file tabs to save by themselves, shortly after each change and when hidden or closed
* Changed toasts: several can show at once, each with its action and a close button always visible; `F6`, `Tab` and `Escape` reach them from the keyboard
* Changed Claude Code sessions to resume their own conversation instead of the latest one in the folder, and to start with its agents view off (Settings › Agents)
* Removed the Enable Kitty keyboard setting; `NERGAL_DISABLE_KITTY_KEYBOARD=1` turns the protocol off

### Added

* Added split panes: open sessions side by side with `Ctrl+click` or `Ctrl+Enter`, move with `Alt+←/→`, and add a plain shell with `Alt+}`; the layout comes back at startup and each agent resumes
* Added `nergal ctl`, a command interface that lets agents and your own shell drive Nergal: sessions, layout, settings, git, files, Linear, Obsidian and more. Agent control is off by default, destructive commands ask first, and every call is logged
* Added a real browser in place of the embedded frame, so pages that refuse to be framed now load, with a profile per workspace
* Added browser tools for agents (read, click, type, screenshot, run JavaScript), off by default and allowed per session, with a visible indicator and a Stop control
* Added find in terminal, `Ctrl+click` on URLs and file paths, triple-click line selection, and clipboard writes from programs
* Added terminal images (kitty, sixel, iTerm2), the kitty keyboard protocol, progress bars, and the missing text styles and cursor shapes
* Added a reading mode (`leader f`) that narrows the terminal or the markdown panel to a centered column
* Added live session status reported by Claude Code, and background agents, subagents, cache hits and response effort to the Activities drawer and status bar
* Added fuller Codex support: sessions resume their own thread, with context usage, rate limits, plan steps, AI summaries and a toast for new releases
* Added a dialog that installs or updates the Claude Code and Codex hooks when they are missing, only after you confirm
* Added a Branches view to the git panel that lists local session branches with unpushed work, and `M` to merge a pull request
* Added Linear issues as right-panel tabs (`T`), issue notes from your Obsidian vault (`V`), and a state filter with foldable groups
* Added keyboard hints across the sidebar and panels, and `Ctrl+{` to focus the right panel

### Changed

* Changed Codex to launch without its update dialog, which held the session and its first prompt
* Changed the cross-session panel to one conversation per pair of sessions; threads close after an hour of silence instead of after a message limit
* Changed deleting a worktree session to also delete its branch when every commit is already on a remote or merged
* Changed terminal colors to follow the active theme
* Changed Linear states to follow your workflow's own order
* Changed Undo toasts to stay until the session or workspace is destroyed or restored
* Updated the dependencies, including Tauri 2.12 and a SQLite version with a security fix
* Hardened the optional MCP server: on Linux, each call is tied to the session whose process made it

### Fixed

* Fixed file tab edits being lost when switching tab, panel or session before saving
* Fixed `Ctrl+Enter` not reaching Claude Code as send-now, and `leader .` failing while `Ctrl` was held
* Fixed freezes on push, commit, ship and closing a quake terminal tab
* Fixed approving or rejecting a plan failing silently when the decision could not be delivered
* Fixed long launch prompts going through the typed command line, and multi-line pastes sending stray markers
* Fixed terminal programs getting wrong colors, a zero pixel size and no focus events, and missing Nerd Font icons
* Fixed a scrolled terminal sliding while new output arrived
* Fixed PR status reading "no pull request" when `gh` failed, and the CI badge never showing results
* Fixed external links opening inside the app instead of the system browser
* Fixed menus not closing with `Esc` or losing the keyboard focus, and unreadable autocomplete popups in the editor
* Fixed a session reopened during its undo window being destroyed anyway
* Fixed deleting a worktree session failing on files owned by root (for example from Docker)
* Fixed sessions inheriting the identity of the Claude Code shell Nergal was started from

## v0.5.0 — 2026-10-04

**macOS and Windows builds are experimental and won't be updated.** This release attaches macOS (Apple Silicon, `.dmg`) and Windows (`.msi` / `-setup.exe`) bundles for the first time. They build and pass CI, but they were never validated on a real machine, ship unsigned (Gatekeeper / SmartScreen will warn), and won't receive fixes: Nergal's development stays focused on Linux and Claude Code.

### Breaking

* Changed the keyboard model to a leader key: `Ctrl+Space` (rebindable) opens a which-key overlay that lists every continuation, and most app shortcuts moved behind it. `leader .` forwards the next keystroke straight to the agent, so any combo Nergal shadows (for example Claude Code's `Ctrl+Enter` send-now) stays reachable. A new `keyboard_ownership` setting lets the agent keep its native bindings while the terminal has focus

### Added

* Added per-workspace default pinned notes: pick Obsidian notes once and every new session in that workspace starts with them pinned, shown with a pin badge in the sidebar
* Added a vault-note chip picker with workspace-scoped search for pinning notes
* Added keyboard navigation across Settings: `Alt+←/→` between the menu and the form, `↑/↓` through sections, collapsible categories with search, and scroll that follows the cursor
* Added a redesigned cross-session panel: a two-sided chat with a color per sender and delivered/seen states
* Added background tasks and scheduled crons to the Activities drawer
* Added four read-only tools to the `nergal` MCP server (list and read ClickUp/Linear tasks, a session's PR status, its git status), and exposed each session's bound task or issue and pinned notes in the session directory
* Added a per-workspace plans directory override
* Added a native provider-status popover for Claude and OpenAI incidents instead of opening an external browser
* Added the real Bash command to Activities entries, instead of just "Bash"
* Added auto-loading of images in Linear issue descriptions
* Added a confirmation before a `nergal://` deep link spawns an agent session

### Changed

* Changed the `nergal` MCP server to say plainly that it only works in sessions launched by Nergal, instead of reporting itself as down when Claude Code runs in a plain terminal
* Changed status popovers to be mutually exclusive and to close when another surface takes over

### Fixed

* Fixed the app freezing after many hours of use with several active sessions: terminal output now reaches each terminal over its own channel instead of an app-wide event
* Fixed the Tasks panel staying empty on newer Claude models (Opus 5, Sonnet 5, Fable), where Claude Code stopped offering its todo tools by default
* Fixed `Alt+F4` not closing the window when the interface was frozen
* Fixed relaunching Nergal while it was already open silently turning off the Claude Code hooks (plan review, ask-user, activity)
* Fixed zombie processes piling up from desktop notifications and other background commands
* Fixed deleting a session or workspace silently leaving its worktree on disk when it contained files owned by another user (for example from Docker); Nergal now shows the path and how to remove it
* Fixed pending deletions being lost when Nergal closed during the undo window
* Fixed deleting a workspace leaving its session branches behind
* Fixed slow memory growth from event listeners that outlived their panels and caches without a size limit
* Fixed focus not returning to the terminal prompt after closing modals, popovers, the status mini-panels, or a send-as-prompt from a task or issue detail
* Fixed confirm dialogs highlighting Cancel while Enter confirmed
* Fixed the leader key not closing an open popover or status panel first
* Fixed the first open of a ClickUp task from the panel not focusing the detail
* Fixed keyboard focus getting trapped in the ClickUp/Linear panel after switching sessions
* Fixed binding a task or issue from the panel sending only the current prompt, and a closed-out task or issue staying pinned
* Fixed the plan panel reopening when switching sessions
* Fixed Claude Code tasks not being marked done, and added force-delete and delete-all for leftover tasks
* Fixed an idle session not picking up incoming cross-session messages, and the unread icon persisting while the thread was open
* Fixed Linear issues not syncing when no team was selected, and the Linear list in the MCP server coming back empty
* Fixed not being able to set a Linear issue to "Duplicate"
* Fixed the status bar collapsing the model name across rows and truncating the wrong element
* Fixed keyboard scroll in the ports popover, the scratchpad covering the shortcuts popover, and the "Provider status: Claude" palette entry doing nothing
* Fixed library styles being blocked after adding a Content-Security-Policy to the main window
* Fixed missing tooltips on long task/issue names and on the delete-all-tasks button, and a stale merge icon in the top bar
* Fixed Obsidian finder search inside subdirectories, file-picker names overflowing, and pinned-note and session-close toasts missing from the notification history
* Fixed an unreadable config being silently replaced with defaults; it's now backed up first
* Improved robustness under the hood: database migrations apply transactionally, session data is cleaned up on delete, PTY children are reaped, concurrent squash-merges no longer collide, and the database lock is never held during git, network or file I/O

## v0.4.1 — 2026-06-25

* Added a "done" badge and a "Mark undone" toggle to the ClickUp task view
* Added an ancestor breadcrumb to the ClickUp and Linear task views when viewing a subtask or sub-issue, with deep chains collapsing into a tooltip
* Added keyboard navigation and a download control to ClickUp attachments
* Added an "Open About" button to the launch update notification that jumps straight to the About section
* Fixed the Claude Code status bar staying blank after updating from an older install
* Fixed Claude Code failing to launch Nergal's MCP server after updating from an older install
* Fixed tab cycling (`Ctrl+Tab`) and close (`Ctrl+W`) shortcuts being swallowed elsewhere while the in-app browser was open
* Improved durability of saved settings and agent configs — they're now written atomically, so an interrupted save can no longer corrupt them

## v0.4.0 — 2026-06-23

* Added a Linear issue panel: your issues grouped by state, project, assignee, or cycle, with faithful Linear status glyphs and Linear's own ordering, an "assigned to me" filter, and background polling
* Added multi-workspace Linear support — connect several workspaces, each with its own API key
* Added Linear issue → agent actions: send an issue to the agent as a prompt, or spawn a worktree session seeded with it
* Added binding/pinning a Linear issue as session context that's injected at spawn and resume
* Added Linear write-back: change an issue's state, assignee, or cycle, post comments, and close issues out, with a Linear issue activity feed in the detail
* Added one-click status changes from the ClickUp and Linear panel rows, with an optimistic update that reconciles against the background mirror
* Added a "sync now" button to the ClickUp and Linear panel headers that forces an immediate refresh instead of waiting for the next poll
* Added a session directory over an optional, off-by-default MCP server: an agent can see and query your other live Nergal sessions across workspaces (mode, recently touched files, last message)
* Added cross-session messaging: agents send and read messages to one another through Nergal, and delivery wakes the target session's terminal
* Added agent-spawned worktree sessions: an agent requests one and a human approves it at an un-bypassable GUI gate before it spawns; Nergal registers itself into Codex and OpenCode for you
* Added drag-to-reorder for workspaces in the sidebar: toggle reorder mode next to the "+" button, then drag the handle to reposition; the order persists
* Added a user-remappable keymap editor in Settings, with live capture and collision detection
* Added a diagnostics report (copyable from Settings) and a status-bar notification center that keeps a history of past toasts
* Added localhost port management in the ports popover: inspect the process owning a listening port, free it (keyboard-navigable, stops a Docker container too) with the real binary shown for Chromium/Electron apps, and Docker Compose projects started in a session are stopped when you close Nergal
* Added a richer Activity drawer — per-tool duration and status, tool-call chain grouping, header stats, clickable touched files, clear-completed, filters, and full keyboard navigation
* Added a configurable default view for the ClickUp and Linear panels (which grouping each panel opens on)
* Changed the project's internal name from its original `cluihud` code-name to `nergal` everywhere (binary, hook subcommands, config directory, environment variables, IPC paths, deep-link scheme, MCP server). A one-time, non-destructive startup migration moves existing config, database, Claude Code hook entries, the activity sentinel, and stored ClickUp/Linear keyring tokens to the new names, so upgrading installs carry over without losing anything
* Changed "Open in Obsidian" to the bare key `o` while the Obsidian note panel is focused, freeing `Ctrl+Shift+V` for the terminal's own paste
* Changed plan and spec review to bare-letter verbs while engaged — `A` approve, `R` revise, `C` comment, `X` clear annotations
* Changed the status-bar incident chip to open OpenAI's status page in an external browser (its page can't be embedded in-app), while Claude's still opens in the in-app browser panel
* Fixed the status bar deforming as activity text and rate-limit numbers changed — columns now hold stable widths, the center cluster stays centered, and the Claude/OpenAI incident badges no longer clip vertically
* Fixed Codex sessions not reporting model, effort, and token usage in the status bar — these now come from the real rollout file, matched to the session by working directory
* Fixed Codex permission presets sending a removed flag (`--full-auto`); "accept edits" now maps to the real Codex 0.139.0 flags
* Fixed OpenCode failing to start on a circular theme-color reference
* Fixed the terminal not copying a plain text selection made over a full-screen TUI, and softened the selection highlight color
* Fixed the theme picker not marking a custom theme as the active one
* Fixed the Obsidian file picker showing inner note content instead of the file name
* Fixed two dead shortcuts/actions: "Open log file" in Settings and the cycle-layout shortcut (`Ctrl+Shift+I`)
* Fixed global shortcuts firing while an external browser window held focus
* Fixed pinned-note and session-tab tooltips not appearing instantly
* Fixed binding a task/issue — and spawning a worktree from its detail — not closing the detail modal
* Fixed Linear cycle grouping repeating "No cycle" and ordering cycles incorrectly
* Fixed the ClickUp task tab losing keyboard navigation when returning to it
* Fixed the delete button appearing on the main (non-worktree) session
* Fixed the AskUserQuestion attention tint never clearing after the question resolved
* Fixed a new workspace's Settings forms pre-filling with another workspace's data
* Fixed the per-workspace OpenSpec custom path not clearing when emptied
* Fixed the session-number hint (`Alt+N`) showing past 9
* Fixed `Ctrl+Shift+R` (revise plan / resolve conflict / apply PR annotations) not always firing as a global shortcut

## v0.3.0 — 2026-06-13

* Added ClickUp integration: a panel listing your tasks by project, "assigned to me", and due date — with status/priority icons and a subtask tree — plus desktop notifications when a task is assigned to you, and a task detail you can also open as its own tab (`T`)
* Added ClickUp task actions: send a task to the agent as a prompt, spawn a worktree session from it, pin or bind it as session context, and write back status changes, comments, checklist toggles, due dates and assignee removals
* Added a quake shell (`Ctrl+}`): a drop-down terminal overlay with per-session shells, environment shells seeded by per-workspace suggestions, and a working directory remembered per shell
* Added per-session launch options: choose the agent, permission preset, startup command and environment shells when creating a session
* Added a provider status indicator in the status bar that surfaces active Claude/OpenAI incidents and links to the status page
* Added a per-workspace, configurable OpenSpec specs path that live-refreshes when changes land on disk
* Added an "update available" toast on launch when a newer release is published, and an "Open log file" action in Settings › About for diagnostics
* Changed loading indicators app-wide: a slim progress bar for panels and pulsing dots for inline actions, replacing the old spinners
* Fixed the browser panel turning the whole app gray when its web content crashed; the view now recovers automatically
* Fixed processes started in a session's shells outliving the session — they're now stopped when you close the session or quit Nergal
* Fixed the status bar and Git panel showing the previous branch after the agent created or switched branches
* Fixed clearing or deleting tasks not sticking; the change now persists across reloads instead of reappearing
* Fixed the Obsidian search having Enter and Ctrl+Enter reversed, and results showing inner content instead of the file name
* Fixed `Ctrl+Shift+R` not sending a plan to review when the plan was shown as a panel rather than a tab
* Fixed losing keyboard focus after picking an environment-shell suggestion when creating a session
* Fixed the status chip not re-opening the browser panel after the right panel had been hidden
* Fixed OpenCode failing to start with a theme color error
* Fixed the Claude status badge lingering long after the incident had cleared
* Improved tooltips: every action button now shows its tooltip instantly and with a consistent style

## v0.2.0 — 2026-06-05

* Added Obsidian vault integration, configured per workspace: quick capture into an inbox note, a per-session session log, and automatic MOC notes with backlinks when a session ends
* Added vault search: a global search modal plus an `@@` mention picker in the terminal and scratchpad for referencing vault notes mid-prompt
* Added vault note pinning: pinned notes persist as tabs, reload when the note changes on disk, and their content is injected as agent context at spawn/resume
* Added an Obsidian note reading panel with wikilink rendering and a vault note finder (Ctrl+Shift+Q)
* Added `nergal://` deep links to open files or spawn sessions straight from Obsidian, including when Nergal isn't running yet
* Added Obsidian templates to the command palette: any note in the templates folder can be sent to the prompt, keyboard-navigable
* Added non-git workspaces: any directory works — sessions share it without worktrees, the sidebar shows a badge, and the Git panel offers "Init git" to convert
* Added branch rename from the Git panel header, the status bar, or Ctrl+Alt+R; local-only, so the remote branch and open PRs keep their name
* Added Ctrl+Enter fullscreen terminal; a second press restores the previous layout
* Added a 5-second undo window when deleting a session or workspace; nothing is destroyed until it expires
* Added rename and delete actions to the collapsed sidebar's session dots
* Added per-task delete in the tasks island (hover or `d`), plus Ctrl+Alt+X to clear all completed tasks
* Added a system-tools health check in About with a suggested install command; the `.deb`/`.rpm` now declare `xdg-utils` as a dependency
* Added Ioskeley Mono Term as a terminal font option
* Fixed "Reveal in file manager" after downloading an update doing nothing; the file manager now opens with the file highlighted
* Fixed update downloads restarting when revisiting About; an already-downloaded `.deb` is detected and offered instead
* Fixed pressing `d` to drop a stash opening the delete-session modal instead
* Fixed the expand button in the Git panel doing nothing while the Conflicts view was active
* Fixed the Ship modal showing only its action buttons, with no file list or title/body fields
* Fixed the right panel re-opening on session switch after being explicitly hidden when a plan review was pending
* Fixed focus after switching session tabs landing on restored panels or open editors instead of the terminal prompt
* Fixed Obsidian settings paths failing on wrong capitalization; paths now resolve against the on-disk spelling
* Fixed Obsidian templates not appearing in the command palette unless filenames started with `template-`
* Fixed branch renames not persisting: the new name now survives refreshes and is used by Ship and cleanup
* Fixed deleted sessions leaving stale entries in `git worktree list`
* Fixed the terminal canvas remaining visible after soft-closing the last session tab
* Fixed a nested-button warning in the sidebar session rows
* Improved the scratchpad with the same focused accent border the docked panels use

## v0.1.4 — 2026-05-24

* Added per-agent gating for the Plan view; it's now hidden on agents that don't persist plans to disk (OpenCode, Codex, Pi), and switching to Plan on those sessions auto-redirects to Files
* Fixed the Plans panel showing empty when Claude Code's `plansDirectory` setting pointed outside `.claude/plans/`; the watcher and reader now honour `~/.claude/settings.json`, `<cwd>/.claude/settings.json`, and `<cwd>/.claude/settings.local.json` (in that precedence) so any standard CC location works
* Fixed clicks on Claude Code's interactive TUI menus (model picker, AskUserQuestion choices) being silently dropped; the terminal panel now forwards primary mouse events to the agent, and Shift+click still falls through to text selection so copying over an interactive UI keeps working
* Fixed `Ctrl+Shift+B` orphaning focus when the right panel collapsed and not capturing focus when it expanded; both directions now route focus deterministically (collapse → terminal, expand → panel)
* Fixed `Ctrl+ñ` blurring the terminal when it was already focused instead of acting as a hard-focus; pressing it from any zone now reliably moves focus into the active terminal
* Fixed the Cleanup session / Finish merge buttons in the Git panel getting pushed against the banner edge when the description grew — both banners now use proper flex sizing so the action keeps breathing room
* Removed the legacy `plansDirectory` field from nergal's own Settings; only the agent's `plansDirectory` matters, and existing `config.json` files keep the field silently ignored

## v0.1.3 — 2026-05-20

* Added per-agent theme sync: switching themes in Settings now propagates the active palette to pi (live, via its custom-theme hot-reload), OpenCode (next-launch, via `~/.config/opencode/themes/nergal-active.json` + best-effort live API), and Codex (syntax-only, via `~/.codex/config.toml` `tui.theme`)
* Added Settings → About section (Alt+7) with the running version, install source (.deb / AppImage / dev), a single "Update" button that mutates through `Checking → Up to date | Available → Downloading → Downloaded`, and an inline "What's new in v0.1.x" changelog fetched from the current release on GitHub
* Added .deb update flow: when an update is available the new package downloads to `~/Downloads/` (respecting `xdg-user-dir DOWNLOAD`) and offers "Reveal in file manager" — nergal never prompts for `sudo`; the user runs their own package manager
* Added an amber warning banner in About when running a dev build, so the check still works for testing but the install action is suppressed
* Fixed the "Open on GitHub" icon next to each PR (PR viewer + PRs chip) doing nothing — the Tauri webview silently drops `<a target="_blank">` for security; both call sites now use `@tauri-apps/plugin-shell::open` so the click reliably opens the browser
* Fixed the right panel forgetting its collapsed/expanded state when switching sessions; per-session memory now restores whichever pane state the user left behind
* Fixed the global file picker (Ctrl+Shift+K) only filtering visible tree entries; it now does a recursive backend search (skips `.git`/`node_modules`/`target`/`dist`, caps at 500 results) so any file in the project is one keystroke away
* Fixed the Tasks panel never showing tasks that existed before the session became active — it now hydrates from SQLite on first activation instead of waiting for the next live event
* Fixed Ctrl+B re-opening the new-session modal when toggling the sidebar; the dialog-trigger tracking now survives the sidebar's unmount cycle
* Fixed the Tasks panel getting pushed off-screen with many sessions open (`min-h-0` on the flex column) and added a tooltip on truncated task names so the full subject is one hover away
* Fixed `Ctrl+Shift+E` failing to open files with relative paths on agents whose binaries don't inherit cwd — editor commands now run with the session's working directory
* Fixed the agent-attention pulse using a hardcoded orange; the animation now follows the theme's primary color and the session tab gets the same treatment
* Changed the sidebar focus model to three distinct visual states (active row, keyboard cursor, mouse hover) with `:focus-within`-scoped rules so a focus indicator no longer leaks to the terminal panel
* Changed the Settings theme picker to defer creating a "Custom" variant until the first real edit (lazy fork) so opening and closing the editor with no changes no longer pollutes the picker
* Changed the status bar to display 24-hour time everywhere and clamps the localhost-ports chip stack to `max-w-[16rem] overflow-x-auto` so a busy machine doesn't shove the rest of the status bar off-screen
* Removed the unused "Show completed" toggle from the sidebar header — sessions never reach the `completed` status today, so the toggle was dead code

## v0.1.2 — 2026-05-11

* Fixed Shift+Enter sending the same `\r` as Enter — bypasses the wezterm encoder and writes a literal LF so multi-line input lands in CC's TUI without relying on the Kitty keyboard protocol opt-in
* Fixed terminal selection staying pinned to the same viewport row on scroll; now follows the underlying text in both the primary screen (via scrollOffset delta) and alt screen (via row content match), and reappears when off-screen content scrolls back into view
* Fixed scratchpad selection rendering as near-white-on-white because CodeMirror's higher-specificity focused rule was winning; themed orange now survives focus with `color: inherit` so text stays readable
* Fixed the right panel leaving a gap below file content — CodeMirror is now pinned to `height: 100%` and the AnnotationsDrawer empty placeholder no longer reserves 28 px
* Fixed `Ctrl+N` getting silently dropped when fired before the workspace list resolved; the effect now replays once workspaces arrive
* Fixed the sidebar focus indicator staying behind after selecting / renaming / creating a session — the accent border now follows the cursor into the terminal panel
* Added double-click on a terminal word to select it and auto-copy
* Added sidebar shortcuts: hover a row (mouse or keyboard nav) and press `d` to delete or `r` to rename — works regardless of which zone has focus
* Changed AskUserQuestion flow: the blocking modal is hidden and CC's TUI handles the question prompt natively in the terminal; the session tab blinks twice in the theme's primary color and stays tinted until you answer

## v0.1.1 — 2026-05-10

* Fixed agent picker silently auto-resolving to Claude Code on the installed `.deb` because Linux desktop launchers hand the binary a minimal `PATH` (no `nvm`, no `~/.opencode/bin`); runtime now augments `PATH` from an interactive `$SHELL` before adapter detection
* Fixed AskUser modal being dismissible without answering, which hung the agent process on its FIFO read; dialog is now non-dismissible until Send
* Fixed AskUser feedback never reaching Claude — was packed as `_feedback` answer key, now flows through `hookSpecificOutput.additionalContext`
* Fixed dialog content stretching vertically beyond its content in AgentPicker / AskUser / Commit (`grid` → `flex flex-col` in the base DialogContent)
* Fixed SweetAlert2 confirm dialogs causing a vertical void below the status bar (`heightAuto: false`)
* Fixed background panel listeners (`FilesChip`, `PrViewer`, `DiffView`) hijacking Space/Enter/arrows while a modal was open
* Added arrow-key navigation across AskUser and Ship modals — auto-focus on first focusable, wraparound, and field-to-field walk
* Added Workspace close button on hover with swal confirm
* Changed `Ctrl+V` to smart paste — text in clipboard goes through bracketed paste, empty/image clipboard forwards `\x16` for Claude Code's native image paste; `Ctrl+Shift+V` kept as alias
* Removed standalone Commit modal and `Ctrl+Shift+C` flow; commit now lives entirely in Ship (`Ctrl+Shift+Y`)

## v0.1.0 — 2026-05-09

* First public preview

[0.1.3]: https://github.com/Mufdi/nergal/releases/tag/v0.1.3
[0.1.2]: https://github.com/Mufdi/nergal/releases/tag/v0.1.2
[0.1.1]: https://github.com/Mufdi/nergal/releases/tag/v0.1.1
[0.1.0]: https://github.com/Mufdi/nergal/releases/tag/v0.1.0
