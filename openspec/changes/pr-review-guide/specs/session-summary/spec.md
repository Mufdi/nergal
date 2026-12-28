## ADDED Requirements

### Requirement: Text for a model never attaches a local file

Every text that Nergal hands to an agent CLI for a summary, a translation or a review guide is data. A file path inside that text, in the form that the CLI reads as a mention, SHALL NOT make the CLI attach the file. Two independent measures SHALL hold: the process runs with attachments disabled, and the text reaches it with its mentions broken. The answer SHALL come back without the characters that broke them.

#### Scenario: A path in the text attaches no file

- **GIVEN** a text with ` @/tmp/notes.txt` in the middle of a line `@/tmp/notes.txt` at the start of another, and the same mention after `(` and after `。`
- **WHEN** the text goes to the agent CLI
- **THEN** the process runs with attachments disabled, and no mention reaches it in a form that names the file
- **WHEN** the model answers with the text it received
- **THEN** the answer has all the mentions as they were written, with no added character

#### Scenario: Other at signs reach the model unchanged

- **GIVEN** the text `mail a@b.example x@/path`
- **WHEN** the text goes to the agent CLI
- **THEN** it arrives with no added character
