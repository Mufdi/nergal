use super::{PullRequest, model_input, parse_files};

const DIFF: &str = "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1 @@\n-old\n+new\n";
const NOTE: &str = "The description was cut short.";

fn read(description: String) -> (String, bool) {
    let pull = PullRequest {
        title: "t".into(),
        description,
        head: "aaa111".into(),
        diff: DIFF.into(),
    };
    let input = model_input(&pull, &parse_files(DIFF));
    (input.content, input.description_cut)
}

#[test]
fn a_cut_description_is_named() {
    let (content, cut) = read("q".repeat(4_001));
    assert!(cut);
    assert!(content.contains(NOTE), "{content}");

    let (content, cut) = read("q".repeat(4_000));
    assert!(!cut);
    assert!(!content.contains(NOTE), "{content}");
}
