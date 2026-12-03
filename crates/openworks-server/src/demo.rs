use std::cell::RefCell;
use std::collections::HashMap;

/// How many requests one client may make in one window on the public demo.
pub struct Limit {
    most: u32,
    window: i64,
    seen: RefCell<HashMap<String, (i64, u32)>>,
}

impl Limit {
    /// Lets each client make `most` requests every `window` milliseconds.
    pub fn new(most: u32, window: i64) -> Self {
        Self {
            most,
            window,
            seen: RefCell::new(HashMap::new()),
        }
    }

    /// Counts a request from `client` at `now` (milliseconds); answers whether it is within the limit.
    pub fn allows(&self, client: &str, now: i64) -> bool {
        let mut seen = self.seen.borrow_mut();
        seen.retain(|_, (since, _)| now - *since < self.window);
        let (_, count) = seen.entry(client.to_owned()).or_insert((now, 0));
        *count = count.saturating_add(1);
        *count <= self.most
    }
}

#[cfg(test)]
mod tests {
    use super::Limit;

    #[test]
    fn a_burst_from_one_client_is_refused_until_its_window_ends() {
        let limit = Limit::new(3, 1000);

        let burst: Vec<bool> = (0..5).map(|at| limit.allows("1.2.3.4", at)).collect();

        assert_eq!(burst, [true, true, true, false, false]);
        assert!(limit.allows("5.6.7.8", 4));
        assert!(!limit.allows("1.2.3.4", 999));
        assert!(limit.allows("1.2.3.4", 1000));
    }
}
