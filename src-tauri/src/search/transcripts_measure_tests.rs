//! Run by hand on a real transcripts folder. It prints counts and seconds only, never text, paths
//! or values, and every panic message here is fixed for the same reason.

use std::cell::Cell;
use std::time::Instant;

use super::{TranscriptRequest, search};
use crate::search::inspect_transcript;

#[test]
#[ignore = "reads the folder named by NERGAL_MEASURE_TRANSCRIPTS"]
fn measure_the_transcript_search() {
    let Some(root) = std::env::var_os("NERGAL_MEASURE_TRANSCRIPTS") else {
        println!("NERGAL_MEASURE_TRANSCRIPTS is not set");
        return;
    };
    let query = std::env::var("NERGAL_MEASURE_QUERY").unwrap_or_else(|_| "the".to_string());
    let mut request = TranscriptRequest::new(root.into(), &query);
    request.window_days = 365;

    let withheld = Cell::new(0usize);
    let inspected = Cell::new(0usize);
    let started = Instant::now();
    let found = search(&request, &|| false, &|text| {
        inspected.set(inspected.get() + 1);
        let found = inspect_transcript(text)?;
        if !found.is_empty() {
            withheld.set(withheld.get() + 1);
        }
        Ok(found)
    });
    let seconds = started.elapsed().as_secs_f64();
    let Ok(found) = found else {
        panic!("the search failed");
    };

    println!("seconds: {seconds:.1}");
    println!(
        "conversations: {} of {}",
        found["searched"], found["eligible"]
    );
    println!("matches: {}", found["total"]);
    println!("messages masked and inspected: {}", inspected.get());
    println!("messages with a detector finding: {}", withheld.get());
}
