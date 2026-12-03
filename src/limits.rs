//! Rate limits: token buckets per key, in a bounded table. Values follow Back on
//! Air's server (`tools/online/rdvd/limits.py`, MIT).

use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

const MAX_KEYS: usize = 4096;

/// `allow` spends tokens; a bucket holds `burst` of them and gains `rate` a second.
pub struct Buckets<K> {
    rate: f64,
    burst: f64,
    buckets: HashMap<K, (f64, Instant)>,
}

impl<K: Eq + Hash + Clone> Buckets<K> {
    pub fn new(rate: f64, burst: f64) -> Self {
        Buckets {
            rate,
            burst,
            buckets: HashMap::new(),
        }
    }

    pub fn allow(&mut self, key: &K, now: Instant) -> bool {
        self.spend(key, 1.0, now)
    }

    pub fn spend(&mut self, key: &K, cost: f64, now: Instant) -> bool {
        let (rate, burst) = (self.rate, self.burst);
        let refilled = |&(tokens, at): &(f64, Instant)| {
            burst.min(tokens + now.saturating_duration_since(at).as_secs_f64() * rate)
        };
        if self.buckets.len() >= MAX_KEYS && !self.buckets.contains_key(key) {
            // Forget those that have refilled, then if need be the oldest.
            self.buckets.retain(|_, bucket| refilled(bucket) < burst);
            if self.buckets.len() >= MAX_KEYS {
                let oldest = self.buckets.iter().min_by_key(|(_, b)| b.1);
                if let Some(oldest) = oldest.map(|(k, _)| k.clone()) {
                    self.buckets.remove(&oldest);
                }
            }
        }
        let tokens = self.buckets.get(key).map_or(burst, refilled);
        let allowed = tokens >= cost;
        let left = if allowed { tokens - cost } else { tokens };
        self.buckets.insert(key.clone(), (left, now));
        allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_burst_then_the_rate() {
        let mut limit = Buckets::new(1.0, 2.0);
        let now = Instant::now();
        assert!(limit.allow(&1, now) && limit.allow(&1, now));
        assert!(!limit.allow(&1, now));
        assert!(limit.allow(&2, now));
        assert!(limit.allow(&1, now + Duration::from_secs(1)));
    }
}
