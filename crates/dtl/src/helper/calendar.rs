//! Turning milliseconds into dates, and dates into text.

const DAYS: [&str; 7] =
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = [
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
];

/// Milliseconds in a day.
pub const DAY: i64 = 86_400_000;

/// A moment as shown on a calendar and clock.
pub struct Date {
    time: i64,
    /// Minutes ahead of UTC.
    offset: i64,
    year: i64,
    month: i64,
    day: i64,
    /// From 0, with Sunday first.
    weekday: i64,
    /// From 0.
    day_of_year: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

impl Date {
    pub fn at(time: i64, offset: i64) -> Self {
        let local = time + offset * 60_000;
        let (days, clock) = (local.div_euclid(DAY), local.rem_euclid(DAY) / 1000);
        let (year, month, day) = date_of(days);
        Date {
            time,
            offset,
            year,
            month,
            day,
            weekday: (days + 4).rem_euclid(7),
            day_of_year: days - days_before(year, 1, 1),
            hour: clock / 3600,
            minute: clock / 60 % 60,
            second: clock % 60,
        }
    }

    /// The time of a date in UTC. Parts outside their usual range carry over,
    /// so month 13 is January of the next year.
    pub fn to_time([year, month, day]: [i64; 3], [h, m, s, ms]: [i64; 4]) -> Option<i64> {
        let small = [year, month, day, h, m, s, ms].iter().all(|part| part.abs() < 1_000_000_000);
        if !small || year.abs() > 270_000 || month.abs() > 100_000 {
            return None;
        }
        let (year, month) = (year + (month - 1).div_euclid(12), (month - 1).rem_euclid(12) + 1);
        let days = days_before(year, month, 1) + day - 1;
        Some(days * DAY + ((h * 60 + m) * 60 + s) * 1000 + ms)
    }

    /// Fills in a `strftime` format. `%-d` leaves out padding, `%_d` pads with
    /// spaces and `%0d` with zeros.
    pub fn format(&self, format: &str) -> String {
        let mut out = String::new();
        let mut chars = format.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let (mut padding, mut colon) = (None, false);
            for c in chars.by_ref() {
                match c {
                    '-' => padding = Some(""),
                    '_' => padding = Some(" "),
                    '0' => padding = Some("0"),
                    ':' => colon = true,
                    kind => {
                        out.push_str(&self.part(kind, padding, colon));
                        break;
                    }
                }
            }
        }
        out
    }

    fn part(&self, kind: char, padding: Option<&str>, colon: bool) -> String {
        let pad = |value: i64, default: &str| match (value, padding.unwrap_or(default)) {
            (0..=9, padding) => format!("{padding}{value}"),
            _ => value.to_string(),
        };
        let two = |value| pad(value, "0");
        let hour12 = (self.hour + 11) % 12 + 1;
        let (day, month) = (DAYS[self.weekday as usize], MONTHS[self.month as usize - 1]);
        let half = if self.hour < 12 { "AM" } else { "PM" };
        match kind {
            'A' => day.to_string(),
            'a' => day[..3].to_string(),
            'B' => month.to_string(),
            'b' | 'h' => month[..3].to_string(),
            'C' => two(self.year.div_euclid(100)),
            'c' => self.format("%a %b %d %X %Y"),
            'D' | 'x' => self.format("%m/%d/%y"),
            'd' => two(self.day),
            'e' => pad(self.day, " "),
            'F' => self.format("%Y-%m-%d"),
            'H' => two(self.hour),
            'I' => two(hour12),
            'j' => format!("{:03}", self.day_of_year + 1),
            'k' => pad(self.hour, " "),
            'L' => format!("{:03}", self.time.rem_euclid(1000)),
            'l' => pad(hour12, " "),
            'M' => two(self.minute),
            'm' => two(self.month),
            'n' => "\n".to_string(),
            'o' => format!("{}{}", self.day, ordinal(self.day)),
            'P' => half.to_lowercase(),
            'p' => half.to_string(),
            'R' => self.format("%H:%M"),
            'r' => self.format("%I:%M:%S %p"),
            'S' => two(self.second),
            's' => self.time.div_euclid(1000).to_string(),
            'T' | 'X' => self.format("%H:%M:%S"),
            't' => "\t".to_string(),
            'U' => two((self.day_of_year + 7 - self.weekday) / 7),
            'u' => (if self.weekday == 0 { 7 } else { self.weekday }).to_string(),
            'v' => self.format("%e-%b-%Y"),
            'W' => two((self.day_of_year + 7 - (self.weekday + 6) % 7) / 7),
            'w' => self.weekday.to_string(),
            'Y' => self.year.to_string(),
            'y' => format!("{:02}", self.year.rem_euclid(100)),
            'Z' if self.offset == 0 => "GMT".to_string(),
            'Z' | 'z' => {
                let sign = if self.offset < 0 { '-' } else { '+' };
                let (hours, minutes) = (self.offset.abs() / 60, self.offset.abs() % 60);
                format!("{sign}{hours:02}{}{minutes:02}", if colon { ":" } else { "" })
            }
            other => other.to_string(),
        }
    }
}

fn ordinal(day: i64) -> &'static str {
    match (day / 10, day % 10) {
        (1, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    }
}

/// Days from 1 January 1970 to a date. Counting years from March puts the leap
/// day last, which makes the months regular.
fn days_before(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
}

/// The year, month and day that are this many days after 1 January 1970.
fn date_of(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day_of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}
