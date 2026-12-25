use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use crate::error::{ApiError, ApiResult};

/// Fixed-window counter kept in memory.
pub struct Limiter {
    max: u32,
    window: Duration,
    hits: Mutex<HashMap<String, (Instant, u32)>>,
}

impl Limiter {
    pub fn new(max: u32, window: Duration) -> Self {
        Self { max, window, hits: Mutex::new(HashMap::new()) }
    }

    pub fn check(&self, key: &str) -> ApiResult<()> {
        let now = Instant::now();
        let mut hits = self.hits.lock().unwrap_or_else(PoisonError::into_inner);
        if hits.len() > 10_000 {
            hits.retain(|_, (start, _)| now.duration_since(*start) < self.window);
        }
        let entry = hits.entry(key.to_owned()).or_insert((now, 0));
        let elapsed = now.duration_since(entry.0);
        if elapsed >= self.window {
            *entry = (now, 0);
        }
        if entry.1 >= self.max {
            return Err(ApiError::rate_limited((self.window - elapsed).as_secs().max(1)));
        }
        entry.1 += 1;
        Ok(())
    }

    /// Give back one use, for an attempt that turned out to be right. It was counted
    /// first, so many guesses at the same moment can't slip through.
    pub fn give_back(&self, key: &str) {
        let mut hits = self.hits.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, uses)) = hits.get_mut(key) {
            *uses = uses.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_attempt_gives_back_only_its_own_use() {
        let limiter = Limiter::new(2, Duration::from_secs(60));
        limiter.give_back("a");
        assert!(limiter.check("a").is_ok());
        for _ in 0..5 {
            assert!(limiter.check("a").is_ok());
            limiter.give_back("a");
        }
        assert!(limiter.check("a").is_ok());
        assert!(limiter.check("a").is_err());
    }

    #[test]
    fn blocks_after_max_and_reopens() {
        let limiter = Limiter::new(2, Duration::from_millis(40));
        assert!(limiter.check("a").is_ok());
        assert!(limiter.check("a").is_ok());
        assert_eq!(limiter.check("a").unwrap_err().code, "rate_limited");
        assert!(limiter.check("b").is_ok());
        std::thread::sleep(Duration::from_millis(60));
        assert!(limiter.check("a").is_ok());
    }
}
