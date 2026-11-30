use super::wake_ready;
use crate::agents::state::TurnOwner;

const AGENT: i32 = 7;
const OTHER_GROUP: i32 = 8;
const SHELL: i32 = 100;

type Row = (Option<TurnOwner>, Option<i32>, Option<bool>, bool);

fn rows_where_wake_is_ready(has_process_groups: bool, rows: &[Row]) -> Vec<Row> {
    rows.iter()
        .filter(|(owner, fg, canonical, idle)| {
            wake_ready(owner.clone(), *fg, *canonical, *idle, has_process_groups)
        })
        .cloned()
        .collect()
}

#[test]
fn with_process_groups_only_the_turn_owner_in_the_foreground_in_raw_mode_while_idle_may_be_pasted()
{
    let owners = [
        None,
        Some(TurnOwner::Group(AGENT)),
        Some(TurnOwner::Completed),
    ];
    let foregrounds = [Some(SHELL), Some(AGENT), Some(OTHER_GROUP), None];
    let modes = [Some(true), Some(false), None];
    let mut rows: Vec<Row> = Vec::new();
    for owner in &owners {
        for fg in foregrounds {
            for canonical in modes {
                for idle in [true, false] {
                    rows.push((owner.clone(), fg, canonical, idle));
                }
            }
        }
    }
    assert_eq!(rows.len(), 3 * 4 * 3 * 2);

    let ready = rows_where_wake_is_ready(true, &rows);

    assert_eq!(
        ready,
        vec![(
            Some(TurnOwner::Group(AGENT)),
            Some(AGENT),
            Some(false),
            true
        )]
    );
}

#[test]
fn without_process_groups_only_the_completed_marker_with_an_unreadable_foreground_while_idle_may_be_pasted()
 {
    let owners = [None, Some(TurnOwner::Completed)];
    let foregrounds = [Some(AGENT), None];
    let mut rows: Vec<Row> = Vec::new();
    for owner in &owners {
        for fg in foregrounds {
            for idle in [true, false] {
                rows.push((owner.clone(), fg, None, idle));
            }
        }
    }

    let ready = rows_where_wake_is_ready(false, &rows);

    assert_eq!(ready, vec![(Some(TurnOwner::Completed), None, None, true)]);
}
