// The clock: injected so names and goldens repeat.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fmt;

/// A local calendar date and time, to the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalDateTime {
	/// The year, for example 2026.
	pub year: i32,
	/// 1 to 12.
	pub month: u8,
	/// 1 to 31.
	pub day: u8,
	/// 0 to 23.
	pub hour: u8,
	/// 0 to 59.
	pub minute: u8,
	/// 0 to 59.
	pub second: u8,
	/// Minutes east of UTC, when known. A PDF date carries it; the other formats have no place for it.
	pub utc_offset_minutes: Option<i16>,
}

impl LocalDateTime {
	/// A date and time from its parts.
	pub fn new(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Self {
		Self {
			year,
			month,
			day,
			hour,
			minute,
			second,
			utc_offset_minutes: None,
		}
	}

	/// `{date}`: ISO, `2026-12-12`.
	pub fn date_string(&self) -> String {
		format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
	}

	/// `{time}`: hours, minutes and seconds with hyphens, which file systems do not mind: `14-03-27`.
	pub fn time_string(&self) -> String {
		format!("{:02}-{:02}-{:02}", self.hour, self.minute, self.second)
	}

	/// The same moment with its offset from UTC in minutes.
	pub fn with_utc_offset_minutes(mut self, minutes: i16) -> Self {
		self.utc_offset_minutes = Some(minutes);
		self
	}

	/// The form TIFF's `DateTime` tag wants: `2026:12:12 14:03:27`.
	pub fn tiff_string(&self) -> String {
		format!(
			"{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
			self.year, self.month, self.day, self.hour, self.minute, self.second
		)
	}

	/// The form a PDF date wants, with no zone (local time): `D:20261212140327`.
	pub fn pdf_string(&self) -> String {
		format!(
			"D:{:04}{:02}{:02}{:02}{:02}{:02}",
			self.year, self.month, self.day, self.hour, self.minute, self.second
		)
	}
}

impl fmt::Display for LocalDateTime {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{} {}", self.date_string(), self.time_string())
	}
}

/// Where "now" comes from.
pub trait Clock {
	/// The local date and time.
	fn now(&self) -> LocalDateTime;
}

/// The system clock in the person's time zone.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
	fn now(&self) -> LocalDateTime {
		let now = jiff::Zoned::now();
		LocalDateTime::new(
			i32::from(now.year()),
			now.month() as u8,
			now.day() as u8,
			now.hour() as u8,
			now.minute() as u8,
			now.second() as u8,
		)
		.with_utc_offset_minutes((now.offset().seconds() / 60) as i16)
	}
}

/// A clock that always says the same moment, for tests and goldens.
#[derive(Clone, Copy, Debug)]
pub struct FixedClock(pub LocalDateTime);

impl Clock for FixedClock {
	fn now(&self) -> LocalDateTime {
		self.0
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn strings_are_padded() {
		let t = LocalDateTime::new(2026, 3, 4, 5, 6, 7);
		assert_eq!(t.date_string(), "2026-03-04");
		assert_eq!(t.time_string(), "05-06-07");
		assert_eq!(t.tiff_string(), "2026:03:04 05:06:07");
		assert_eq!(t.pdf_string(), "D:20260304050607");
	}

	#[test]
	fn system_clock_is_plausible() {
		let now = SystemClock.now();
		assert!(now.year >= 2026);
		assert!((1..=12).contains(&now.month));
	}
}
