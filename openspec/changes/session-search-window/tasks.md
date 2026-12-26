## 1. Wider session search

- [ ] 1.1 Test (Red): "get_session reads an older session on request", "get_session refuses a bad days_back"
- [ ] 1.2 Add the window functions and wire `get_session` (plan steps 1 and 3)
- [ ] 1.3 Test (Red): "A wider window finds an older session", "days_back never narrows the window", "A window of 0 stays live only"
- [ ] 1.4 Test (Red): "A widened answer is capped and counts sessions without a summary", "A widened empty query keeps the most recent sessions"
- [ ] 1.5 Add `search_sessions_within` with its fields, order, cap and note (plan step 2)
- [ ] 1.6 Test (Red): "An out of range days_back is refused", "The tools take days_back through a call"
- [ ] 1.7 Wire `search_sessions`, both schemas and both tool texts (plan step 3)

## 2. Verification

- [ ] 2.1 `cargo clippy -- -D warnings`, the full Rust suite with `GIT_CONFIG_GLOBAL=/dev/null` and `rtk proxy cargo fmt --check`, through the batch wrapper
- [ ] 2.2 `npx tsc --noEmit`
- [ ] 2.3 `openspec validate session-search-window`
