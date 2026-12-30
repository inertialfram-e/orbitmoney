use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        if !(1..=12).contains(&month) {
            return None;
        }
        let max_d = days_in_month(year, month);
        if day == 0 || day > max_d {
            return None;
        }
        Some(Date { year, month, day })
    }

    /// Current UTC date derived from SystemTime
    pub fn today_utc() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        Self::from_epoch_days(secs.div_euclid(86_400))
    }

    pub fn now_iso8601() -> String {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let d = Self::from_epoch_days(secs.div_euclid(86_400));
        let rem = secs.rem_euclid(86_400);
        let h = rem / 3600;
        let m = (rem % 3600) / 60;
        let s = rem % 60;
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            d.year, d.month, d.day, h, m, s
        )
    }

    /// Howard Hinnant's exact civil-to-days algorithm (days since 1970-01-01)
    pub fn to_epoch_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = (y - era * 400) as u64;
        let m = self.month as i64;
        let doy = ((153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + self.day as i64 - 1) as u64;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    /// Howard Hinnant's exact days-to-civil algorithm
    pub fn from_epoch_days(z: i64) -> Self {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Date {
            year,
            month: m,
            day: d,
        }
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_epoch_days(self.to_epoch_days() + days)
    }

    pub fn days_since(self, earlier: Date) -> i64 {
        self.to_epoch_days() - earlier.to_epoch_days()
    }

    pub fn add_months(self, months: i32) -> Self {
        let total = self.year * 12 + (self.month as i32 - 1) + months;
        let y = total.div_euclid(12);
        let m = (total.rem_euclid(12) + 1) as u32;
        let d = self.day.min(days_in_month(y, m));
        Date {
            year: y,
            month: m,
            day: d,
        }
    }

    pub fn format_ymd(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn format_ym(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    pub fn month_short(self) -> &'static str {
        month_short_name(self.month)
    }

    pub fn month_long(self) -> &'static str {
        month_long_name(self.month)
    }

    pub fn parse_ymd(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.trim().split('-').collect();
        if parts.len() != 3 {
            return None;
        }
        let y = parts[0].parse::<i32>().ok()?;
        let m = parts[1].parse::<u32>().ok()?;
        let d = parts[2].get(0..2).unwrap_or(parts[2]).parse::<u32>().ok()?;
        Self::new(y, m, d)
    }

    /// Parses YYYY-MM-DD, MM/DD/YYYY, MM/DD/YY, YYYY/MM/DD, or OFX YYYYMMDD...
    pub fn parse_flexible(raw: &str) -> Option<Self> {
        let s = raw.trim().trim_matches('"');
        if let Some(d) = Self::parse_ymd(s) {
            return Some(d);
        }
        if s.contains('/') {
            let parts: Vec<&str> = s.split('/').collect();
            if parts.len() == 3 {
                let a = parts[0].parse::<i32>().ok()?;
                let b = parts[1].parse::<u32>().ok()?;
                let c = parts[2].split_whitespace().next()?.parse::<i32>().ok()?;
                if a < 0 || c < 0 {
                    return None;
                }
                if (1900..=9999).contains(&a) {
                    return Self::new(a, b, c as u32);
                }
                let year = if (0..=99).contains(&c) { 2000 + c } else { c };
                if !(1900..=9999).contains(&year) {
                    return None;
                }
                return Self::new(year, a as u32, b);
            }
        }
        // OFX date format: YYYYMMDD or YYYYMMDDHHMMSS[.XXX:tz]
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 8 {
            let y = digits[0..4].parse::<i32>().ok()?;
            let m = digits[4..6].parse::<u32>().ok()?;
            let d = digits[6..8].parse::<u32>().ok()?;
            return Self::new(y, m, d);
        }
        None
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn month_short_name(m: u32) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    }
}

pub fn month_long_name(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}
