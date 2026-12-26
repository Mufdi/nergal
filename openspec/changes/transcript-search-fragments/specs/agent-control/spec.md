## MODIFIED Requirements

### Requirement: Global search and transcript read

The registry SHALL hold `search.global` and `session.transcript`. `search.global` SHALL take `{text, scopes?, case_sensitive?, titles_only?, max_results?, active_workspace_id?, vault_subdir?, days_back?, all_projects?}`, SHALL reject a `vault_subdir` that is absolute, starts with `~`, or has a `..` component with `invalid_args`, SHALL keep the canonical scoped directory inside the vault root, SHALL drop an OpenSpec scope directory that lies inside a protected root, and SHALL use the search engine and scope resolution of the global search command for every scope except transcripts, with `scopes` defaulting to `[{"kind":"all"}]` and `max_results` limited to 1 to 200. It SHALL be read-only. `session.transcript` SHALL take `{session_id, tail?}` where `session_id` is the Nergal session id (as `session.list` reports it) and SHALL be resolved to the agent's conversation id through the session record; a session whose agent is not Claude Code SHALL fail with `not_applicable`, and one with no recorded conversation id with `no_transcript`. It SHALL read the JSONL transcript the same way the transcript viewer does (entries typed `assistant`, `user` or `human`), SHALL return the last `tail` entries (default 50, at most 500) with each entry's content cut to 8000 characters, and SHALL be read-only. A `session_id` with a path separator SHALL fail with `invalid_args` and SHALL read nothing.

#### Scenario: Vault subdirectory outside the vault

- **WHEN** an agent runs `search.global text=a vault_subdir=/etc/ssh` or `vault_subdir=../x`
- **THEN** the error reason SHALL be `invalid_args` and no file outside the vault SHALL be read

#### Scenario: Transcript by Nergal id

- **GIVEN** session `N1` has `agent_internal_session_id` `C1` and a transcript file named after `C1`
- **WHEN** an agent runs `session.transcript session_id=N1`
- **THEN** the result SHALL hold the entries of that file, including those typed `user`

#### Scenario: Transcript of a Codex session

- **GIVEN** session `N2` runs Codex
- **WHEN** an agent runs `session.transcript session_id=N2`
- **THEN** the error reason SHALL be `not_applicable`

#### Scenario: Search the workspace files

- **GIVEN** a workspace `W` with a file `README.md` that holds the word `deploy`
- **WHEN** an agent runs `search.global text=deploy scopes='[{"kind":"workspaceFiles","workspaceId":"W"}]'`
- **THEN** the result SHALL hold a hit for `README.md`

#### Scenario: Search is capped

- **WHEN** an agent runs `search.global text=a max_results=500`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Transcript tail

- **GIVEN** a transcript with 120 entries
- **WHEN** an agent runs `session.transcript session_id=abc tail=10`
- **THEN** the result SHALL hold the last 10 entries in order

#### Scenario: Transcript id with a separator

- **WHEN** an agent runs `session.transcript session_id=../x`
- **THEN** the error reason SHALL be `invalid_args` and no file SHALL be opened

## ADDED Requirements

### Requirement: Transcript search returns short fragments

Transcript text SHALL reach the caller only when `scopes` names `sessionTranscripts`, and only inside `transcripts`. The scope `all` SHALL return no transcript text. The search SHALL read the Claude Code conversations of the transcripts folder, without subagent files and archived workspaces. It SHALL include the caller's own conversation.

In every scenario about transcripts, "searches" means `search.global` with `scopes` `[{"kind":"sessionTranscripts"}]`. Each JSON line is one line of a conversation in the caller's project and inside the window. Every line also holds a `uuid`, a `timestamp` and a `cwd`.

White space in the query SHALL be collapsed like the white space of a message. Characters that render as nothing (controls, bidirectional and zero-width characters, but not line breaks or tabs) SHALL be removed from the query and from each message before anything else reads them.

The unit of a match is the message. A message is the user text of one record, the assistant text of one record, or one command. The `text` blocks that the allow list keeps are joined with a space. A message SHALL give at most one result, however often it holds the query.

The answer SHALL be `{"hits": [...], "transcripts": {"results": [...], "total", "searched", "eligible", "truncated", "window_days", "note"}}`. `hits` holds the other scopes. `note` is present only when the window is 0. Each result SHALL be `{"session_id", "name", "transcript_id", "project", "date", "role", "fragment", "withheld"}`. `session_id` and `name` are null when Nergal no longer links the conversation to a session. `project` is a folder name. `role` is `user`, `assistant` or `command`.

Results SHALL be ordered by `date`, newest first, with at most 3 per conversation. There SHALL be at most `max_results` of them: 20 by default, and a value above 50 SHALL count as 50 for this scope. `total` counts every message that gives a result, also those beyond these limits. Two records with the same `uuid` SHALL count once. With `titles_only` true, the transcript scope SHALL read nothing and return empty `results` with counts 0.

A fragment SHALL be one line of at most 240 characters around the match. It SHALL start and end at a space or at an end of the message, so no word is ever cut. A word is the text between two spaces. When the words that hold a match are together longer than 240 characters, that match SHALL give no result and SHALL NOT count.

#### Scenario: A transcript match is a short fragment

- **GIVEN** the default transcripts folder, a session `N1` named `alpha` linked to conversation `C1`, and in `C1` one assistant message of 1,000 characters with `deploy` in the middle
- **WHEN** an agent searches for `deploy`, and then runs `search.global text=deploy` without `scopes`
- **THEN** the first answer holds one result with `session_id` `N1`, `name` `alpha`, `role` `assistant`, `withheld` false and a `fragment` of at most 240 characters that holds `deploy` and whole words only
- **AND** the second answer holds no `transcripts`

#### Scenario: Fragments come newest first and capped

- **GIVEN** conversation `C1` with 5 messages that hold `deploy`, and conversation `C2` with one newer such message
- **WHEN** an agent searches for `deploy`, then with `max_results` 2
- **THEN** the first answer holds the `C2` result and then the 3 newest of `C1`, with `total` 6
- **AND** the second holds the 2 newest, with `total` 6

#### Scenario: A message counts once

- **GIVEN** one assistant message made of `deploy first`, 600 characters of other words, and `deploy second`
- **WHEN** an agent searches for `deploy`
- **THEN** `total` is 1, and the only fragment holds `deploy first` and not `second`

#### Scenario: A match in a very long word gives no result

- **GIVEN** the message `deploy now` followed by a space and one word made of `zeta` and 60 times `-long`
- **WHEN** an agent searches for `zeta`, and then for `deploy`
- **THEN** the first answer has empty `results` and `total` 0
- **AND** the second holds the fragment `deploy now` with `withheld` false
- **AND** the command text of `search.global` holds `A match inside a word longer than 240 characters gives no result.`

#### Scenario: The limits of the arguments

- **GIVEN** 60 conversations with one message each that holds `deploy`
- **WHEN** an agent searches for `deploy` with `max_results` 200, and then with `titles_only` true
- **THEN** the first answer holds 50 results and `total` 60
- **AND** the second holds empty `results`, `total` 0 and `searched` 0

#### Scenario: A copied message counts once

- **GIVEN** conversations `C1` and `C2` that both hold the same line with `uuid` `u-1` and the text `deploy`
- **WHEN** an agent searches for `deploy`
- **THEN** `total` is 1

#### Scenario: The caller's own conversation is searched

- **GIVEN** a caller session linked to conversation `C1`, which holds `deploy`
- **WHEN** it searches for `deploy`
- **THEN** `results` holds the fragment of `C1`

### Requirement: Transcript text comes from an allow list

A transcript search SHALL build matches and fragments only from the three entries below. The credential filters SHALL NOT be the only defence. Everything else SHALL be left out by construction, including every unknown record type and block type. A match that exists only in a left-out part SHALL give no result and SHALL NOT count.

- **`user`:** a string content, or the `text` blocks, of a `user` record. The record has no `toolUseResult` field, whatever its value. None of `isMeta`, `isSidechain`, `isCompactSummary` and `isVisibleInTranscriptOnly` is `true`. Its `origin.kind`, when present, is `human`. Its `promptSource` is not `system`.
- **`assistant`:** the `text` blocks of an `assistant` record. None of `isMeta`, `isSidechain` and `isApiErrorMessage` is `true`.
- **`command`:** the `command` string of a `Bash` tool use in such an `assistant` record. A command that holds `search.global` SHALL be left out, so a search does not find its own query. No other tool input and no output is read.

A marker that is absent or `false` SHALL exclude nothing.

These rules SHALL apply to each `text` block on its own, before the join. A string content counts as one block. `system-reminder` and `pasted_content` sections SHALL be removed. Their opening and closing tags may carry attributes. A section ends at the closing tag with the same attributes, or at the end of the block. A block that then starts with a `<name` tag SHALL be left out, and the other blocks stay.

#### Scenario: Typed user text and assistant text are searched

- **GIVEN** the lines `{"type":"user","origin":{"kind":"human"},"promptSource":"typed","message":{"role":"user","content":"ship zeta-user today"}}` and `{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"ran zeta-reply"}]}}`
- **WHEN** an agent searches for `zeta-user`, and then for `zeta-reply`
- **THEN** each answer holds one result, with `role` `user` and then `assistant`

#### Scenario: A marker set to false excludes nothing

- **GIVEN** the lines `{"type":"user","isSidechain":false,"isMeta":false,"message":{"content":"zeta-user"}}` and `{"type":"assistant","isSidechain":false,"isApiErrorMessage":false,"message":{"content":[{"type":"text","text":"zeta-reply"}]}}`
- **WHEN** an agent searches for `zeta`
- **THEN** `total` is 2, with one result of `role` `user` and one of `role` `assistant`

#### Scenario: A command that the agent ran is found

- **GIVEN** the line `{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ufw allow 22","description":"zeta-desc"}}]}}`
- **WHEN** an agent searches for `ufw allow`, and then for `zeta-desc`
- **THEN** the first answer holds one result with `ufw allow 22` and `role` `command`
- **AND** the second holds none

#### Scenario: A search does not find its own command

- **GIVEN** an assistant `Bash` tool use whose command is `nergal ctl search.global text=zeta-own`
- **WHEN** an agent searches for `zeta-own`
- **THEN** `results` is empty

#### Scenario: A tool result inside a user record gives no result

- **GIVEN** the line `{"type":"user","toolUseResult":{"stdout":"zeta-result"},"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"zeta-result"}]}]}}`
- **AND** the line `{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t2","content":"zeta-nested"},{"type":"text","text":"omega typed"}]}}`
- **WHEN** an agent searches for `zeta-result`, `zeta-nested` and `omega`
- **THEN** the first two answers hold no result
- **AND** the third holds the fragment `omega typed`

#### Scenario: A file tool input gives no result

- **GIVEN** the line `{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Write","input":{"file_path":"notes.txt","content":"zeta-input"}}]}}`
- **WHEN** an agent searches the transcript scope for `zeta-input`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Thinking gives no result

- **GIVEN** the line `{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"zeta-think"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta-think`
- **THEN** `results` is empty and `total` is 0

#### Scenario: An attachment gives no result

- **GIVEN** the line `{"type":"attachment","attachment":{"type":"file","content":"zeta-attach"}}`
- **WHEN** an agent searches the transcript scope for `zeta-attach`
- **THEN** `results` is empty and `total` is 0

#### Scenario: System and hook content gives no result

- **GIVEN** the lines `{"type":"system","content":"zeta-system"}` and `{"type":"attachment","attachment":{"type":"hook_success","content":"zeta-hook"}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Marked user records give no result

- **GIVEN** the lines `{"type":"user","isMeta":true,"message":{"content":"zeta-meta"}}`, `{"type":"user","isSidechain":true,"message":{"content":"zeta-side"}}`, `{"type":"user","isCompactSummary":true,"message":{"content":"zeta-compact"}}` and `{"type":"user","isVisibleInTranscriptOnly":true,"message":{"content":"zeta-only"}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Marked assistant records give no result

- **GIVEN** the lines `{"type":"assistant","isMeta":true,"message":{"content":[{"type":"text","text":"zeta-meta"}]}}`, `{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"zeta-side"}]}}` and `{"type":"assistant","isApiErrorMessage":true,"message":{"content":[{"type":"text","text":"zeta-error"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Injected text in a user record gives no result

- **GIVEN** the lines `{"type":"user","origin":{"kind":"task-notification"},"message":{"content":"zeta-task"}}`, `{"type":"user","promptSource":"system","message":{"content":"zeta-peer"}}` and `{"type":"user","message":{"content":"<bash-stdout>zeta-stdout</bash-stdout>"}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Sections with an id are removed and the typed words stay

- **GIVEN** a user text made of `omega before `, then `<pasted_content id="a1">`, `zeta-paste`, `</pasted_content id="zz">`, `zeta-still`, `</pasted_content id="a1">`, then ` omega after <system-reminder id="b2">zeta-reminder</system-reminder id="b2">`
- **WHEN** an agent searches for `zeta`, and then for `omega`
- **THEN** the first answer holds no result
- **AND** the second holds one fragment with `omega before` and `omega after` and no `zeta`

#### Scenario: A tagged block leaves the typed block in

- **GIVEN** two user records, each with the `text` blocks `<ide_opened_file>zeta-ide</ide_opened_file>` and `omega typed`, the first record in this order and the second in the reverse order
- **WHEN** an agent searches for `zeta`, and then for `omega`
- **THEN** the first answer holds no result
- **AND** the second has `total` 2, and both fragments are `omega typed`

#### Scenario: An unknown block type gives no result

- **GIVEN** the line `{"type":"assistant","message":{"content":[{"type":"future_block","text":"zeta-block"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta-block`
- **THEN** `results` is empty and `total` is 0

#### Scenario: An unknown record type gives no result

- **GIVEN** the line `{"type":"future-record","message":{"content":"zeta-record"}}` and the Codex rollout line `{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"zeta-codex"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

### Requirement: Transcript fragments pass two credential filters

The search SHALL mask the whole text of a message, turn each run of white space into one space, and then match. It SHALL match only against masked text, so a search for a masked value finds nothing.

**Mask.** Every rule below SHALL find its parts in the original text of the message. No rule SHALL hide text from another rule, or from a later match of the same rule. Parts that overlap or touch SHALL count as one part, and each part SHALL become one `***`. The parts are:

- The value of an `Authorization` header, and a `Bearer` value. A known scheme stays. Without a known scheme, the first two words of the value are masked.
- The value after a secret name and a separator: any run of `=`, `:`, `!`, `+`, `?` and `>` that holds a `=` or a `:`, such as `=`, `:`, `===`, `!=`, `:=` or `=>`. No character of the separator is part of the value.
- Markdown and code forms of those names, flags and headers: closing `*`, `_`, backticks, quotes and `]` may stand between the name and the separator, and `*`, `_` and closing backticks between the separator and the value. A backtick works as a quote, but text joined to its closing backtick belongs to the value, because a shell command writes a command substitution that way. An `Authorization` value whose first word stands in backticks, or is a quoted known scheme, goes on to the next word or quoted value. The markup before the value may stay or go; the value SHALL NOT show.
- The value after a flag with a secret name, such as `--password` or `--api-key`, and a space or `=`.
- The value of `--user` or `-u`, when it holds a `:`. It may follow a space, a `=` or, for `-u`, nothing. A combined short flag that ends in `u`, such as `-su` or `-4u`, counts as `-u`.
- The user and password of a URL. `https://user:value@host` becomes `https://***@host`. They end at the first `/`, `?` or `#`, so an address with `@` only in its query stays as it is.
- A key with a known provider prefix, a signed token (JWT), and a run of 32 or more characters that mixes upper case, lower case and digits.
- A private key block. It starts at `-----BEGIN` with `PRIVATE KEY` in the same marker. It ends with its `-----END` marker or, without one, at the end of the message.

A secret name ends in a secret word, with or without a separator before it, or continues after the word with digits, `_`, `.` or `-`. The secret words are `password`, `passwd`, `passphrase`, `pass`, `pwd`, `secret`, `token`, `key`, `credential` and `credentials`, in any case. The known schemes are `Bearer`, `Basic`, `Token`, `Digest`, `Negotiate` and `NTLM`, in any case.

A value ends by these rules. When more than one applies, the longest value wins.

- **Quoted:** a value that starts with `"` or `'`, also after a `$` or after backslashes. It ends at the next quote of the same kind with the same number of backslashes directly before it. So `"` does not end at `\"`, and `\"` ends at `\"` but not at `\\\"`.
- **Unquoted:** any other value. It ends at the next white space. A backslash before a space or a tab keeps the value going. A backslash before a line break does not.
- **Quote before the name:** a quote directly before the name, header or flag that does not close right after it, as in `"DB_PASS=two words"`. The value ends at the closing quote of that same form.
- A quote that never closes runs to the end of the message.
- A value that starts with a known scheme and a space also covers the value after the scheme.
- A value that is itself a flag with a secret name is not masked, but the value of that flag is.

Between a name or flag and its value, white space may include line breaks, also after a backslash.

The known provider prefixes are `lin_api_`, `lin_oauth_`, `sk-`, `sk_live_`, `sk_test_`, `ghp_`, `gho_`, `ghs_`, `ghu_`, `ghr_`, `github_pat_`, `glpat-`, `xoxa-`, `xoxb-`, `xoxp-`, `xoxr-`, `npm_`, `sbp_`, `AKIA`, `AIza`, `ya29.`, `xsmtpsib-`, `dop_v1_`, `doo_v1_`, `dor_v1_`, `shpat_`, `shpca_`, `shppa_`, `shpss_`, `hvs.`, `SG.`, `rk_live_`, `rk_test_`, `AGE-SECRET-KEY-`, `pk_` followed by digits and `_`, `hf_` followed by at least 20 letters and digits, and `pypi-` followed by at least 20 characters. In a Slack webhook address everything after `hooks.slack.com/services/` is a key.

**Detector.** A second filter with its own rules SHALL inspect the whole masked message. It finds:

- a known provider prefix that follows no letter or digit;
- a private key begin marker, with everything up to its end marker or the end of the message;
- a run of 20 or more characters with letters, digits and an entropy of 3.5 bits per character or more, within 40 characters of a secret word (`password`, `api key`, `secret`, `token`, `credential`, `authorization`);
- without any word, such a run of 32 or more characters with an entropy of 4.0 or more.

A run holds letters, digits and `_ - + =`. The reported credential SHALL be the whole words that hold the finding, so it covers a prefix and everything joined to it.

**Withheld.** A result SHALL keep its fields with `fragment` null and `withheld` true when a reported credential lies in its fragment or within 128 characters of it, or when the detector fails for any reason.

**No result.** A search SHALL NOT let a caller test a guess piece by piece. An occurrence of the query SHALL give no result when:

- it shares any character with a reported credential or with a `***`; or
- its fragment would be withheld, and the occurrence starts or ends inside a word.

The first occurrence that gives a result SHALL be the one of the message. A message without one SHALL give nothing and SHALL NOT count in `total`.

**Limit.** These filters do not know every credential. A credential in a form that neither filter knows can still appear in a fragment. Known open forms are:

- a short password in a sentence;
- `-p value` or `-pvalue`, `-U` and `--proxy-user`, a password as a plain argument, and flags written as a JSON list;
- the rest of a value with spaces in backticks, or in a quote that opens in the middle of the value or some words before the name;
- the rest of a value made of several joined parts, such as `'it'` followed by `\''s'`, or split over two lines;
- a value that does not directly follow its name, as in `<password>value</password>`, a YAML block or a typed variable;
- the later fields of a `Digest` header;
- a private key without its begin marker, and a URL password with an unencoded `/`, `?` or `#`;
- a value in a table cell, as in `| password | value |`, or after words or a dash in place of a separator, as in `password is value`, `**Password** (prod): value` or `password - value`.

The command text of `search.global` SHALL hold the sentence `A credential in a form that neither filter knows can still appear in a fragment.`

In these scenarios, K1 is `qZ7rT2mL` joined to `x9KvB4nWs8Jd`, and K2 is `q7w2e9r4t1y6u3i8` joined to `o5p0a7s2d9f4g1h6j3k8`.

#### Scenario: Assignments, headers and addresses are masked

- **GIVEN** V is `abc123` joined to `def456`, and the messages `export API_KEY=V then deploy`, `password="two words here" then deploy`, `{"token": "V"} then deploy`, `{\"token\": \"two words here\"} then deploy`, `Authorization: Basic V then deploy`, `Authorization: ApiKey V then deploy`, `Bearer V then deploy` and `https://bob:V@host/x then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`, `two words` and `bob`
- **THEN** the fragments are `export API_KEY=*** then deploy`, `password="***" then deploy`, `{"token": "***"} then deploy`, `{\"token\": \"***\"} then deploy`, `Authorization: Basic *** then deploy`, `Authorization: *** then deploy`, `Bearer *** then deploy` and `https://***@host/x then deploy`
- **AND** the other three searches, and one for `API_KEY=***`, return no result

#### Scenario: Names and flags of commands are masked

- **GIVEN** V is `abc123` joined to `def456`, and the messages `PGPASSWORD=V psql then deploy`, `{"dbPassword": "V"} then deploy`, `DB_PASS=ab,V then deploy`, `tool --password V then deploy`, `tool --token=V then deploy`, `tool --api-key "two words" then deploy`, `tool -u bob:V then deploy` and `tool --user bob:V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `PGPASSWORD=*** psql then deploy`, `{"dbPassword": "***"} then deploy`, `DB_PASS=*** then deploy`, `tool --password *** then deploy`, `tool --token=*** then deploy`, `tool --api-key "***" then deploy`, `tool -u *** then deploy` and `tool --user *** then deploy`
- **AND** the second search returns no result
- **AND** the messages `open https://host?m=a@b then deploy` and `tool -u bob then deploy` come back unchanged

#### Scenario: Keys by their own shape are masked

- **GIVEN** one message `deploy K end` for each K: every known provider prefix followed by 36 letters and digits, a JWT of three parts, a run of 40 mixed characters, and a private key block
- **WHEN** an agent searches for `deploy`
- **THEN** each fragment is `deploy *** end`

#### Scenario: A credential at the edge of a fragment never shows in part

- **GIVEN** for each format of the three scenarios above, a message where `deploy` comes first and the credential starts 230 characters later
- **WHEN** an agent searches for `deploy`
- **THEN** no fragment holds any 6 characters in a row of a secret value

#### Scenario: Forms of a user and password flag are masked

- **GIVEN** V is `abc123` joined to `def456`, and the messages `tool --user=bob:V then deploy`, `tool -ubob:V then deploy` and `tool -su bob:V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `tool --user=*** then deploy`, `tool -u*** then deploy` and `tool -su *** then deploy`
- **AND** the second search returns no result

#### Scenario: Escaped spaces and quotes do not end a value

- **GIVEN** the messages `tool --passphrase cd\ gh\ ef then deploy`, `tool --password "ab\"cd ef" then deploy`, `{\"pass\": \"ab\\\"cd ef\"} then deploy`, `tool --password 'ab\'cd ef' then deploy`, `tool --password $'cd ef' then deploy`, `tool -e "DB_PASS=cd ef" then deploy` and `pass := "cd ef" then deploy`
- **WHEN** an agent searches for `deploy`, and then for `cd`, `gh` and `ef`
- **THEN** the fragments are `tool --passphrase *** then deploy`, `tool --password "***" then deploy`, `{\"pass\": \"***\"} then deploy`, `tool --password '***' then deploy`, `tool --password $'***' then deploy`, `tool -e "DB_PASS=***" then deploy` and `pass := "***" then deploy`
- **AND** the other three searches return no result

In the next two scenarios, P is a private key block of type `RSA PRIVATE KEY`: its begin line, two lines that each repeat `Ab1/Cd2+` 8 times, and its end line.

#### Scenario: A private key after a name and a line break is masked whole

- **GIVEN** a message made of `here is the key:`, a line break, P, a line break and `then deploy`
- **WHEN** an agent searches for `deploy`, and then for `Ab1/`
- **THEN** the fragment is `here is the key: *** then deploy`
- **AND** the second search returns no result

#### Scenario: An unquoted private key assignment is masked whole

- **GIVEN** the message `export PRIVATE_KEY=P then deploy`, and the message `omega PRIVATE_KEY=P zeta` where P has no end line
- **WHEN** an agent searches for `deploy`, for `omega`, for `Ab1/` and for `zeta`
- **THEN** the first two fragments are `export PRIVATE_KEY=*** then deploy` and `omega PRIVATE_KEY=***`
- **AND** the other two searches return no result

#### Scenario: A secret name before a Bearer value masks both words

- **GIVEN** V is `abc123` joined to `def456`, and the messages `X-Api-Key: Bearer V then deploy` and `token: Bearer V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `X-Api-Key: *** then deploy` and `token: *** then deploy`
- **AND** the second search returns no result

#### Scenario: A secret marker does not hide the next one

- **GIVEN** V is `abc123` joined to `def456`, and the messages `tool --with-token --password V then deploy` and `token: password: V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `tool --with-token --password *** then deploy` and `token: *** *** then deploy`
- **AND** the second search returns no result

#### Scenario: Two rules that overlap give one mask

- **GIVEN** V is `abc123` joined to `def456`, and the message `open https://token:V@host/x then deploy`, where the address rule finds `token:V` and the name rule finds `V@host/x`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragment is `open https://*** then deploy`
- **AND** the second search returns no result

#### Scenario: Markdown and code forms of a named value are masked

- **GIVEN** V is `hunter` joined to `Zebra9`, and the messages `**Password:** V then deploy`, ``- **Password:** `V` then deploy``, `**Password**: V then deploy`, `` `DB_PASSWORD`: `V` then deploy ``, `` `API_TOKEN`=V then deploy ``, `os.environ["DB_PASSWORD"] = "V" then deploy`, `config['password'] = 'V' then deploy`, `__Password:__ V then deploy`, `` `password:` `V` then deploy `` and `**Authorization:** Bearer V then deploy`
- **WHEN** an agent searches for `then deploy`, and then for V and for `hunter`
- **THEN** the first answer holds 10 fragments, and none holds `hunter`
- **AND** the other two searches return no result

#### Scenario: Text joined to a backtick is part of the value

- **GIVEN** V is `hunter` joined to `Zebra9`, and the messages ``curl -u `whoami`:V https://h then deploy``, ``curl --user `whoami`:V https://h then deploy``, ``DB_PASS=`hostname`-V then deploy`` and ``tool --password `hostname`-V then deploy``
- **WHEN** an agent searches for `then deploy`, and then for `hunter`
- **THEN** the first answer holds 4 fragments, and none holds `hunter`
- **AND** the second returns no result

#### Scenario: A scheme in backticks does not end the header

- **GIVEN** V is `hunter` joined to `Zebra9`, and the messages ``Authorization: `Bearer` V then deploy``, ``Authorization: `ApiKey` V then deploy``, ``**Authorization:** `Bearer` V then deploy``, ``- `Authorization`: `Basic` `V` then deploy`` and ``curl -H "Authorization: `echo Bearer` V" h then deploy``
- **WHEN** an agent searches for `then deploy`, and then for `hunter`
- **THEN** the first answer holds 5 fragments, and none holds `hunter`
- **AND** the second returns no result

#### Scenario: A Markdown label in prose loses one word

- **GIVEN** the message `**Key:** the main idea`
- **WHEN** an agent searches for `main idea`, and then for `the`
- **THEN** the first answer holds one fragment with `main idea`
- **AND** the second returns no result

#### Scenario: Three asterisks already in a text cause no error

- **GIVEN** the message `*** token: *** end of note`
- **WHEN** an agent searches for `of note`
- **THEN** the answer holds one result

#### Scenario: Keys of more providers are masked

- **GIVEN** one message `deploy K end` for each K: `dop_v1_`, `doo_v1_`, `dor_v1_`, `shpat_`, `shpca_`, `shppa_`, `shpss_`, `hvs.`, `SG.`, `rk_live_`, `rk_test_`, `sk_live_`, `AGE-SECRET-KEY-`, `pk_1234_`, `hf_` and `pypi-`, each followed by 36 letters and digits
- **AND** the message `deploy https://hooks.slack.com/services/T0/B0/abcdefgh end`, and the message `call hf_hub_download then deploy`
- **WHEN** an agent searches for `deploy`
- **THEN** the fragments are `deploy *** end` for each key, `deploy https://hooks.slack.com/services/*** end` and `call hf_hub_download then deploy`

#### Scenario: A flag that ends in u after a digit is masked

- **GIVEN** the message `curl -4u bob:V then deploy`, where V is `hunter` joined to `Zebra9`
- **WHEN** an agent searches for `deploy`
- **THEN** the fragment is `curl -4u *** then deploy`

#### Scenario: Invisible characters do not split a name from its value

- **GIVEN** V is `hunter` joined to `Zebra9`, and the message `password`, U+200B, `=V then de`, U+202E, `ploy`
- **WHEN** an agent searches for `dep`, U+200B, `loy`
- **THEN** the fragment is `password=*** then deploy`

#### Scenario: White space in the query is collapsed

- **GIVEN** the message `git commit now`
- **WHEN** an agent searches for `git`, two spaces, `commit`, and then for `commit`, a line break, `now`
- **THEN** each answer holds one result

#### Scenario: The detector withholds what the mask missed

- **GIVEN** the messages `deploy now: the token is K1` and `deploy K2 end`
- **WHEN** an agent searches for `deploy`
- **THEN** both results have `fragment` null and `withheld` true, with `date`, `role`, `project` and `session_id`
- **AND** `total` is 2

#### Scenario: A match that touches a reported credential gives no result

- **GIVEN** the message `the token is K1`
- **WHEN** an agent searches for the first 8 characters of K1, for `token is q`, for `token is x`, and for `token is ` with the whole of K1
- **THEN** every answer has empty `results` and `total` 0

#### Scenario: Part of a word near a credential gives no result

- **GIVEN** the message `pin 4821 and the token is K1`
- **WHEN** an agent searches for `pin 4`, for `pin 5`, and then for `the token`
- **THEN** the first two answers have empty `results` and `total` 0
- **AND** the third holds one result with `fragment` null and `withheld` true

#### Scenario: A later clean occurrence gives the fragment

- **GIVEN** one message made of `the token is K1`, 600 characters of other words, and `the mLx9 chip`
- **WHEN** an agent searches for `mLx9`, which K1 also holds
- **THEN** `total` is 1, and the fragment holds `the mLx9 chip` with `withheld` false

#### Scenario: A failing detector withholds the fragment

- **GIVEN** a detector that returns an error, and a message `deploy now`
- **WHEN** an agent searches for `deploy`, and then for `depl`
- **THEN** the first answer holds one result with `fragment` null and `withheld` true
- **AND** the second has empty `results` and `total` 0

### Requirement: Transcript search stays in the caller's project by default

A transcript search SHALL return only messages whose `cwd` lies inside the repository folder of the caller's workspace, or inside one of its worktrees. Paths SHALL be compared in canonical form, by whole components. A folder that no longer exists SHALL be compared through its nearest existing parent, with `..` resolved. `all_projects: true` SHALL widen the search to every project that is not archived, without a dialog. A caller without a Nergal session has no project: without `all_projects: true` the call SHALL fail with `invalid_args`, with a message that names `all_projects`. `all_projects` without the transcript scope SHALL fail with `invalid_args`. This is a default that keeps results relevant. It is not a barrier.

With and without `all_projects`, a message whose `cwd` lies inside the repository folder or a worktree folder of an archived workspace SHALL give no result, unless a folder of a workspace that is not archived holds that `cwd` at least as closely.

#### Scenario: Only the caller's project is searched by default

- **GIVEN** a caller in a workspace with the repository `/r/app` and one worktree `/w/app-fix`
- **AND** conversations with `deploy` whose working directories are `/r/app/src`, `/w/app-fix`, `/r/app-old` and `/r/other`
- **WHEN** it searches for `deploy`, and then with `all_projects` true
- **THEN** the first answer holds the results of `/r/app/src` and `/w/app-fix` only
- **AND** the second holds 4, and no dialog opens

#### Scenario: A folder inside an archived workspace stays out

- **GIVEN** an archived workspace with the repository `/r/old`
- **AND** conversations with `deploy` whose working directories are `/r/old/packages/web` and `/r/old/.worktrees/gone`, a worktree without a session record
- **WHEN** an agent searches for `deploy` with `all_projects` true
- **THEN** `results` is empty and `total` is 0

#### Scenario: A lost folder written with two dots stays out

- **GIVEN** an archived workspace at `/r/old`
- **AND** a conversation with `deploy` whose working directory is `/r/other/../old/gone`, which no longer exists
- **WHEN** an agent searches for `deploy` with `all_projects` true
- **THEN** `results` is empty and `total` is 0

#### Scenario: A visible workspace inside an archived one is searched

- **GIVEN** an archived workspace at `/r/old` and a workspace at `/r/old/apps/live`
- **AND** conversations with `deploy` whose working directories are `/r/old/apps/live/src` and `/r/old/apps`
- **WHEN** an agent searches for `deploy` with `all_projects` true
- **THEN** the answer holds only the result of `/r/old/apps/live/src`

#### Scenario: An archived workspace below the project stays out

- **GIVEN** a caller in a workspace at `/r/app` and an archived workspace at `/r/app/legacy`
- **AND** conversations with `deploy` whose working directories are `/r/app/src` and `/r/app/legacy/src`
- **WHEN** it searches for `deploy` without `all_projects`
- **THEN** the answer holds only the result of `/r/app/src`

#### Scenario: A caller outside Nergal must name all_projects

- **WHEN** a caller without a Nergal session searches for `deploy`, then with `all_projects` true
- **THEN** the first call fails with `invalid_args` and a message that holds `all_projects`
- **AND** the second returns the results
- **AND** `all_projects` true with `scopes` `[{"kind":"vault"}]` fails with `invalid_args`

### Requirement: Transcript search follows the history window

The search SHALL read only conversations changed inside the history window. `days_back` (1 to 365) SHALL widen it and never narrow it. With a setting of 0, only conversations of live sessions count. `days_back` without the transcript scope SHALL fail with `invalid_args`.

#### Scenario: days_back widens the transcript search

- **GIVEN** a history window of 7 days and an ended conversation with `deploy`, last changed 30 days ago
- **WHEN** an agent searches for `deploy` without `days_back`, then with `days_back` 60
- **THEN** the first answer holds no result and the second holds one
- **AND** with a history window of 0 the second holds none and a `note`
- **AND** `days_back` 60 with `scopes` `[{"kind":"vault"}]` fails with `invalid_args`

### Requirement: Transcript search opens only the transcripts folder

The search SHALL read `~/.claude/projects` although `~/.claude` is a protected folder. It SHALL open nothing else under `~/.claude`, and no other protected folder. It SHALL NOT follow links.

#### Scenario: Other protected folders stay closed

- **GIVEN** a conversation with `deploy` in each of `~/.claude`, `~/.claude/other` and a folder under `~/.codex`
- **WHEN** the setting `transcripts_directory` names each of these folders in turn, and an agent searches for `deploy`
- **THEN** every answer holds no result

#### Scenario: A link out of the transcripts folder is not followed

- **GIVEN** the default transcripts folder holds a link to a folder, and a link to a file, under `~/.codex` with conversations that hold `deploy`
- **WHEN** an agent searches for `deploy`
- **THEN** `results` is empty

### Requirement: A long transcript search returns what it has

The search SHALL read conversations in the order of their last change, newest first. It SHALL stop no later than 45 seconds after the call started. That time includes waiting and the other scopes. It then SHALL return the matches found so far, with `truncated` true. `searched` and `eligible` count conversations. A complete search SHALL report `truncated` false. The limit SHALL also hold between the messages of one record and between the matches of one message. A line of a conversation longer than 8 MB SHALL be skipped, and nothing of it SHALL count.

#### Scenario: A search that runs out of time returns the newest part

- **GIVEN** conversation `C2` changed today and `C1` changed yesterday, both with `deploy`, and a time limit that ends after the first conversation
- **WHEN** an agent searches for `deploy`
- **THEN** `results` holds only `C2`, `truncated` is true, `searched` is 1 and `eligible` is 2

#### Scenario: A line longer than 8 MB is skipped

- **GIVEN** a conversation with an assistant line of 9,000,000 characters that holds `deploy`, followed by the line `deploy short`
- **WHEN** an agent searches for `deploy`
- **THEN** `total` is 1, the fragment is `deploy short` and `truncated` is false

#### Scenario: The time limit ends between two matches of one message

- **GIVEN** one message `deploy deploy`, a detector that reports the whole message as a credential, and a limit that ends after the first match was judged
- **WHEN** an agent searches for `deploy`
- **THEN** `results` is empty, `truncated` is true and `searched` is 0

#### Scenario: The time limit ends between two messages of one record

- **GIVEN** one record with the assistant text `deploy one` and the command `deploy two`, and a limit that ends while the first is judged
- **WHEN** an agent searches for `deploy`
- **THEN** `results` holds only `deploy one`, and `truncated` is true

#### Scenario: Earlier work shortens the transcript search

- **GIVEN** a call whose other scopes used the whole 45 seconds, with one hit, and a conversation with `deploy`
- **WHEN** the transcript part runs
- **THEN** the answer keeps the hit, and `transcripts` has empty `results`, `searched` 0 and `truncated` true
