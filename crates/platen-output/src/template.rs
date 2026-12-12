// The file name template: parse, validate and expand (PLT-12, ui.md "Naming").
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::clock::LocalDateTime;
use crate::error::TemplateError;

/// The template a new scanner starts with (PLT-12).
pub const DEFAULT_TEMPLATE: &str = "scan_{date}_{n}";

/// The longest file name, extension included, a template may make (ui.md "Validation").
pub const MAX_NAME_BYTES: usize = 200;

/// The longest the `{scanner}` token gets, in characters.
const MAX_SCANNER_CHARS: usize = 40;

/// The widest a number can print: a counter at the highest digit setting grown by wear, or an item number.
const MAX_NUMBER_CHARS: usize = 10;

/// The longest extension (`.tiff`, with the dot).
const MAX_EXTENSION_BYTES: usize = 5;

/// A word in braces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Token {
	/// Local date, ISO.
	Date,
	/// Local time with hyphens.
	Time,
	/// The counter, zero-padded to the Digits setting.
	N,
	/// The item's number within this scan.
	I,
	/// A short form of the scanner's model.
	Scanner,
	/// `photo` or `document`.
	Kind,
	/// The resolution.
	Dpi,
}

impl Token {
	/// Every token, in the order of the Insert menu.
	pub const ALL: [Token; 7] = [
		Token::Date,
		Token::Time,
		Token::N,
		Token::I,
		Token::Scanner,
		Token::Kind,
		Token::Dpi,
	];

	/// The word between the braces.
	pub fn name(self) -> &'static str {
		match self {
			Token::Date => "date",
			Token::Time => "time",
			Token::N => "n",
			Token::I => "i",
			Token::Scanner => "scanner",
			Token::Kind => "kind",
			Token::Dpi => "dpi",
		}
	}

	/// An example value, for the Insert menu (ui.md "Naming").
	pub fn example(self) -> &'static str {
		match self {
			Token::Date => "2026-12-12",
			Token::Time => "14-03-27",
			Token::N => "001",
			Token::I => "2",
			Token::Scanner => "MFC-L8610CDW",
			Token::Kind => "photo",
			Token::Dpi => "300",
		}
	}

	/// The token written with its braces, as the Insert menu inserts it.
	pub fn braced(self) -> String {
		format!("{{{}}}", self.name())
	}

	fn from_name(name: &str) -> Option<Token> {
		Token::ALL.into_iter().find(|t| t.name() == name)
	}

	/// The most characters the token can print.
	fn max_chars(self) -> usize {
		match self {
			Token::Date => 10,
			Token::Time => 8,
			Token::N | Token::I | Token::Dpi => MAX_NUMBER_CHARS,
			Token::Scanner => MAX_SCANNER_CHARS,
			Token::Kind => 8,
		}
	}
}

/// What kind of item a scan makes (`{kind}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	/// A photograph.
	Photo,
	/// A page of text.
	Document,
}

impl Kind {
	fn word(self) -> &'static str {
		match self {
			Kind::Photo => "photo",
			Kind::Document => "document",
		}
	}
}

/// The facts of one scan a name can use, apart from the counter and the item number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameContext {
	/// The moment the scan started (one moment for every file of the scan).
	pub now: LocalDateTime,
	/// The scanner's model, as the device names it; `{scanner}` shortens it.
	pub scanner: String,
	/// Photo or document.
	pub kind: Kind,
	/// The resolution in dpi.
	pub dpi: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
	Text(String),
	Token(Token),
}

/// A parsed, valid file name template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
	parts: Vec<Part>,
}

impl Default for Template {
	fn default() -> Self {
		Template::parse(DEFAULT_TEMPLATE).expect("the default template is valid")
	}
}

impl Template {
	/// Parses and validates a template: not empty, no path separator or control character, only known tokens, and no longest
	/// result over [`MAX_NAME_BYTES`].
	pub fn parse(text: &str) -> Result<Template, TemplateError> {
		if text.trim().is_empty() {
			return Err(TemplateError::Empty);
		}
		let mut parts = Vec::new();
		let mut literal = String::new();
		let mut chars = text.chars();
		while let Some(c) = chars.next() {
			match c {
				'/' | '\\' => return Err(TemplateError::PathSeparator { ch: c }),
				c if c.is_control() => return Err(TemplateError::ControlCharacter),
				'}' => return Err(TemplateError::StrayBrace),
				'{' => {
					let mut name = String::new();
					let mut closed = false;
					for c in chars.by_ref() {
						match c {
							'}' => {
								closed = true;
								break;
							}
							'{' => return Err(TemplateError::StrayBrace),
							'/' | '\\' => return Err(TemplateError::PathSeparator { ch: c }),
							c if c.is_control() => return Err(TemplateError::ControlCharacter),
							c => name.push(c),
						}
					}
					if !closed {
						return Err(TemplateError::StrayBrace);
					}
					let token = Token::from_name(&name)
						.ok_or(TemplateError::UnknownToken { name: name.clone() })?;
					if !literal.is_empty() {
						parts.push(Part::Text(std::mem::take(&mut literal)));
					}
					parts.push(Part::Token(token));
				}
				c => literal.push(c),
			}
		}
		if !literal.is_empty() {
			parts.push(Part::Text(literal));
		}
		let template = Template { parts };
		let bytes = template.longest_name_bytes();
		if bytes > MAX_NAME_BYTES {
			return Err(TemplateError::TooLong {
				bytes,
				limit: MAX_NAME_BYTES,
			});
		}
		Ok(template)
	}

	/// True when the template uses `token`.
	pub fn has(&self, token: Token) -> bool {
		self.parts.contains(&Part::Token(token))
	}

	/// The longest name this template can make with the longest extension and the `_{i}` suffix, in bytes. The check is on
	/// the template alone, so it does not change with the scanner.
	fn longest_name_bytes(&self) -> usize {
		let body: usize = self
			.parts
			.iter()
			.map(|p| match p {
				Part::Text(t) => t.len(),
				// A token prints ASCII, except `{scanner}`, which may print any letter at up to four bytes.
				Part::Token(Token::Scanner) => Token::Scanner.max_chars() * 4,
				Part::Token(t) => t.max_chars(),
			})
			.sum();
		let item_suffix = if self.has(Token::N) || self.has(Token::I) {
			0
		} else {
			1 + MAX_NUMBER_CHARS
		};
		body + item_suffix + MAX_EXTENSION_BYTES
	}

	/// The name without its extension, with the counter `n` padded to `digits` and the 1-based item number `item`.
	pub fn expand(&self, ctx: &NameContext, item: u32, n: u32, digits: usize) -> String {
		let mut out = String::new();
		for part in &self.parts {
			match part {
				Part::Text(t) => out.push_str(t),
				Part::Token(Token::Date) => out.push_str(&ctx.now.date_string()),
				Part::Token(Token::Time) => out.push_str(&ctx.now.time_string()),
				Part::Token(Token::N) => out.push_str(&format!("{n:0digits$}")),
				Part::Token(Token::I) => out.push_str(&item.to_string()),
				Part::Token(Token::Scanner) => out.push_str(&short_scanner(&ctx.scanner)),
				Part::Token(Token::Kind) => out.push_str(ctx.kind.word()),
				Part::Token(Token::Dpi) => out.push_str(&ctx.dpi.to_string()),
			}
		}
		out
	}
}

/// A short form of a scanner's model for `{scanner}`: letters, digits, `-`, `_` and `.` kept, anything else (blanks, slashes,
/// punctuation) becomes one hyphen, at most 40 characters, `scanner` when nothing is left.
pub fn short_scanner(model: &str) -> String {
	let mut out = String::new();
	for c in model.chars() {
		if c.is_alphanumeric() || matches!(c, '_' | '.') {
			out.push(c);
		} else if !out.ends_with('-') {
			out.push('-');
		}
	}
	let trimmed: String = out
		.trim_matches(|c| c == '-' || c == '.')
		.chars()
		.take(MAX_SCANNER_CHARS)
		.collect();
	let trimmed = trimmed.trim_end_matches('-');
	if trimmed.is_empty() {
		"scanner".to_owned()
	} else {
		trimmed.to_owned()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn ctx() -> NameContext {
		NameContext {
			now: LocalDateTime::new(2026, 12, 12, 14, 3, 27),
			scanner: "Brother MFC-L8610CDW".to_owned(),
			kind: Kind::Photo,
			dpi: 300,
		}
	}

	#[test]
	fn every_token_expands() {
		let table = [
			("{date}", "2026-12-12"),
			("{time}", "14-03-27"),
			("{n}", "007"),
			("{i}", "2"),
			("{scanner}", "Brother-MFC-L8610CDW"),
			("{kind}", "photo"),
			("{dpi}", "300"),
			("scan_{date}_{n}", "scan_2026-12-12_007"),
			("a {kind} at {dpi}dpi #{i}", "a photo at 300dpi #2"),
			("{n}{n}", "007007"),
			("no tokens at all", "no tokens at all"),
			("café {n}", "café 007"),
		];
		for (template, expected) in table {
			let t = Template::parse(template).unwrap_or_else(|e| panic!("{template}: {e}"));
			assert_eq!(t.expand(&ctx(), 2, 7, 3), expected, "{template}");
		}
	}

	#[test]
	fn the_insert_menu_lists_every_token_and_each_one_parses() {
		assert_eq!(Token::ALL.len(), 7);
		for token in Token::ALL {
			let t = Template::parse(&token.braced()).unwrap();
			assert!(t.has(token));
			assert!(!token.example().is_empty());
		}
	}

	#[test]
	fn the_counter_pads_to_the_digits_setting_and_grows_past_it() {
		let t = Template::parse("{n}").unwrap();
		assert_eq!(t.expand(&ctx(), 1, 5, 2), "05");
		assert_eq!(t.expand(&ctx(), 1, 5, 6), "000005");
		assert_eq!(t.expand(&ctx(), 1, 1234, 3), "1234");
	}

	#[test]
	fn invalid_input_is_refused_with_the_reason() {
		let table: [(&str, TemplateError); 10] = [
			("", TemplateError::Empty),
			("   ", TemplateError::Empty),
			("a/b", TemplateError::PathSeparator { ch: '/' }),
			("a\\b", TemplateError::PathSeparator { ch: '\\' }),
			("{da/te}", TemplateError::PathSeparator { ch: '/' }),
			("a\nb", TemplateError::ControlCharacter),
			("a\tb", TemplateError::ControlCharacter),
			(
				"{foo}",
				TemplateError::UnknownToken {
					name: "foo".to_owned(),
				},
			),
			("{date", TemplateError::StrayBrace),
			("a}b", TemplateError::StrayBrace),
		];
		for (template, expected) in table {
			assert_eq!(Template::parse(template), Err(expected), "{template:?}");
		}
		assert_eq!(Template::parse("{{date}"), Err(TemplateError::StrayBrace));
		// Tokens are case-sensitive and take no spaces.
		assert!(matches!(
			Template::parse("{Date}"),
			Err(TemplateError::UnknownToken { .. })
		));
		assert!(matches!(
			Template::parse("{ n }"),
			Err(TemplateError::UnknownToken { .. })
		));
	}

	#[test]
	fn the_unknown_token_message_names_the_word() {
		let err = Template::parse("{foo}").unwrap_err();
		assert_eq!(err.to_string(), "{foo} is not a token Platen knows");
	}

	#[test]
	fn the_length_limit_counts_the_longest_name_the_template_can_make() {
		// 180 letters, the `_{i}` suffix and `.tiff` fit in 200 bytes only up to a point.
		assert!(Template::parse(&"a".repeat(150)).is_ok());
		assert!(Template::parse(&"a".repeat(184)).is_ok());
		let err = Template::parse(&"a".repeat(190)).unwrap_err();
		assert!(matches!(err, TemplateError::TooLong { limit: 200, .. }));
		// Tokens count at their widest: a counter can print ten characters.
		assert!(Template::parse(&format!("{}{{n}}", "a".repeat(186))).is_err());
		// With `{n}` there is no `_{i}` suffix to leave room for.
		assert!(Template::parse(&format!("{}{{n}}", "a".repeat(180))).is_ok());
	}

	#[test]
	fn the_scanner_token_is_safe_and_short() {
		let table = [
			("Brother MFC-L8610CDW", "Brother-MFC-L8610CDW"),
			(
				"EPSON  Perfection/4490 Photo",
				"EPSON-Perfection-4490-Photo",
			),
			("   ", "scanner"),
			("", "scanner"),
			("../../etc", "etc"),
			("a\0b\nc", "a-b-c"),
			("HP LaserJet (M479)", "HP-LaserJet-M479"),
		];
		for (model, expected) in table {
			assert_eq!(short_scanner(model), expected, "{model:?}");
		}
		assert_eq!(short_scanner(&"x".repeat(100)).chars().count(), 40);
	}

	#[test]
	fn the_default_template_is_the_one_the_plan_names() {
		assert_eq!(DEFAULT_TEMPLATE, "scan_{date}_{n}");
		let t = Template::default();
		assert!(t.has(Token::Date) && t.has(Token::N) && !t.has(Token::I));
	}
}
