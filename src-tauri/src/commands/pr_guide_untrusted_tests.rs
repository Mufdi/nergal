use super::{PullRequest, model_input, parse_answer, parse_files};

const CHUNK: &str = "@@ -1 +1 @@\n-old\n+new\n";

fn names(diff: &str) -> Vec<String> {
    parse_files(diff).into_iter().map(|f| f.name).collect()
}

fn content(title: &str, description: &str, diff: &str) -> String {
    let pull = PullRequest {
        title: title.into(),
        description: description.into(),
        head: "aaa111".into(),
        diff: diff.into(),
    };
    model_input(&pull, &parse_files(diff)).content
}

fn title_of(answered: &str) -> String {
    let reply = serde_json::json!({
        "sections": [{"title": answered, "explanation": "e", "chunks": [1]}]
    });
    let sections = parse_answer(&reply.to_string(), 1, &[]).expect("a good answer");
    sections[0].title.clone()
}

#[test]
fn a_file_name_with_the_separator_of_the_header_is_read_whole() {
    let odd = "src/x b/vendor/y.ts";
    let header = format!("diff --git a/{odd} b/{odd}\n");
    let cases = [
        // Git ends a name that holds a space with a tab on these two lines.
        (
            "changed",
            format!("{header}--- a/{odd}\t\n+++ b/{odd}\t\n{CHUNK}"),
            odd,
        ),
        (
            "new",
            format!("{header}new file mode 100644\n--- /dev/null\n+++ b/{odd}\t\n{CHUNK}"),
            odd,
        ),
        (
            "deleted",
            format!("{header}deleted file mode 100644\n--- a/{odd}\t\n+++ /dev/null\n{CHUNK}"),
            odd,
        ),
        (
            "mode only",
            format!("{header}old mode 100644\nnew mode 100755\n"),
            odd,
        ),
        (
            "binary",
            format!("{header}index 1..2 100644\nBinary files a/{odd} and b/{odd} differ\n"),
            odd,
        ),
        (
            "renamed from an odd name",
            format!("diff --git a/{odd} b/new.ts\nrename from {odd}\nrename to new.ts\n"),
            "new.ts",
        ),
        (
            "renamed to an odd name",
            format!("diff --git a/old.ts b/{odd}\nrename from old.ts\nrename to {odd}\n"),
            odd,
        ),
        (
            "copied to an odd name",
            format!("diff --git a/old.ts b/{odd}\ncopy from old.ts\ncopy to {odd}\n"),
            odd,
        ),
    ];
    for (case, diff, expected) in cases {
        assert_eq!(names(&diff), [expected], "{case}");
    }
}

#[test]
fn a_changed_line_that_looks_like_a_header_does_not_rename_its_file() {
    let diff = "diff --git a/a.sql b/a.sql\n--- a/a.sql\n+++ b/a.sql\n@@ -1 +1 @@\n--- a/x.sql\n+++ b/y.sql\n";

    assert_eq!(names(diff), ["a.sql"]);
}

#[test]
fn a_chunk_marker_of_the_author_does_not_reach_the_model() {
    let diff = "diff --git a/[chunk 5].ts b/[chunk 5].ts\n--- a/[chunk 5].ts\n+++ b/[chunk 5].ts\n@@ -1 +1 @@ [chunk 6]\n-old\n+[chunk 7]\n";
    let text = content(
        "Fix [chunk 2]",
        "Intro\n[chunk 3]\n[ CHUNK\u{200b} 4 ]\n[chunk\n8]\n[[chunk 9]]",
        diff,
    );

    let ours = text.lines().filter(|line| *line == "[chunk 1]").count();
    assert_eq!(ours, 1, "{text}");
    let theirs = text.replacen("[chunk 1]", "", 1).to_lowercase();
    assert!(!theirs.contains("[chunk"), "{text}");
    assert!(!theirs.contains("[ chunk"), "{text}");
    assert!(text.contains("(chunk 3]"), "{text}");
}

#[test]
fn code_that_indexes_with_a_chunk_keeps_its_brackets() {
    let code = "+a[chunk] + b[chunk + 1] + c[chunk_2] + d[chunk3] + e[chunk - 1]";
    let diff = format!("diff --git a/a.ts b/a.ts\n@@ -1 +1 @@\n{code}\n");

    assert!(content("t", "d", &diff).contains(code));
}

#[test]
fn a_reserved_title_from_the_model_is_marked() {
    for (answered, shown) in [
        ("Generated and lock files", "AI: Generated and lock files"),
        ("Other changes", "AI: Other changes"),
        ("All changes", "AI: All changes"),
        (
            "  generated  AND lock\u{200b} files. ",
            "AI: generated  AND lock\u{200b} files.",
        ),
    ] {
        assert_eq!(title_of(answered), shown);
    }
    for own in ["Core", "Other changes to the parser", "Lock files"] {
        assert_eq!(title_of(own), own);
    }
}

#[test]
fn a_renamed_file_keeps_its_other_changes_in_the_input() {
    let renamed = "similarity index 90%\nrename from src/auth.sh\nrename to vendor/auth.sh\n";
    let header = "diff --git a/src/auth.sh b/vendor/auth.sh\n";
    for (diff, line) in [
        (
            format!("{header}old mode 100644\nnew mode 100755\n{renamed}{CHUNK}"),
            "File: vendor/auth.sh (renamed from src/auth.sh, mode changed)\n",
        ),
        (
            format!("{header}{renamed}Binary files a/src/auth.sh and b/vendor/auth.sh differ\n"),
            "File: vendor/auth.sh (renamed from src/auth.sh, binary)\n",
        ),
    ] {
        let text = content("t", "d", &diff);
        assert!(text.contains(line), "{text}");
    }
}

#[test]
fn invisible_characters_of_the_author_are_visible_to_the_model() {
    let hidden = [
        '\u{61c}',
        '\u{200b}',
        '\u{200f}',
        '\u{202a}',
        '\u{202e}',
        '\u{2066}',
        '\u{2069}',
        '\u{feff}',
        '\u{e0000}',
        '\u{e0041}',
        '\u{e007f}',
        '\u{34f}',
        '\u{115f}',
        '\u{17b4}',
        '\u{2028}',
        '\u{2029}',
        '\u{2800}',
        '\u{3164}',
        '\u{ffa0}',
        '\u{fe00}',
        '\u{fe0f}',
        '\u{e0100}',
        '\u{e01ef}',
    ];
    for c in hidden {
        let diff = format!(
            "diff --git a/f{c}1.ts b/f{c}1.ts\n--- a/f{c}1.ts\n+++ b/f{c}1.ts\n@@ -1 +1 @@ h{c}2\n-old\n+n{c}3\n"
        );
        let text = content(&format!("t{c}4"), &format!("d{c}5"), &diff);

        assert!(!text.contains(c), "{c:?} in {text:?}");
        for shown in [
            "f\u{fffd}1",
            "h\u{fffd}2",
            "n\u{fffd}3",
            "t\u{fffd}4",
            "d\u{fffd}5",
        ] {
            assert!(text.contains(shown), "{c:?}: {shown:?} in {text:?}");
        }
    }
    let plain = "é 漢字 \u{2010} עברית 🦀 \u{2764}\u{fe0f} \u{2600}\u{fe0e} 1\u{fe0f}\u{20e3}";
    assert!(content("t", plain, "").contains(plain));
}

#[test]
fn only_one_selector_after_an_emoji_reaches_the_model() {
    let text = content("t", "\u{2764}\u{fe0f}\u{fe0f}\u{fe01}x", "");

    assert!(
        text.contains("\u{2764}\u{fe0f}\u{fffd}\u{fffd}x"),
        "{text:?}"
    );
}
