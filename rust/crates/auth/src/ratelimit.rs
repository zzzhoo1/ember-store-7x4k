//! Token-bucket rate limiter — per IP and per access key
//! One bucket per identity, refills at `rate` tokens/second up to `capacity`.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Instant,
};

#[derive(Debug)]
struct Bucket {
    tokens:     f64,
    capacity:   f64,
    rate:       f64,   // tokens per second
    last_check: Instant,
}

impl Bucket {
    fn new(capacity: f64, rate: f64) -> Self {
        Self { tokens: capacity, capacity, rate, last_check: Instant::now() }
    }

    /// Returns true if a request is allowed (consumes 1 token)
    fn allow(&mut self) -> bool {
        let now    = Instant::now();
        let delta  = now.duration_since(self.last_check).as_secs_f64();
        self.tokens = (self.tokens + delta * self.rate).min(self.capacity);
        self.last_check = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[derive(Clone)]
pub struct RateLimiter {
    buckets:  Arc<Mutex<HashMap<String, Bucket>>>,
    capacity: f64,
    rate:     f64,
}

impl RateLimiter {
    /// capacity = burst size, rate = sustained req/s per identity
    pub fn new(capacity: u32, rate_per_sec: f64) -> Self {
        Self {
            buckets:  Arc::new(Mutex::new(HashMap::new())),
            capacity: capacity as f64,
            rate:     rate_per_sec,
        }
    }

    pub fn allow(&self, identity: &str) -> bool {
        let mut map = self.buckets.lock().unwrap();
        let bucket  = map.entry(identity.to_string())
            .or_insert_with(|| Bucket::new(self.capacity, self.rate));
        bucket.allow()
    }

    /// Expose current token count for metrics
    pub fn tokens(&self, identity: &str) -> f64 {
        let map = self.buckets.lock().unwrap();
        map.get(identity).map(|b| b.tokens).unwrap_or(self.capacity)
    }

    /// Prune stale entries (call periodically to avoid unbounded growth)
    pub fn prune(&self, idle_secs: f64) {
        let mut map = self.buckets.lock().unwrap();
        map.retain(|_, b| b.last_check.elapsed().as_secs_f64() < idle_secs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_allows_then_throttles() {
        let rl = RateLimiter::new(3, 0.0); // 3 burst, 0 refill
        assert!(rl.allow("client-a"));
        assert!(rl.allow("client-a"));
        assert!(rl.allow("client-a"));
        assert!(!rl.allow("client-a")); // exhausted
        assert!(rl.allow("client-b")); // different identity still ok
    }
}
