Linear: FRI-837

## Why

The interface freezes for good when WebKit reaches the kernel limit of memory maps. The Linear panel makes the heap grow the most: each row mounts about ten tooltips, and each tooltip holds about 50 KB.

## Scope

- The rows of the Linear panel share one tooltip.
- The text, the place and the instant opening of the tooltips stay the same.

## Non-goals

- The memory allocator of WebKit is not changed. It retries without end when the kernel refuses a map.
- The ClickUp rows keep their tooltips: that panel is frozen.
- No limit on the growth of the JavaScript heap. It was measured (growth factors of 1.4 and 1.3) and it changed nothing.

## Decisions

- The user asked to fix the freeze right after the diff panel (2026-12-29).
- `vm.max_map_count` stays raised on the user's machine as a safety net. The app cannot set it.

## Capabilities

Modified: `linear-task-panel` (one added requirement).

Ceremony: quick-fix.

## Risk

risk_tier: low — it changes how a hover text is mounted. It touches no data and no action.
