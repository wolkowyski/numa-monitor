//! CPU use from two readings of accumulated counters.

/// Accumulated times of a CPU, in the units of the system: jiffies or 100 ns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

/// Percentage of use between two readings. `None` if no time went by or if the
/// counters went back (sleep, restart): never a false 0, NaN or a negative.
pub fn usage_pct(prev: CpuTimes, now: CpuTimes) -> Option<f32> {
    if now.total <= prev.total || now.busy < prev.busy {
        return None;
    }
    let d_total = (now.total - prev.total) as f64;
    let d_busy = (now.busy - prev.busy) as f64;
    Some((d_busy * 100.0 / d_total).clamp(0.0, 100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_between_two_readings() {
        let a = CpuTimes {
            busy: 100,
            total: 1000,
        };
        let b = CpuTimes {
            busy: 150,
            total: 1200,
        };
        assert_eq!(usage_pct(a, b), Some(25.0));
    }

    #[test]
    fn no_elapsed_time_is_none() {
        let a = CpuTimes {
            busy: 100,
            total: 1000,
        };
        assert_eq!(usage_pct(a, a), None);
    }

    #[test]
    fn counter_going_back_is_none() {
        let a = CpuTimes {
            busy: 100,
            total: 1000,
        };
        assert_eq!(
            usage_pct(
                a,
                CpuTimes {
                    busy: 50,
                    total: 900
                }
            ),
            None
        );
        assert_eq!(
            usage_pct(
                a,
                CpuTimes {
                    busy: 90,
                    total: 1100
                }
            ),
            None
        );
    }

    #[test]
    fn usage_is_capped_at_100() {
        let a = CpuTimes { busy: 0, total: 0 };
        assert_eq!(
            usage_pct(
                a,
                CpuTimes {
                    busy: 300,
                    total: 200
                }
            ),
            Some(100.0)
        );
    }
}
