## ADDED Requirements

### Requirement: Cost scan reads transcripts incrementally

The cost scan of a Claude Code transcript SHALL read only the bytes appended since the previous scan of the same file. The cumulative token totals and the last assistant effort SHALL equal the result of a full read from byte zero. The scan SHALL consume only complete lines, meaning lines ended by a newline. The scan SHALL parse a line as JSON only when the line contains the text `usage` or `effort`.

#### Scenario: Incremental scan equals a full scan

- **GIVEN** a transcript with 3 usage lines totalling 300 input tokens, scanned once
- **WHEN** 2 more usage lines of 100 input tokens each are appended and the file is scanned again
- **THEN** the scan SHALL report 500 input tokens, equal to a fresh full scan of the same file
- **AND** the second scan SHALL read only the appended bytes

#### Scenario: Effort survives a scan with no new effort

- **GIVEN** a scanned transcript whose last assistant record has effort `high`
- **WHEN** a usage line without an effort field is appended and the file is scanned again
- **THEN** the last effort SHALL remain `high`

#### Scenario: Shrunk file resets to zero

- **GIVEN** a transcript scanned at 10,000 bytes
- **WHEN** the file is rewritten to 4,000 bytes and scanned again
- **THEN** the scan SHALL restart from byte zero
- **AND** the totals SHALL equal a fresh full scan of the 4,000-byte file

#### Scenario: Replaced file resets to zero

- **GIVEN** a transcript scanned at 4,000 bytes
- **WHEN** the file is replaced by a different file of 6,000 bytes at the same path, with a different inode
- **THEN** the scan SHALL restart from byte zero

#### Scenario: Partial last line is not consumed

- **GIVEN** a scanned transcript
- **WHEN** an appended usage line ends without a newline and the file is scanned
- **THEN** the totals SHALL NOT include that line
- **AND** after the newline is appended and the file is scanned again, the totals SHALL include it exactly once

#### Scenario: Lines without usage or effort skip JSON parsing

- **GIVEN** a transcript line that contains neither `usage` nor `effort`
- **WHEN** the scan processes it
- **THEN** the scan SHALL NOT parse it as JSON
- **AND** the totals SHALL be unchanged

#### Scenario: Missing file yields an empty scan

- **WHEN** the transcript path does not exist
- **THEN** the scan SHALL return zero totals and no effort, and SHALL NOT raise an error

### Requirement: Summary tail read seeks instead of loading the file

The summary tail read SHALL read at most the byte budget from the end of the transcript by seeking. It SHALL NOT load the whole file into memory. It SHALL return the same text the previous whole-file read returned: the full file when it fits the budget, otherwise the last whole lines within the budget.

#### Scenario: Small file is returned whole

- **GIVEN** a 12-byte transcript and a 1,000-byte budget
- **WHEN** the tail is read
- **THEN** the result SHALL be the whole file

#### Scenario: Large file keeps whole last lines

- **GIVEN** a transcript larger than the budget with many lines
- **WHEN** the tail is read
- **THEN** the result SHALL start at a line boundary and be no longer than the budget
- **AND** it SHALL equal the tail the whole-file implementation returns for the same file

#### Scenario: Multibyte character on the cut

- **GIVEN** a budget that cuts through a multibyte UTF-8 character
- **WHEN** the tail is read
- **THEN** the result SHALL be valid text that starts at the next line boundary
