const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY: u64 = 24 * SECONDS_PER_HOUR;

pub(super) fn clock_time(unix_seconds: u64) -> String {
    let of_day = unix_seconds % SECONDS_PER_DAY;
    format!(
        "{:02}:{:02}:{:02}",
        of_day / SECONDS_PER_HOUR,
        of_day % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
        of_day % SECONDS_PER_MINUTE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_seconds_read_as_the_utc_time_of_day() {
        assert_eq!(clock_time(0), "00:00:00");
        assert_eq!(clock_time(1_766_066_705), "14:05:05");
        assert_eq!(clock_time(SECONDS_PER_DAY - 1), "23:59:59");
    }
}
