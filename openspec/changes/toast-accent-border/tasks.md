## 1. The border and its switch

- [x] 1.1 Test (Red): "A toast shows the focus colour by default", "The switch returns the neutral border", "Settings turns the toast border off"
- [x] 1.2 Test (Red), Rust: "Agent control sets the toast border", with the default of an old configuration
- [x] 1.3 Add the key to the configuration, to agent control and to Settings, and use it in the toasts

## 2. Verification

- [x] 2.1 `npx tsc --noEmit`, `npx vitest run`, `cargo clippy`, `cargo test`, `cargo fmt --check`
- [x] 2.2 Screenshot check: one toast with the border on and off, dark and light
