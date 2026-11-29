//! Bounded fend inline previews for a query-derived canvas-search result.
use std::time::{Duration, Instant};

struct Deadline(Instant);
impl fend_core::Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}

pub const RESULT_ID: &str = "calculation:answer";
const MAX_EXPRESSION_BYTES: usize = 512;

/// Let fend decide which results are suitable for a single-line live preview.
/// Each query is independent; assignments never leak into subsequent searches.
pub fn answer(query: &str) -> Option<String> {
    let deadline = Deadline(Instant::now() + Duration::from_millis(50));
    answer_with_interrupt(query, &deadline)
}

fn answer_with_interrupt(query: &str, interrupt: &impl fend_core::Interrupt) -> Option<String> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAX_EXPRESSION_BYTES {
        return None;
    }
    let context = fend_core::Context::new();
    let mut result = fend_core::evaluate_preview_with_interrupt(query, &context, interrupt);
    if result.output_is_empty() {
        // Keep the original numeric shorthand (`.5 + 2.`) as a fallback only.
        // Never rewrite valid fend syntax, quoted text, units or function names.
        if let Some(decimal) = decimal_shorthand(query) {
            result = fend_core::evaluate_preview_with_interrupt(&decimal, &context, interrupt);
        }
    }
    let text = result.get_main_result();
    // Preserve units, exact values, bases and approximation markers verbatim.
    // The displayed result is also the clipboard payload.
    (!result.output_is_empty()).then(|| text.to_owned())
}

fn decimal_shorthand(query: &str) -> Option<String> {
    if !query.contains('.')
        || !query
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || "eE.+-*/^%()×÷−".contains(c))
    {
        return None;
    }
    let mut normalized = String::new();
    let mut characters = query.chars().peekable();
    let mut previous_digit = false;
    while let Some(character) = characters.next() {
        if character == '.' && !previous_digit {
            normalized.push('0');
        }
        normalized.push(character);
        if character == '.' && !characters.peek().is_some_and(char::is_ascii_digit) {
            normalized.push('0');
        }
        previous_digit = character.is_ascii_digit();
    }
    Some(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Syntax/formatting checks must not depend on the runner being scheduled
    // within the live preview's wall-clock budget. Test interruption separately.
    struct Uninterrupted;
    impl fend_core::Interrupt for Uninterrupted {
        fn should_interrupt(&self) -> bool {
            false
        }
    }

    #[test]
    fn expired_deadline_suppresses_valid_calculations_and_decimal_fallback() {
        let deadline = Deadline(Instant::now());
        assert_eq!(answer_with_interrupt("2 + 3 * 4", &deadline), None);
        assert_eq!(answer_with_interrupt(".5 + 2.", &deadline), None);
    }

    #[test]
    fn inline_calculations_keep_fend_syntax_and_formatting() {
        for (expression, expected) in [
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4", "20"),
            ("7/2", "3.5"),
            ("8/2*2", "8"),
            ("10-3+2", "9"),
            ("-0+0", "0"),
            (".5 + 2.", "2.5"),
            ("1e-12 * 2", "0.000000000002"),
            ("10^20", "100000000000000000000"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("sqrt(81)", "9"),
            ("(2*3", "6"),
            ("0.1 + 0.2", "0.3"),
            ("1/3", "approx. 0.3333333333"),
            ("1/3 to fraction", "1/3"),
            ("1/3 to 15 sf", "approx. 0.333333333333333"),
            ("6 × 7", "42"),
            ("9 ÷ 2 − 1", "3.5"),
            ("5 ft to m", "1.524 m"),
            ("100°C to °F", "212 °F"),
            ("2 hours 30 minutes to minutes", "150 minutes"),
            ("255 to hex", "ff"),
            ("12 to binary", "1100"),
            ("5!", "120"),
            ("sqrt(-1)", "approx. 0 + i"),
            ("2^100", "1267650600228229401496703205376"),
            ("a = 2; 5a", "10"),
            ("a = 2", "2"),
            ("day_of_week of ('2020-05-08' to date)", "Friday"),
            ("'hello'", "hello"),
            ("'×.−'", "×.−"),
        ] {
            assert_eq!(
                answer_with_interrupt(expression, &Uninterrupted).as_deref(),
                Some(expected),
                "{expression}"
            );
        }
    }

    #[test]
    fn search_terms_errors_and_unsuitable_previews_have_no_answer() {
        for expression in [
            "",
            "Terminal",
            "123",
            "notes-2026",
            "2+",
            "1/0",
            "x+2",
            "roll d6",
            "1 USD to EUR",
            "'first\nsecond'",
            "2^1000",
            "a + 1",
        ] {
            assert_eq!(
                answer_with_interrupt(expression, &Uninterrupted),
                None,
                "{expression}"
            );
        }
        assert_eq!(answer(&"1+".repeat(MAX_EXPRESSION_BYTES)), None);
    }
}
