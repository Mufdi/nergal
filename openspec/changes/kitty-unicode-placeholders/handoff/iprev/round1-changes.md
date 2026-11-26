# iprev round 1: changes applied

1. Regression for probing programs (medium).
   - Recorded as an accepted risk in design.md Risks and proposal.md Impact. Affected cases: direct PNG, `o=z`, file/temp/shm media, a direct placement without `c`/`r`, `a=f`; timg is the likely example.
   - New reply-only switch `NERGAL_KITTY_QUERY=0`, read once like `NERGAL_DISABLE_KITTY`. It covers spec "Nergal answers the kitty graphics query", design D6 and Migration Plan, implementation §5 (`with_switches`, `set_answer_queries`) and §6 (`set_kitty_query_answers`), tasks 3.1, 4.1 and 5.9.
   - New scenario: "The answer can be turned off alone".
   - c/r inference for direct placements is recorded as a rejected alternative in D6, because the gate keeps no per-image state (FRI-613 D2).
2. Unpaired actions never reply (medium).
   - `KittyKeys.quiet` is replaced by `reply_allowed`, which is false by default, false on a mismatch and false when no record is left.
   - Updated: the key-reader requirement and the query requirement (the query must be paired with an equal record), design D2/D6, and implementation §2/§5.
   - New scenarios: "An unpaired query is never answered" and "tmux control mode cannot trigger a reply". Matching Red tests are in 1.1, 3.1 and 4.1.
3. `png_size` uses checked `get(..)` access (implementation §5). New Red cases: the signature alone, the signature plus a partial `IHDR`, and 23 bytes. These are in the spec scenario "Invalid PNG data is dropped" and in task 3.1.
4. Deletes of all images and `trip()`.
   - An `All` delete reaches the emulator, and counts, only when an emulator transmission or placement was emitted since the last emitted `All` (`emulator_touched`). A delete by id keeps the "after one emulator transmission" rule, and the residual is documented in D7.
   - `trip()` keeps a virtual in-flight transfer.
   - New scenarios: "Repeated deletes of all images reach the emulator once" and "A cap reached mid-transfer keeps the virtual image". Tests are in 3.1 and 4.1.
5. Heavy tests.
   - The budget and loop scenarios and tests now use injected small limits: 1 MiB, 4 images, and 100x100 or 256x256 images.
   - One default-limits case ("The default budget holds 256 MiB and 1024 images") is `#[ignore]` and runs in release (tasks 3.1 and 5.2). The same note is in implementation Per-phase risk.
6. The `Rgba8` hash collision (same bytes, different size) is noted as a low risk in design Risks.
7. A Risks line was added: `PtyWriteQueue` is unbounded (pre-existing), and the kitty reply is smaller than its query.

`openspec validate kitty-unicode-placeholders`: valid. The only warnings are 5 "requirement text is very long".
