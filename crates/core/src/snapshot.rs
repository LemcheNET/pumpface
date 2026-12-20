use std::collections::BTreeMap;

/// A local date and time, supplied by the caller so that drawing is repeatable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl DateTime {
    /// The English name of the weekday.
    pub fn weekday(&self) -> &'static str {
        // Sakamoto's method: 0 is Sunday.
        const OFFSETS: [u32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let month = self.month.clamp(1, 12);
        // 400 years is a whole number of weeks; adding it keeps year 0 in range.
        let y = u32::from(self.year) + 400 - u32::from(month < 3);
        let day =
            y + y / 4 - y / 100 + y / 400 + OFFSETS[usize::from(month) - 1] + u32::from(self.day);
        ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
            [(day % 7) as usize]
    }

    /// The English name of the month.
    pub fn month_name(&self) -> &'static str {
        [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ][usize::from(self.month.clamp(1, 12)) - 1]
    }
}

/// Everything that changes between two frames.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The time to show.
    pub time: DateTime,
    /// The current reading of each sensor. A sensor that is missing is drawn as a dash.
    pub values: BTreeMap<String, f64>,
    /// Past readings of each sensor, oldest first, for graphs.
    pub history: BTreeMap<String, Vec<f64>>,
}

impl Snapshot {
    /// The current reading, if there is a finite one.
    pub fn value(&self, sensor: &str) -> Option<f64> {
        self.values.get(sensor).copied().filter(|v| v.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays() {
        let on = |year, month, day| {
            DateTime { year, month, day, hour: 0, minute: 0, second: 0 }.weekday()
        };
        assert_eq!(on(2026, 12, 19), "Saturday");
        assert_eq!(on(2024, 2, 29), "Thursday");
        assert_eq!(on(2000, 1, 1), "Saturday");
    }
}
