## 1. One tooltip for all rows

- [x] 1.1 Test (Red): "Thirty rows cost as many tooltips as one row", "The tooltip follows the pointer across a row", "A press closes the row tooltip"
- [x] 1.2 Add the shared tooltip and use it in the issue rows, the vault rows and the state picker
- [x] 1.3 Add the rule for long lists to `docs/patterns.md` §6

## 2. Verification

- [x] 2.1 `npx tsc --noEmit` and `npx vitest run`
- [x] 2.2 Measure memory and maps in the sandbox, before and after
- [ ] 2.3 The user works a full day without a freeze and the sampler shows no approach to the limit
