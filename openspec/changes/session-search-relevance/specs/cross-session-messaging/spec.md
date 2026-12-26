## MODIFIED Requirements

### Requirement: search_sessions tool (read-only over active and inactive)

The system SHALL expose a `search_sessions(query)` MCP tool that searches active and recently ended sessions by name and by AI summary. It SHALL return read-only descriptors, marking inactive sessions as not messageable.

A session SHALL match when at least one of these is true:

1. Its name contains the whole query, ignoring case.
2. Its summary contains every word of the query, in any order. A query word SHALL match the start of a summary word, ignoring case and accents. A query word that ends in punctuation SHALL match whole summary words only. Next to other words, a query word without letters or digits SHALL be ignored.
3. Its summary contains the whole query as text, ignoring case, also inside a word.

Results SHALL be in that order of rule, using the first rule that each session meets. Within rule 2, summaries that contain the query as written SHALL come first. Then a more relevant summary SHALL come first, and a session without summary relevance SHALL come after those that have it. With equal relevance, or with none, the session with the most recent activity SHALL come first. The activity time of an ended session SHALL be the end of its last turn, which survives an app restart. A running session SHALL use the later of that time and its current activity time.

Rule 2 SHALL use the first 32 different words of the first 1,024 bytes of the query and SHALL ignore the rest. The query SHALL be plain text: quotes, operators and punctuation SHALL have no special meaning and SHALL never cause an error. An empty query SHALL return every visible session in directory order.

#### Scenario: Find an inactive session read-only

- **GIVEN** an ended session `s1`, whose last turn ended one minute ago, with the summary `Built the quake terminal`
- **WHEN** an agent calls `search_sessions` with `quake`
- **THEN** the results are exactly `s1`, with `is_live` false and `messageable` false

#### Scenario: The most relevant summary comes first

- **GIVEN** session `s1` with the summary `Fixed the sidebar toast once`, listed before session `s2` with the summary `toast toast toast sidebar`
- **WHEN** an agent calls `search_sessions` with `toast`
- **THEN** the results are `s2`, `s1`, in that order

#### Scenario: Name, word and inner text matches keep their order

- **GIVEN** `s1` named `alpha` with the summary `Moved the sidebar to the left`, `s2` named `beta` with the summary `Added a bar chart`, and `s3` named `toolbar` with no summary
- **WHEN** an agent calls `search_sessions` with `bar`
- **THEN** the results are `s3`, `s2`, `s1`, in that order
- **AND** the `summary` of `s3` is `null`

#### Scenario: Words match in any order and all are required

- **GIVEN** `s1` with the summary `Fixed login after the auth change` and `s2` with the summary `Fixed login styles`
- **WHEN** an agent calls `search_sessions` with `auth login`
- **THEN** the results are exactly `s1`

#### Scenario: A word that ends in punctuation does not match other words

- **GIVEN** `s1` with the summary `Fixed the C# build`, `s2` with `Changed the CSS colors` and `s3` with `Ported the C++ parser to Rust`, listed in that order
- **WHEN** an agent calls `search_sessions` with `C++`
- **THEN** the results are `s3`, `s1`, in that order

#### Scenario: Accents and word prefixes match

- **GIVEN** `s1` with the summary `Migración de la base de datos`
- **WHEN** an agent calls `search_sessions` with `migracion`, then `MIGRA`, then `migración`
- **THEN** each call returns exactly `s1`

#### Scenario: Search syntax is plain text

- **GIVEN** `s1` named `alpha` with the summary `Fixed FRI-774 near the auth:token parser`, and `s2` named `beta` with the summary `Unrelated login work`
- **WHEN** an agent calls `search_sessions` once with each of these queries: `fri-774`, `auth:token`, `"auth`, `auth*`, `(auth`, `NEAR`, `-`, and `auth` and `token` joined by a NUL character
- **THEN** each call returns exactly `s1`
- **AND** the query `login -` returns exactly `s2`
- **AND** the queries `login OR parser`, `summary:login`, `*` and `"` each return an empty result list and no error

#### Scenario: A very long query uses its first words only

- **GIVEN** `s1` with the summary `Fixed the toast`
- **WHEN** an agent calls `search_sessions` with `toast` repeated 200,000 times, and then with `toast` followed by 1,100 spaces and `missing`
- **THEN** each call returns exactly `s1` and no error

#### Scenario: Equal relevance puts recent activity first

- **GIVEN** ended sessions `s1` and `s2`, listed in that order, both with the summary `Fixed the toast`, after an app restart
- **AND** the last turn of `s1` ended two hours ago, and `s1` was renamed one minute ago
- **AND** the last turn of `s2` ended one hour ago, and its session record last changed three hours ago
- **WHEN** an agent calls `search_sessions` with `toast`
- **THEN** the results are `s2`, `s1`, in that order

#### Scenario: An empty query lists every session

- **GIVEN** `s1` with the summary `Fixed the toast` and `s2` with no summary, listed in that order
- **WHEN** an agent calls `search_sessions` with an empty query, then with three spaces
- **THEN** each call returns `s1`, `s2`, in that order
