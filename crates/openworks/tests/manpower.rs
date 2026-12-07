#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use openworks_core::{Asked, Id, RequestStatus, RequestStep};

#[test]
fn a_request_moves_only_as_its_statechart_draws() {
    use RequestStatus::{Approved, Declined, Draft, Submitted, Withdrawn};
    use RequestStep::{Approve, Decline, Edit, Submit, Withdraw};
    let drawn = [
        (Draft, Edit, Draft),
        (Draft, Submit, Submitted),
        (Submitted, Edit, Submitted),
        (Submitted, Approve, Approved),
        (Submitted, Decline, Declined),
        (Submitted, Withdraw, Withdrawn),
        (Declined, Edit, Submitted),
    ];
    for from in RequestStatus::ALL {
        assert_eq!(RequestStatus::named(from.name()), Some(from));
        assert_eq!(from.discards(), from == Draft, "{from:?}");
        for step in RequestStep::ALL {
            let to = drawn
                .iter()
                .find(|(f, s, _)| (*f, *s) == (from, step))
                .map(|(_, _, to)| *to);
            assert_eq!(from.after(step), to, "{from:?} {step:?}");
        }
    }
}

#[test]
fn a_line_asks_one_open_seat_a_head_or_one_named_worker() {
    let ada = Id("ada".to_owned());
    assert_eq!(Asked::Anyone(3).seats(), vec![None, None, None]);
    assert_eq!(Asked::Worker(ada.clone()).seats(), vec![Some(&ada)]);
}
