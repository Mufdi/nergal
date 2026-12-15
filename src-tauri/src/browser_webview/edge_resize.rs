const BAND: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// `Some(next)` only when the cursor must change, so a pointer moving along the page does
/// not reset the cursor the engine chose on every motion event.
pub fn cursor_change(previous: Option<Edge>, now: Option<Edge>) -> Option<Option<Edge>> {
    (previous != now).then_some(now)
}

pub fn edge_at(width: i32, height: i32, x: f64, y: f64) -> Option<Edge> {
    if width <= 2 * BAND || height <= 2 * BAND {
        return None;
    }
    let inside = x >= 0.0 && y >= 0.0 && x < f64::from(width) && y < f64::from(height);
    if !inside {
        return None;
    }
    let band = f64::from(BAND);
    let west = x < band;
    let east = x >= f64::from(width) - band;
    let north = y < band;
    let south = y >= f64::from(height) - band;
    match (north, south, west, east) {
        (true, _, true, _) => Some(Edge::NorthWest),
        (true, _, _, true) => Some(Edge::NorthEast),
        (_, true, true, _) => Some(Edge::SouthWest),
        (_, true, _, true) => Some(Edge::SouthEast),
        (true, ..) => Some(Edge::North),
        (_, true, ..) => Some(Edge::South),
        (_, _, true, _) => Some(Edge::West),
        (_, _, _, true) => Some(Edge::East),
        _ => None,
    }
}
