use openworks_core::{Row, Value};

/// Whether a job of the org runs inside the board's window, as the board query asks it.
pub fn in_window(job: &Row, p: &[Value]) -> bool {
    let key = |value: &Value| format!("{value:?}");
    job[0] == p[0] && key(&job[8]) <= key(&p[2]) && key(&job[9]) >= key(&p[1])
}

/// Each booked day beside its seat, as the booked query answers it, where a hit picks the pair.
pub fn booked(days: &[Row], seats: &[Row], hit: impl Fn(&Row, &Row) -> bool) -> Vec<Row> {
    days.iter()
        .filter_map(|day| seats.iter().find(|seat| seat[..2] == day[..2]).map(|seat| (day, seat)))
        .filter(|(day, seat)| hit(day, seat))
        .map(|(day, seat)| vec![seat[1].clone(), seat[2].clone(), seat[4].clone(), day[2].clone()])
        .collect()
}
