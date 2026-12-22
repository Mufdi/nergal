use super::*;

fn base_with(content: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    std::fs::write(base.join("t.txt"), content).unwrap();
    (dir, base)
}

#[test]
fn a_one_byte_limit_on_multibyte_text_still_advances() {
    let (_dir, base) = base_with("añb".as_bytes());
    let mut offset = 0;
    let mut text = String::new();

    for _ in 0..8 {
        let chunk = read_file_core(&base, "t.txt", offset, 1).unwrap();
        text.push_str(&chunk.content);
        match chunk.next_offset {
            Some(next) => {
                assert!(next > offset, "the offset must advance");
                offset = next;
            }
            None => break,
        }
    }

    assert_eq!(text, "añb");
}

#[test]
fn an_offset_inside_a_character_skips_to_the_next_one() {
    let (_dir, base) = base_with("añb".as_bytes());

    let chunk = read_file_core(&base, "t.txt", 2, 8).unwrap();

    assert_eq!(chunk.content, "b");
    assert!(!chunk.truncated);
}

#[test]
fn binary_data_is_still_not_text() {
    let (_dir, base) = base_with(&[0, 159, 146, 150]);

    let error = read_file_core(&base, "t.txt", 0, 16).unwrap_err();

    assert!(error.starts_with("not_text:"), "{error}");
}

#[test]
fn the_webview_save_has_no_size_limit() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let big = "x".repeat(WRITE_LIMIT_BYTES + 1);

    save_file_as_is(&base, "big.txt", &big).unwrap();

    assert_eq!(
        std::fs::metadata(base.join("big.txt")).unwrap().len(),
        big.len() as u64
    );
}

#[test]
fn the_webview_save_does_not_create_directories() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();

    let result = save_file_as_is(&base, "missing/a.txt", "x");

    assert!(result.is_err());
    assert!(!base.join("missing").exists());
}
