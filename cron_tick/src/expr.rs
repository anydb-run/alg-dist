//! Pure-Rust 5-field and 6-field cron expression parser and next-fire calculator.
//!
//! Uses exact Gregorian civil-from-day / day-from-civil arithmetic without
//! external datetime crates.

use crate::error::{Error, Result};

const MAX_TZ_OFFSET_SEC: i32 = 14 * 3600;
const MIN_TZ_OFFSET_SEC: i32 = -12 * 3600;
const SEC_PER_DAY: i64 = 86_400;
const MAX_SEARCH_YEAR: i32 = 2200;
const ALL_WEEK: u8 = 0b0111_1111;

/// Parsed standard 5-field (`min hour dom month dow`) or 6-field (`sec min hour dom month dow`) cron expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpr {
  sec_mask: u64,
  min_mask: u64,
  hour_mask: u32,
  dom_mask: u32,
  month_mask: u16,
  dow_mask: u8,
  require_both_days: bool,
}

impl CronExpr {
  /// Validates a fixed offset before a schedule is stored or evaluated.
  pub fn validate_tz_offset(offset: i32) -> Result<()> {
    if !(MIN_TZ_OFFSET_SEC..=MAX_TZ_OFFSET_SEC).contains(&offset) {
      return Err(Error::InvalidTz);
    }
    Ok(())
  }

  /// Parses a 5-field, 6-field, or standard macro cron expression string.
  pub fn parse(raw: &str) -> Result<Self> {
    let expanded = expand_macro(raw.trim());
    let mut part_li = [""; 6];
    let mut len = 0_usize;
    for part in expanded.split_ascii_whitespace() {
      if len == 6 {
        return Err(Error::InvalidExpr(
          format!("expected 5 or 6 fields, got `{raw}`").into(),
        ));
      }
      part_li[len] = part;
      len += 1;
    }
    let (sec_str, min_str, hour_str, dom_str, month_str, dow_str) = match len {
      5 => (
        "0", part_li[0], part_li[1], part_li[2], part_li[3], part_li[4],
      ),
      6 => (
        part_li[0], part_li[1], part_li[2], part_li[3], part_li[4], part_li[5],
      ),
      _ => {
        return Err(Error::InvalidExpr(
          format!("expected 5 or 6 fields, got `{raw}`").into(),
        ));
      }
    };
    let sec_mask = parse_field(sec_str, 0, 59, false)?;
    let min_mask = parse_field(min_str, 0, 59, false)?;
    let hour_mask = parse_field(hour_str, 0, 23, false)? as u32;
    let dom_mask = parse_field(dom_str, 1, 31, false)? as u32;
    let month_mask = parse_field(month_str, 1, 12, false)? as u16;
    let dow_mask = parse_field(dow_str, 0, 7, true)? as u8;
    Ok(Self {
      sec_mask,
      min_mask,
      hour_mask,
      dom_mask,
      month_mask,
      dow_mask,
      // Vixie cron combines the fields by their leading syntax, including stepped stars.
      require_both_days: dom_str.starts_with('*') || dow_str.starts_with('*'),
    })
  }

  /// Computes the smallest Unix timestamp strictly greater than `after_unix_sec` matching this schedule.
  pub fn next_fire_sec(&self, after_unix_sec: i64, tz_offset_sec: i32) -> Result<i64> {
    Self::validate_tz_offset(tz_offset_sec)?;
    let start_local = after_unix_sec
      .checked_add(i64::from(tz_offset_sec))
      .and_then(|v| v.checked_add(1))
      .ok_or_else(|| Error::InvalidExpr(Box::from("timestamp overflow")))?;
    let (mut epoch_day, mut sod) = div_mod_floor(start_local, SEC_PER_DAY);
    let (mut year, mut month, mut day) = civil_from_epoch_day(epoch_day);
    let dom_only = self.require_both_days && self.dow_mask == ALL_WEEK;
    let mut dow = if dom_only {
      0
    } else {
      weekday_from_epoch_day(epoch_day)
    };
    let limit_year = year.saturating_add(28).max(MAX_SEARCH_YEAR);

    while year <= limit_year {
      if (self.month_mask & (1_u16 << month)) == 0 {
        (year, month) = self.next_matching_month(year, month);
        day = 1;
        sod = 0;
        epoch_day = epoch_day_from_civil(year, month, day);
        if !dom_only {
          dow = weekday_from_epoch_day(epoch_day);
        }
        continue;
      }

      let dim = month_day_count(year, month);
      if day > dim {
        (year, month) = self.next_matching_month(year, month + 1);
        day = 1;
        sod = 0;
        epoch_day = epoch_day_from_civil(year, month, day);
        if !dom_only {
          dow = weekday_from_epoch_day(epoch_day);
        }
        continue;
      }

      if dom_only {
        if (self.dom_mask & (1_u32 << day)) == 0 {
          let d_rem = self.dom_mask & (!0_u32 << day);
          let next_day = if d_rem == 0 {
            32
          } else {
            d_rem.trailing_zeros()
          };
          if next_day > dim {
            (year, month) = self.next_matching_month(year, month + 1);
            day = 1;
            sod = 0;
            epoch_day = epoch_day_from_civil(year, month, day);
            continue;
          }
          let delta = next_day - day;
          day = next_day;
          epoch_day += i64::from(delta);
          sod = 0;
        }
      } else if !self.day_matches(day, dow) {
        day += 1;
        epoch_day += 1;
        dow = if dow == 6 { 0 } else { dow + 1 };
        sod = 0;
        continue;
      }

      let sod_u32 = sod as u32;
      let hour = sod_u32 / 3600;
      let rem = sod_u32 - hour * 3600;
      let min = rem / 60;
      let sec = rem - min * 60;

      if let Some((h, m, s)) = self.find_time_in_day(hour, min, sec) {
        let local =
          epoch_day * SEC_PER_DAY + i64::from(h) * 3600 + i64::from(m) * 60 + i64::from(s);
        return Ok(local - i64::from(tz_offset_sec));
      }

      day += 1;
      epoch_day += 1;
      dow = if dow == 6 { 0 } else { dow + 1 };
      sod = 0;
    }

    Err(Error::InvalidExpr(Box::from(
      "no matching fire time within search horizon",
    )))
  }

  fn next_matching_month(&self, year: i32, from_month: u32) -> (i32, u32) {
    if from_month <= 12 {
      let m_rem = self.month_mask & (!0_u16 << from_month);
      if m_rem != 0 {
        return (year, m_rem.trailing_zeros());
      }
    }
    (year.saturating_add(1), self.month_mask.trailing_zeros())
  }

  fn day_matches(&self, dom: u32, dow: u8) -> bool {
    let dom_ok = (self.dom_mask & (1_u32 << dom)) != 0;
    let dow_ok = (self.dow_mask & (1_u8 << dow)) != 0;
    if self.require_both_days {
      dom_ok && dow_ok
    } else {
      dom_ok || dow_ok
    }
  }

  fn find_time_in_day(&self, start_h: u32, start_m: u32, start_s: u32) -> Option<(u32, u32, u32)> {
    let h_rem = self.hour_mask & (!0_u32 << start_h);
    if h_rem == 0 {
      return None;
    }
    let h0 = h_rem.trailing_zeros();
    if h0 == start_h {
      let m_rem = self.min_mask & (!0_u64 << start_m);
      if m_rem != 0 {
        let m0 = m_rem.trailing_zeros();
        if m0 == start_m {
          let s_rem = self.sec_mask & (!0_u64 << start_s);
          if s_rem != 0 {
            return Some((h0, m0, s_rem.trailing_zeros()));
          }
          let m_next = m_rem & !(1_u64 << m0);
          if m_next != 0 {
            return Some((h0, m_next.trailing_zeros(), self.sec_mask.trailing_zeros()));
          }
        } else {
          return Some((h0, m0, self.sec_mask.trailing_zeros()));
        }
      }
      let h_next = h_rem & !(1_u32 << h0);
      if h_next == 0 {
        return None;
      }
      return Some((
        h_next.trailing_zeros(),
        self.min_mask.trailing_zeros(),
        self.sec_mask.trailing_zeros(),
      ));
    }
    Some((
      h0,
      self.min_mask.trailing_zeros(),
      self.sec_mask.trailing_zeros(),
    ))
  }
}

fn expand_macro(raw: &str) -> &str {
  match raw {
    "@yearly" | "@annually" => "0 0 1 1 *",
    "@monthly" => "0 0 1 * *",
    "@weekly" => "0 0 * * 0",
    "@daily" | "@midnight" => "0 0 * * *",
    "@hourly" => "0 * * * *",
    _ => raw,
  }
}

fn parse_field(raw: &str, min: u32, max: u32, is_dow: bool) -> Result<u64> {
  if raw.is_empty() {
    return Err(Error::InvalidExpr(Box::from("empty cron field")));
  }
  if raw == "*" {
    return Ok(if is_dow {
      u64::from(ALL_WEEK)
    } else {
      (!0_u64 >> (63 - max)) ^ ((1_u64 << min) - 1)
    });
  }
  let mut mask = 0_u64;
  for part in raw.split(',') {
    let (range_part, step) = match part.split_once('/') {
      Some((lhs, rhs)) => {
        let s = parse_pos_u32(rhs, "bad step")?;
        if s == 0 {
          return Err(Error::InvalidExpr(Box::from("cron step cannot be 0")));
        }
        (lhs, s)
      }
      None => (part, 1),
    };
    let (lo, hi) = if range_part == "*" {
      (min, if is_dow { 6 } else { max })
    } else if let Some((a, b)) = range_part.split_once('-') {
      let lo = parse_num(a, min, max)?;
      let hi = parse_num(b, min, max)?;
      if lo > hi {
        return Err(Error::InvalidExpr(
          format!("descending range `{range_part}`").into(),
        ));
      }
      (lo, hi)
    } else {
      let v = parse_num(range_part, min, max)?;
      (v, if part.contains('/') { max } else { v })
    };
    let mut v = lo;
    while v <= hi {
      let bit = if is_dow && v == 7 { 0 } else { v };
      mask |= 1_u64 << bit;
      v = v.saturating_add(step);
    }
  }
  if mask == 0 {
    return Err(Error::InvalidExpr(format!("empty mask for `{raw}`").into()));
  }
  Ok(mask)
}

fn parse_pos_u32(raw: &str, kind: &str) -> Result<u32> {
  let byte_li = raw.as_bytes();
  if byte_li.is_empty() {
    return Err(Error::InvalidExpr(format!("{kind} `{raw}`").into()));
  }
  let mut v = 0_u32;
  for &b in byte_li {
    if !b.is_ascii_digit() {
      return Err(Error::InvalidExpr(format!("{kind} `{raw}`").into()));
    }
    v = v
      .checked_mul(10)
      .and_then(|n| n.checked_add(u32::from(b - b'0')))
      .ok_or_else(|| Error::InvalidExpr(format!("{kind} `{raw}`").into()))?;
  }
  Ok(v)
}

fn parse_num(raw: &str, min: u32, max: u32) -> Result<u32> {
  let v = parse_pos_u32(raw, "bad number")?;
  if v < min || v > max {
    return Err(Error::InvalidExpr(
      format!("value `{v}` outside [{min}, {max}]").into(),
    ));
  }
  Ok(v)
}

fn div_mod_floor(a: i64, b: i64) -> (i64, i64) {
  let q = a.div_euclid(b);
  let r = a.rem_euclid(b);
  (q, r)
}

/// Howard Hinnant's civil-from-day algorithm (days since 1970-01-01).
fn civil_from_epoch_day(z: i64) -> (i32, u32, u32) {
  let z = z + 719_468;
  let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
  let doe = (z - era * 146_097) as u64;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let y = yoe as i64 + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let m = if mp < 10 { mp + 3 } else { mp - 9 };
  let year = (y + i64::from(m <= 2)) as i32;
  (year, m as u32, d as u32)
}

/// Howard Hinnant's day-from-civil algorithm.
fn epoch_day_from_civil(y: i32, m: u32, d: u32) -> i64 {
  let y = i64::from(y) - i64::from(m <= 2);
  let era = if y >= 0 { y } else { y - 399 } / 400;
  let yoe = (y - era * 400) as u64;
  let m = u64::from(m);
  let d = u64::from(d);
  let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
  let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
  era * 146_097 + doe as i64 - 719_468
}

/// Returns day of week with `0 = Sunday .. 6 = Saturday`.
fn weekday_from_epoch_day(epoch_day: i64) -> u8 {
  (epoch_day + 4).rem_euclid(7) as u8
}

fn is_leap_year(year: i32) -> bool {
  (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn month_day_count(year: i32, month: u32) -> u32 {
  match month {
    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
    4 | 6 | 9 | 11 => 30,
    2 => {
      if is_leap_year(year) {
        29
      } else {
        28
      }
    }
    _ => 30,
  }
}
