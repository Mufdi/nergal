## ADDED Requirements

### Requirement: Cost scan reads transcripts incrementally

The cost scan of a Claude Code transcript SHALL read only the bytes appended since the previous scan of the same file. Its totals and last assistant effort SHALL equal the cache-free reference scan from byte zero. The reference scan is the previous algorithm kept without a cache for tests. The scenarios define line handling, resets, and error behavior.

#### Scenario: Incremental scan equals a full scan

- **GIVEN** a transcript with 3 usage lines totalling 300 input tokens, scanned once
- **WHEN** 2 more usage lines of 100 input tokens each are appended and the file is scanned again
- **THEN** the scan SHALL report 500 input tokens, equal to the cache-free reference scan of the same file
- **AND** the second scan SHALL read only the appended bytes

#### Scenario: Second scan ignores bytes before the offset

- **GIVEN** a transcript scanned once, with line 1 holding 100 input tokens
- **WHEN** line 1 is rewritten in place to 900 input tokens with the same length and inode, one usage line of 100 tokens is appended, and the file is scanned again
- **THEN** the total SHALL count line 1 as 100 and the new line as 100, ignoring the rewrite
- **AND** the total SHALL differ from the cache-free reference scan, which counts 900

#### Scenario: Effort survives a scan with no new effort

- **GIVEN** a scanned transcript whose last assistant record has effort `high`
- **WHEN** a usage line without an effort field is appended and the file is scanned again
- **THEN** the last effort SHALL remain `high`

#### Scenario: Shrunk file resets to zero

- **GIVEN** a transcript scanned at 10,000 bytes
- **WHEN** the file is rewritten to 4,000 bytes and scanned again
- **THEN** the scan SHALL restart from byte zero
- **AND** the totals SHALL equal the cache-free reference scan of the 4,000-byte file

#### Scenario: Replaced file resets to zero

- **GIVEN** a transcript scanned at 4,000 bytes
- **WHEN** the file is replaced by a different file of 6,000 bytes at the same path, with a different inode
- **THEN** the scan SHALL restart from byte zero

#### Scenario: Final record without a newline counts

- **GIVEN** a transcript whose last record is a valid usage line with no trailing newline
- **WHEN** the file is scanned
- **THEN** the totals SHALL include that record, equal to the cache-free reference scan

#### Scenario: Truncated trailing line is not consumed

- **GIVEN** a scanned transcript
- **WHEN** an appended usage line is cut mid-object, with no newline, and the file is scanned
- **THEN** the totals SHALL NOT include that line
- **AND** after the rest of the line and its newline are appended and the file is scanned again, the totals SHALL include it exactly once

#### Scenario: A complete unterminated record is not counted twice

- **GIVEN** a scanned transcript whose last record is complete and has no newline
- **WHEN** a newline is appended and the file is scanned again
- **THEN** the totals SHALL be unchanged

#### Scenario: A single line larger than one block

- **GIVEN** a transcript with one usage line longer than 1 MiB
- **WHEN** the file is scanned
- **THEN** the totals SHALL equal the cache-free reference scan

#### Scenario: Invalid UTF-8 line is skipped

- **GIVEN** a transcript with one line of invalid UTF-8 between two valid usage lines
- **WHEN** the file is scanned
- **THEN** the totals SHALL count only the two valid lines, equal to the cache-free reference scan

#### Scenario: Read error keeps the last committed state

- **GIVEN** a scan that processed block 1 and fails while reading block 2
- **WHEN** the scan returns
- **THEN** the totals and offset SHALL equal the state after block 1
- **AND** the next scan SHALL resume from that offset without double counting

#### Scenario: Lines without usage or effort skip JSON parsing

- **GIVEN** a transcript line that contains neither `usage` nor `effort`
- **WHEN** the scan processes it
- **THEN** the scan SHALL NOT parse it as JSON
- **AND** the totals SHALL be unchanged

#### Scenario: Missing file yields an empty scan

- **WHEN** the transcript path does not exist
- **THEN** the scan SHALL return zero totals and no effort, and SHALL NOT raise an error

### Requirement: Cost scan line handling

The scan SHALL consume newline-terminated lines. It SHALL consume an unterminated trailing segment only when it contains `usage` or `effort` and is a valid JSON object. It SHALL parse a line only when it contains one of those texts, and SHALL skip lines that are not valid UTF-8. On a read failure, it SHALL keep the last fully processed block.

#### Scenario: Unterminated object without usage or effort

- **GIVEN** a transcript ending in a valid object with neither text and no newline
- **WHEN** the file is scanned
- **THEN** the object SHALL be skipped and the totals SHALL equal the cache-free reference scan

#### Scenario: Line rules apply together

- **GIVEN** a transcript with a valid usage line, an invalid UTF-8 line, and a valid unterminated final object
- **WHEN** the file is scanned
- **THEN** the totals SHALL equal the cache-free reference scan

### Requirement: Summary tail read seeks instead of loading the file

The summary tail read SHALL read at most the byte budget from the end of the transcript by seeking. It SHALL NOT load the whole file into memory. It SHALL return the full file when it fits the budget, otherwise the last whole lines within the budget. For valid UTF-8 with a cut on an ASCII byte, the text SHALL equal the previous whole-file result. The previous code panicked on a cut inside a multibyte character and failed on invalid UTF-8, so the new behavior replaces those failures.

#### Scenario: Small file is returned whole

- **GIVEN** a 12-byte transcript and a 1,000-byte budget
- **WHEN** the tail is read
- **THEN** the result SHALL be the whole file

#### Scenario: Large file keeps whole last lines

- **GIVEN** a transcript larger than the budget with many lines
- **WHEN** the tail is read
- **THEN** the result SHALL start at a line boundary and be no longer than the budget
- **AND** for ASCII content it SHALL equal the tail the previous algorithm returns

#### Scenario: Multibyte character on the cut

- **GIVEN** a budget that cuts through a multibyte UTF-8 character
- **WHEN** the tail is read
- **THEN** the result SHALL be valid text that starts at the next line boundary
