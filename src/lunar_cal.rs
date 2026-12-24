use crate::config::{CalendarEvent, TodoItem};
use serde::{Deserialize, Serialize};

/// Compressed Chinese Lunar Calendar table for years 1900..=2100 (201 entries, ~800 bytes).
/// Bit layout per year:
/// - bits 0..3  (0x0000F): leap month number (1..=12), or 0 if no leap month
/// - bit  16    (0x10000): leap month length (1 = 30 days, 0 = 29 days)
/// - bits 4..15 (0x0FFF0): months 1..=12 lengths (bit 15 = month 1, bit 4 = month 12; 1 = 30d, 0 = 29d)
const LUNAR_INFO: [u32; 201] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2, // 1900-1909
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977, // 1910-1919
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970, // 1920-1929
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950, // 1930-1939
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557, // 1940-1949
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0, // 1950-1959
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0, // 1960-1969
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6, // 1970-1979
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570, // 1980-1989
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x05ac0, 0x0ab60, 0x096d5, 0x092e0, // 1990-1999
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5, // 2000-2009
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930, // 2010-2019
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530, // 2020-2029
    0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45, // 2030-2039
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0, // 2040-2049
    0x14b63, 0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0, // 2050-2059
    0x092e0, 0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4, // 2060-2069
    0x052d0, 0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0, // 2070-2079
    0x0b273, 0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d160, // 2080-2089
    0x0e968, 0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a2d0, 0x0d150, 0x0f252, // 2090-2099
    0x0d520, // 2100
];

const STEMS: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const BRANCHES: [&str; 12] = ["子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥"];
const ZODIACS: [&str; 12] = ["鼠", "牛", "虎", "兔", "龙", "蛇", "马", "羊", "猴", "鸡", "狗", "猪"];
const LUNAR_MONTHS: [&str; 12] = [
    "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月",
];
const LUNAR_DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十",
    "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
    "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];
const SOLAR_TERMS: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "惊蛰", "春分",
    "清明", "谷雨", "立夏", "小满", "芒种", "夏至",
    "小暑", "大暑", "立秋", "处暑", "白露", "秋分",
    "寒露", "霜降", "立冬", "小雪", "大雪", "冬至",
];
/// Minutes from 1900-01-06 02:05 UTC to each solar term in a tropical year (standard astronomical offsets).
const SOLAR_TERM_OFFSETS: [i64; 24] = [
    0, 21208, 42467, 63836, 85337, 107014, 128867, 150921, 173149, 195551, 218072, 240693,
    263343, 285989, 308563, 331033, 353350, 375494, 397447, 419210, 440795, 462224, 483532, 504758,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LunarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub is_leap: bool,
}

impl SolarDate {
    pub fn fmt_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn fmt_cn(self) -> String {
        format!("{}年{}月{}日", self.year, self.month, self.day)
    }

    pub fn fmt_md(self) -> String {
        format!("{}月{}日", self.month, self.day)
    }
}

impl LunarDate {
    pub fn month_cn(self) -> String {
        let base = LUNAR_MONTHS
            .get(self.month.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("正月");
        if self.is_leap {
            format!("闰{}", base)
        } else {
            base.to_string()
        }
    }

    pub fn day_cn(self) -> &'static str {
        LUNAR_DAYS
            .get(self.day.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("初一")
    }

    pub fn ganzhi(self) -> String {
        let idx = (self.year - 4).rem_euclid(60) as usize;
        format!("{}{}", STEMS[idx % 10], BRANCHES[idx % 12])
    }

    pub fn zodiac(self) -> &'static str {
        let idx = (self.year - 4).rem_euclid(12) as usize;
        ZODIACS[idx]
    }

    pub fn fmt_md_cn(self) -> String {
        format!("{}{}", self.month_cn(), self.day_cn())
    }

    pub fn fmt_full_cn(self) -> String {
        format!(
            "{}年 {}({})年 {}",
            self.year,
            self.ganzhi(),
            self.zodiac(),
            self.fmt_md_cn()
        )
    }
}

pub fn is_solar_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn solar_month_days(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_solar_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Converts civil Gregorian date to days since 1970-01-01 (Howard Hinnant's exact O(1) formula).
pub fn solar_to_days_since_unix(d: SolarDate) -> i64 {
    let y = d.year as i64 - if d.month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = d.month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d.day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

/// Converts days since 1970-01-01 back to civil Gregorian date.
pub fn days_since_unix_to_solar(z: i64) -> SolarDate {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    SolarDate {
        year,
        month: m as u8,
        day: d as u8,
    }
}

/// Day of week: 0 = Monday .. 6 = Sunday (Chinese standard Monday-first week).
pub fn weekday_mon0(d: SolarDate) -> u8 {
    // 1970-01-01 was Thursday (3 in Mon=0..Sun=6)
    (solar_to_days_since_unix(d) + 3).rem_euclid(7) as u8
}

/// Days between `from` and `to` (`to - from`).
pub fn days_between(from: SolarDate, to: SolarDate) -> i64 {
    solar_to_days_since_unix(to) - solar_to_days_since_unix(from)
}

const LUNAR_BASE_SOLAR: SolarDate = SolarDate {
    year: 1900,
    month: 1,
    day: 31,
};

pub fn lunar_leap_month(year: i32) -> u8 {
    if !(1900..=2100).contains(&year) {
        return 0;
    }
    (LUNAR_INFO[(year - 1900) as usize] & 0xF) as u8
}

pub fn lunar_leap_month_days(year: i32) -> u8 {
    if lunar_leap_month(year) == 0 {
        return 0;
    }
    if (LUNAR_INFO[(year - 1900) as usize] & 0x10000) != 0 {
        30
    } else {
        29
    }
}

pub fn lunar_month_days(year: i32, month: u8) -> u8 {
    if !(1900..=2100).contains(&year) || !(1..=12).contains(&month) {
        return 29;
    }
    let mask = 0x10000u32 >> (month as u32);
    if (LUNAR_INFO[(year - 1900) as usize] & mask) != 0 {
        30
    } else {
        29
    }
}

pub fn lunar_year_days(year: i32) -> i64 {
    if !(1900..=2100).contains(&year) {
        return 354;
    }
    let info = LUNAR_INFO[(year - 1900) as usize];
    let mut sum: i64 = 348; // 12 * 29
    let mut mask = 0x8000u32;
    while mask > 0x0008 {
        if (info & mask) != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    sum + lunar_leap_month_days(year) as i64
}

pub fn solar_to_lunar(d: SolarDate) -> Option<LunarDate> {
    if d.year < 1900 || d.year > 2100 {
        return None;
    }
    let mut offset = days_between(LUNAR_BASE_SOLAR, d);
    if offset < 0 {
        return None;
    }
    let mut ly = 1900i32;
    while ly <= 2100 {
        let yd = lunar_year_days(ly);
        if offset < yd {
            break;
        }
        offset -= yd;
        ly += 1;
    }
    if ly > 2100 {
        return None;
    }
    let leap = lunar_leap_month(ly);
    let mut is_leap = false;
    let mut lm = 1u8;
    while lm <= 12 {
        let md = if is_leap {
            lunar_leap_month_days(ly) as i64
        } else {
            lunar_month_days(ly, lm) as i64
        };
        if offset < md {
            break;
        }
        offset -= md;
        if leap > 0 && lm == leap && !is_leap {
            is_leap = true;
        } else {
            if is_leap {
                is_leap = false;
            }
            lm += 1;
        }
    }
    Some(LunarDate {
        year: ly,
        month: lm,
        day: (offset + 1) as u8,
        is_leap,
    })
}

/// Converts a Lunar date to Solar date. If `allow_fallback` is true, handles:
/// - missing leap month in target year (falls back to non-leap month of same number)
/// - 30th day in a 29-day small month (falls back to 29th)
/// Returns `(SolarDate, Option<String>)` where the optional note explains any fallback applied.
pub fn lunar_to_solar_with_fallback(
    l: LunarDate,
    allow_fallback: bool,
) -> Option<(SolarDate, Option<String>)> {
    if l.year < 1900 || l.year > 2100 || !(1..=12).contains(&l.month) || !(1..=30).contains(&l.day)
    {
        return None;
    }
    let leap = lunar_leap_month(l.year);
    let mut use_leap = l.is_leap;
    let mut notes: Vec<String> = Vec::new();
    if use_leap && leap != l.month {
        if !allow_fallback {
            return None;
        }
        use_leap = false;
        notes.push(format!(
            "{}年无闰{}，已按平月标注",
            l.year,
            LUNAR_MONTHS[(l.month - 1) as usize]
        ));
    }
    let max_day = if use_leap {
        lunar_leap_month_days(l.year)
    } else {
        lunar_month_days(l.year, l.month)
    };
    let use_day = if l.day > max_day {
        if !allow_fallback {
            return None;
        }
        notes.push(format!(
            "{}年该月为小月(29天)，已顺落至廿九",
            l.year
        ));
        max_day
    } else {
        l.day
    };

    let mut offset: i64 = 0;
    for y in 1900..l.year {
        offset += lunar_year_days(y);
    }
    for m in 1..l.month {
        offset += lunar_month_days(l.year, m) as i64;
        if leap > 0 && m == leap {
            offset += lunar_leap_month_days(l.year) as i64;
        }
    }
    if use_leap {
        offset += lunar_month_days(l.year, l.month) as i64;
    }
    offset += (use_day - 1) as i64;

    let base_unix = solar_to_days_since_unix(LUNAR_BASE_SOLAR);
    let solar = days_since_unix_to_solar(base_unix + offset);
    let note = if notes.is_empty() {
        None
    } else {
        Some(notes.join("；"))
    };
    Some((solar, note))
}

pub fn lunar_to_solar(l: LunarDate) -> Option<SolarDate> {
    lunar_to_solar_with_fallback(l, false).map(|(s, _)| s)
}

/// Returns the solar term name (`小寒`..`冬至`) if `d` falls on one.
pub fn solar_term_on(d: SolarDate) -> Option<&'static str> {
    if !(1900..=2100).contains(&d.year) {
        return None;
    }
    // Check the 2 solar terms that fall in `d.month` (index (month-1)*2 and (month-1)*2 + 1)
    let base_ms: i64 = -2208549300_000; // 1900-01-06 02:05:00 UTC in ms
    let tropical_ms: f64 = 31556925974.7;
    let idx0 = ((d.month as usize).saturating_sub(1)) * 2;
    for idx in [idx0, idx0 + 1] {
        if idx >= 24 {
            continue;
        }
        let ms = base_ms as f64
            + tropical_ms * (d.year - 1900) as f64
            + (SOLAR_TERM_OFFSETS[idx] as f64) * 60_000.0;
        // Convert UTC ms to Beijing time (UTC+8) day
        let cst_days = ((ms + 8.0 * 3600_000.0) / 86_400_000.0).floor() as i64;
        let term_date = days_since_unix_to_solar(cst_days);
        if term_date == d {
            return Some(SOLAR_TERMS[idx]);
        }
    }
    None
}

pub fn festival_on(solar: SolarDate, lunar: Option<LunarDate>) -> Option<&'static str> {
    if let Some(l) = lunar {
        if !l.is_leap {
            match (l.month, l.day) {
                (1, 1) => return Some("春节"),
                (1, 15) => return Some("元宵节"),
                (2, 2) => return Some("龙抬头"),
                (5, 5) => return Some("端午节"),
                (7, 7) => return Some("七夕"),
                (7, 15) => return Some("中元节"),
                (8, 15) => return Some("中秋节"),
                (9, 9) => return Some("重阳节"),
                (12, 8) => return Some("腊八节"),
                (12, 23) => return Some("北方小年"),
                (12, 24) => return Some("南方小年"),
                (12, d) if d == lunar_month_days(l.year, 12) => return Some("除夕"),
                _ => {}
            }
        }
    }
    match (solar.month, solar.day) {
        (1, 1) => Some("元旦"),
        (2, 14) => Some("情人节"),
        (3, 8) => Some("妇女节"),
        (4, 1) => Some("愚人节"),
        (5, 1) => Some("劳动节"),
        (5, 4) => Some("青年节"),
        (6, 1) => Some("儿童节"),
        (9, 10) => Some("教师节"),
        (10, 1) => Some("国庆节"),
        (12, 24) => Some("平安夜"),
        (12, 25) => Some("圣诞节"),
        _ => None,
    }
}

/// Parses an 18-digit Chinese ID number (extracting ONLY birth YYYYMMDD without storing the ID!),
/// an 8-digit compact date `YYYYMMDD`, or `YYYY-MM-DD` / `YYYY/MM/DD` / `YYYY.MM.DD`.
pub fn parse_id_or_date_input(raw: &str) -> Option<(i32, u8, u8, bool)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    // 18-digit Chinese ID card (last char may be X/x)
    if s.len() == 18
        && s.bytes().take(17).all(|b| b.is_ascii_digit())
        && (s.as_bytes()[17].is_ascii_digit() || matches!(s.as_bytes()[17], b'X' | b'x'))
    {
        let y: i32 = s[6..10].parse().ok()?;
        let m: u8 = s[10..12].parse().ok()?;
        let d: u8 = s[12..14].parse().ok()?;
        if (1900..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
            return Some((y, m, d, true));
        }
    }
    // 8-digit compact date YYYYMMDD
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        let y: i32 = s[0..4].parse().ok()?;
        let m: u8 = s[4..6].parse().ok()?;
        let d: u8 = s[6..8].parse().ok()?;
        if (1900..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
            return Some((y, m, d, false));
        }
    }
    // Separator-based YYYY-MM-DD / YYYY/MM/DD / YYYY.MM.DD / YYYY年M月D日
    let cleaned = s.replace(['年', '月', '/', '.'], "-").replace('日', "");
    let parts: Vec<&str> = cleaned.split('-').filter(|p| !p.trim().is_empty()).collect();
    if parts.len() == 3 {
        let y: i32 = parts[0].trim().parse().ok()?;
        let m: u8 = parts[1].trim().parse().ok()?;
        let d: u8 = parts[2].trim().parse().ok()?;
        if (1900..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
            return Some((y, m, d, false));
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedBirthOrigin {
    pub birth_solar: SolarDate,
    pub birth_lunar: LunarDate,
    pub birth_solar_str: String,
    pub birth_lunar_str: String,
    pub zodiac: String,
    pub fallback_note: Option<String>,
}

/// Resolves an event's original registered date (whether registered as Solar or Lunar on ID card)
/// into BOTH its exact birth Solar date and exact birth Lunar date.
pub fn resolve_event_origin(ev: &CalendarEvent) -> Option<ResolvedBirthOrigin> {
    if ev.input_calendar.eq_ignore_ascii_case("lunar") {
        let l = LunarDate {
            year: ev.orig_year,
            month: ev.orig_month,
            day: ev.orig_day,
            is_leap: ev.orig_is_leap,
        };
        let (s, note) = lunar_to_solar_with_fallback(l, true)?;
        let actual_l = solar_to_lunar(s).unwrap_or(l);
        Some(ResolvedBirthOrigin {
            birth_solar: s,
            birth_lunar: actual_l,
            birth_solar_str: s.fmt_iso(),
            birth_lunar_str: actual_l.fmt_full_cn(),
            zodiac: actual_l.zodiac().to_string(),
            fallback_note: note,
        })
    } else {
        let max_d = solar_month_days(ev.orig_year, ev.orig_month);
        let s = SolarDate {
            year: ev.orig_year,
            month: ev.orig_month,
            day: ev.orig_day.min(max_d).max(1),
        };
        let l = solar_to_lunar(s)?;
        Some(ResolvedBirthOrigin {
            birth_solar: s,
            birth_lunar: l,
            birth_solar_str: s.fmt_iso(),
            birth_lunar_str: l.fmt_full_cn(),
            zodiac: l.zodiac().to_string(),
            fallback_note: None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedOccurrence {
    pub event_id: String,
    pub name: String,
    pub kind: String,
    pub occ_calendar: String,      // "lunar" | "solar"
    pub solar_date: SolarDate,
    pub solar_iso: String,
    pub solar_md: String,
    pub lunar_date: LunarDate,
    pub lunar_md: String,
    pub days_until: i64,
    pub age_turning: Option<i32>,  // 周岁
    pub nominal_age: Option<i32>,  // 虚岁
    pub birth_solar_str: String,
    pub birth_lunar_str: String,
    pub zodiac: String,
    pub input_calendar: String,
    pub remind_days: u8,
    pub note: String,
    pub fallback_note: Option<String>,
}

fn project_solar_in_year(origin: &ResolvedBirthOrigin, year: i32) -> (SolarDate, Option<String>) {
    let max_d = solar_month_days(year, origin.birth_solar.month);
    if origin.birth_solar.day > max_d {
        (
            SolarDate {
                year,
                month: origin.birth_solar.month,
                day: max_d,
            },
            Some(format!("{}年非闰年，2月29日已顺落至2月28日", year)),
        )
    } else {
        (
            SolarDate {
                year,
                month: origin.birth_solar.month,
                day: origin.birth_solar.day,
            },
            None,
        )
    }
}

/// Returns all calendar occurrences of `ev` whose solar date falls inside `target_year` (0, 1, or 2 entries).
pub fn project_event_in_solar_year(
    ev: &CalendarEvent,
    target_year: i32,
    today: SolarDate,
) -> Vec<ProjectedOccurrence> {
    let Some(origin) = resolve_event_origin(ev) else {
        return Vec::new();
    };
    let want_lunar = ev.celebrate_mode == "lunar" || ev.celebrate_mode == "both";
    let want_solar = ev.celebrate_mode == "solar" || ev.celebrate_mode == "both";
    let mut out = Vec::new();

    if want_lunar {
        // A lunar date in lunar_year (target_year - 1) can land in Jan/Feb of target_year (e.g. 腊月),
        // and lunar_year == target_year lands in Feb..Dec of target_year!
        for ly in [target_year - 1, target_year] {
            let l_target = LunarDate {
                year: ly,
                month: origin.birth_lunar.month,
                day: origin.birth_lunar.day,
                is_leap: origin.birth_lunar.is_leap,
            };
            if let Some((sd, fb)) = lunar_to_solar_with_fallback(l_target, true) {
                if sd.year == target_year {
                    let actual_l = solar_to_lunar(sd).unwrap_or(l_target);
                    let age = if ev.kind == "birthday" {
                        Some((ly - origin.birth_lunar.year).max(0))
                    } else {
                        Some((ly - origin.birth_lunar.year).max(0))
                    };
                    let nominal = age.map(|a| a + 1);
                    out.push(ProjectedOccurrence {
                        event_id: ev.id.clone(),
                        name: ev.name.clone(),
                        kind: ev.kind.clone(),
                        occ_calendar: "lunar".to_string(),
                        solar_date: sd,
                        solar_iso: sd.fmt_iso(),
                        solar_md: sd.fmt_md(),
                        lunar_date: actual_l,
                        lunar_md: actual_l.fmt_md_cn(),
                        days_until: days_between(today, sd),
                        age_turning: age,
                        nominal_age: nominal,
                        birth_solar_str: origin.birth_solar_str.clone(),
                        birth_lunar_str: origin.birth_lunar_str.clone(),
                        zodiac: origin.zodiac.clone(),
                        input_calendar: ev.input_calendar.clone(),
                        remind_days: ev.remind_days,
                        note: ev.note.clone(),
                        fallback_note: fb,
                    });
                }
            }
        }
    }

    if want_solar {
        let (sd, fb) = project_solar_in_year(&origin, target_year);
        let ld = solar_to_lunar(sd).unwrap_or(LunarDate {
            year: target_year,
            month: 1,
            day: 1,
            is_leap: false,
        });
        let age = Some((target_year - origin.birth_solar.year).max(0));
        let nominal = age.map(|a| a + 1);
        out.push(ProjectedOccurrence {
            event_id: ev.id.clone(),
            name: ev.name.clone(),
            kind: ev.kind.clone(),
            occ_calendar: "solar".to_string(),
            solar_date: sd,
            solar_iso: sd.fmt_iso(),
            solar_md: sd.fmt_md(),
            lunar_date: ld,
            lunar_md: ld.fmt_md_cn(),
            days_until: days_between(today, sd),
            age_turning: age,
            nominal_age: nominal,
            birth_solar_str: origin.birth_solar_str.clone(),
            birth_lunar_str: origin.birth_lunar_str.clone(),
            zodiac: origin.zodiac.clone(),
            input_calendar: ev.input_calendar.clone(),
            remind_days: ev.remind_days,
            note: ev.note.clone(),
            fallback_note: fb,
        });
    }

    out
}

/// Computes the next upcoming occurrence (`days_until >= 0`) for every saved event, sorted soonest first!
pub fn build_upcoming_occurrences(
    events: &[CalendarEvent],
    today: SolarDate,
) -> Vec<ProjectedOccurrence> {
    let mut out = Vec::new();
    for ev in events {
        let mut cands = project_event_in_solar_year(ev, today.year, today);
        cands.extend(project_event_in_solar_year(ev, today.year + 1, today));
        // For "both" mode, keep the next upcoming lunar AND next upcoming solar separately
        let modes: &[&str] = if ev.celebrate_mode == "both" {
            &["lunar", "solar"]
        } else if ev.celebrate_mode == "solar" {
            &["solar"]
        } else {
            &["lunar"]
        };
        for &m in modes {
            if let Some(best) = cands
                .iter()
                .filter(|c| c.occ_calendar == m && c.days_until >= 0)
                .min_by_key(|c| c.days_until)
            {
                out.push(best.clone());
            }
        }
    }
    out.sort_by_key(|o| (o.days_until, o.name.clone()));
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarDayCell {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub iso: String,
    pub in_month: bool,
    pub is_today: bool,
    pub is_weekend: bool,
    pub lunar_short: String,
    pub lunar_full: String,
    pub solar_term: Option<String>,
    pub festival: Option<String>,
    pub events: Vec<ProjectedOccurrence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarMonthView {
    pub year: i32,
    pub month: u8,
    pub today_iso: String,
    pub today_lunar_full: String,
    pub header_ganzhi: String,
    pub cells: Vec<CalendarDayCell>,
    pub upcoming: Vec<ProjectedOccurrence>,
}

pub fn build_calendar_month_view(
    year: i32,
    month: u8,
    today: SolarDate,
    events: &[CalendarEvent],
) -> CalendarMonthView {
    let first = SolarDate { year, month, day: 1 };
    let start_offset = weekday_mon0(first) as i64;
    let first_unix = solar_to_days_since_unix(first);
    let grid_start_unix = first_unix - start_offset;

    // Collect occurrences for years touched by the 42-day grid (handles Dec->Jan & Jan->Dec)
    let mut occs: Vec<ProjectedOccurrence> = Vec::new();
    let mut touched_years = vec![year];
    if month == 1 {
        touched_years.push(year - 1);
    }
    if month == 12 {
        touched_years.push(year + 1);
    }
    for &ty in &touched_years {
        for ev in events {
            occs.extend(project_event_in_solar_year(ev, ty, today));
        }
    }

    let mut cells = Vec::with_capacity(42);
    for i in 0..42i64 {
        let d = days_since_unix_to_solar(grid_start_unix + i);
        let lunar = solar_to_lunar(d);
        let fest = festival_on(d, lunar).map(|s| s.to_string());
        let term = solar_term_on(d).map(|s| s.to_string());
        let lunar_short = if let Some(l) = lunar {
            if l.day == 1 {
                l.month_cn()
            } else {
                l.day_cn().to_string()
            }
        } else {
            String::new()
        };
        let lunar_full = lunar.map(|l| l.fmt_full_cn()).unwrap_or_default();
        let day_events: Vec<ProjectedOccurrence> = occs
            .iter()
            .filter(|o| o.solar_date == d)
            .cloned()
            .collect();
        let wd = weekday_mon0(d);
        cells.push(CalendarDayCell {
            year: d.year,
            month: d.month,
            day: d.day,
            iso: d.fmt_iso(),
            in_month: d.year == year && d.month == month,
            is_today: d == today,
            is_weekend: wd >= 5,
            lunar_short,
            lunar_full,
            solar_term: term,
            festival: fest,
            events: day_events,
        });
    }

    let mid_lunar = solar_to_lunar(SolarDate {
        year,
        month,
        day: 15,
    });
    let header_ganzhi = mid_lunar
        .map(|l| format!("{}({})年", l.ganzhi(), l.zodiac()))
        .unwrap_or_default();
    let today_lunar_full = solar_to_lunar(today)
        .map(|l| l.fmt_full_cn())
        .unwrap_or_default();
    let upcoming = build_upcoming_occurrences(events, today);

    CalendarMonthView {
        year,
        month,
        today_iso: today.fmt_iso(),
        today_lunar_full,
        header_ganzhi,
        cells,
        upcoming,
    }
}

/// Syncs upcoming birthday/anniversary advance reminders (`0 <= days_until <= remind_days`)
/// into `todos` (for Top-Right floating HUD + Todo drawer), deduplicated by occurrence date.
/// Returns `true` if `todos` changed.
pub fn sync_calendar_reminders_to_todos(
    events: &[CalendarEvent],
    todos: &mut Vec<TodoItem>,
    today: SolarDate,
    now_epoch: u64,
) -> bool {
    let upcoming = build_upcoming_occurrences(events, today);
    let mut changed = false;

    for occ in upcoming {
        if occ.days_until < 0 || occ.days_until > occ.remind_days as i64 {
            continue;
        }
        let rem_id = format!("calrem-{}-{}-{}", occ.event_id, occ.occ_calendar, occ.solar_iso);
        let cal_tag = if occ.occ_calendar == "lunar" {
            "农历"
        } else {
            "公历"
        };
        let kind_label = match occ.kind.as_str() {
            "anniversary" => "纪念日",
            "event" => "日程",
            _ => "生日",
        };
        let age_part = if occ.kind == "birthday" {
            occ.age_turning
                .filter(|&a| a > 0)
                .map(|a| format!(" · {}周岁", a))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let text = if occ.days_until == 0 {
            format!(
                "🎂 今天是「{}」{}{}{}（{} / {}）",
                occ.name, cal_tag, kind_label, age_part, occ.solar_md, occ.lunar_md
            )
        } else if occ.days_until == 1 {
            format!(
                "🎂 明天「{}」{}{}{}（{} / {}）",
                occ.name, cal_tag, kind_label, age_part, occ.solar_md, occ.lunar_md
            )
        } else {
            format!(
                "🎂 还有{}天「{}」{}{}{}（{} / {}）",
                occ.days_until, occ.name, cal_tag, kind_label, age_part, occ.solar_md, occ.lunar_md
            )
        };

        if let Some(existing) = todos.iter_mut().find(|t| t.id == rem_id) {
            if !existing.done && existing.text != text {
                existing.text = text;
                changed = true;
            }
        } else {
            todos.insert(
                0,
                TodoItem {
                    id: rem_id,
                    text,
                    done: false,
                    created_at: now_epoch,
                },
            );
            changed = true;
        }
    }

    changed
}

/// Returns today's local civil `SolarDate` using Windows `GetLocalTime`.
pub fn local_solar_today() -> SolarDate {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lp: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin::default();
    unsafe { GetLocalTime(&mut st) };
    SolarDate {
        year: st.year as i32,
        month: st.month.clamp(1, 12) as u8,
        day: st.day.clamp(1, 31) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authoritative_spring_festivals_and_leap_months_match_exact_dates() {
        // 2024-02-10 = 甲辰龙年正月初一
        let l2024 = solar_to_lunar(SolarDate { year: 2024, month: 2, day: 10 }).unwrap();
        assert_eq!(l2024, LunarDate { year: 2024, month: 1, day: 1, is_leap: false });
        assert_eq!(l2024.ganzhi(), "甲辰");
        assert_eq!(l2024.zodiac(), "龙");

        // 2025-01-29 = 乙巳蛇年正月初一
        let l2025 = solar_to_lunar(SolarDate { year: 2025, month: 1, day: 29 }).unwrap();
        assert_eq!(l2025, LunarDate { year: 2025, month: 1, day: 1, is_leap: false });
        // 2025 has leap 6th month: 2025-07-25 = 闰六月初一
        assert_eq!(lunar_leap_month(2025), 6);
        let l2025_leap = solar_to_lunar(SolarDate { year: 2025, month: 7, day: 25 }).unwrap();
        assert_eq!(l2025_leap, LunarDate { year: 2025, month: 6, day: 1, is_leap: true });
        assert_eq!(lunar_to_solar(l2025_leap), Some(SolarDate { year: 2025, month: 7, day: 25 }));

        // 2026-02-17 = 丙午马年正月初一; 2026-06-19 = 端午节; 2026-09-25 = 中秋节
        let l2026 = solar_to_lunar(SolarDate { year: 2026, month: 2, day: 17 }).unwrap();
        assert_eq!(l2026, LunarDate { year: 2026, month: 1, day: 1, is_leap: false });
        assert_eq!(l2026.ganzhi(), "丙午");
        assert_eq!(l2026.zodiac(), "马");

        let dw2026 = solar_to_lunar(SolarDate { year: 2026, month: 6, day: 19 }).unwrap();
        assert_eq!(dw2026, LunarDate { year: 2026, month: 5, day: 5, is_leap: false });
        assert_eq!(festival_on(SolarDate { year: 2026, month: 6, day: 19 }, Some(dw2026)), Some("端午节"));

        let zq2026 = solar_to_lunar(SolarDate { year: 2026, month: 9, day: 25 }).unwrap();
        assert_eq!(zq2026, LunarDate { year: 2026, month: 8, day: 15, is_leap: false });
        assert_eq!(festival_on(SolarDate { year: 2026, month: 9, day: 25 }, Some(zq2026)), Some("中秋节"));
    }

    #[test]
    fn solar_lunar_roundtrip_is_lossless_across_sampled_century() {
        for year in (1950..=2050).step_by(7) {
            for month in [1u8, 4, 7, 10, 12] {
                let s = SolarDate { year, month, day: 15 };
                let l = solar_to_lunar(s).expect("solar_to_lunar failed");
                let back = lunar_to_solar(l).expect("lunar_to_solar failed");
                assert_eq!(back, s, "roundtrip mismatch for {:?} -> {:?}", s, l);
            }
        }
    }

    #[test]
    fn id_card_date_parser_extracts_birthdate_without_storing_id_and_projects_this_year() {
        assert_eq!(parse_id_or_date_input("11010119980512123X"), Some((1998, 5, 12, true)));
        assert_eq!(parse_id_or_date_input("19980512"), Some((1998, 5, 12, false)));
        assert_eq!(parse_id_or_date_input("1972-08-15"), Some((1972, 8, 15, false)));

        // Case: ID card registered LUNAR 1972-08-15, celebrated on LUNAR birthday!
        let ev = CalendarEvent {
            id: "cal-mom".into(),
            name: "老妈".into(),
            kind: "birthday".into(),
            input_calendar: "lunar".into(),
            celebrate_mode: "both".into(),
            orig_year: 1972,
            orig_month: 8,
            orig_day: 15,
            orig_is_leap: false,
            remind_days: 3,
            note: String::new(),
        };
        let origin = resolve_event_origin(&ev).unwrap();
        // 1972-08-15 lunar = 1972-09-22 solar!
        assert_eq!(origin.birth_solar, SolarDate { year: 1972, month: 9, day: 22 });
        assert_eq!(origin.birth_lunar.month, 8);
        assert_eq!(origin.birth_lunar.day, 15);

        let today = SolarDate { year: 2026, month: 9, day: 23 };
        let occs = project_event_in_solar_year(&ev, 2026, today);
        assert_eq!(occs.len(), 2);
        let lunar_occ = occs.iter().find(|o| o.occ_calendar == "lunar").unwrap();
        assert_eq!(lunar_occ.solar_date, SolarDate { year: 2026, month: 9, day: 25 });
        assert_eq!(lunar_occ.days_until, 2);
        assert_eq!(lunar_occ.age_turning, Some(54));

        // Advance reminder triggers within 3 days and deduplicates!
        let mut todos = Vec::new();
        assert!(sync_calendar_reminders_to_todos(&[ev.clone()], &mut todos, today, 1000));
        assert_eq!(todos.len(), 1);
        assert!(todos[0].text.contains("还有2天"));
        assert!(todos[0].text.contains("老妈"));
        assert!(!sync_calendar_reminders_to_todos(&[ev], &mut todos, today, 1001));
    }

    #[test]
    fn leap_month_birthday_falls_back_gracefully_in_non_leap_year() {
        let l = LunarDate { year: 2026, month: 6, day: 15, is_leap: true };
        let (s, note) = lunar_to_solar_with_fallback(l, true).unwrap();
        assert_eq!(solar_to_lunar(s).unwrap(), LunarDate { year: 2026, month: 6, day: 15, is_leap: false });
        assert!(note.unwrap().contains("无闰六月"));
    }
}
