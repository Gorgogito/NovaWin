//! Dates as the reader writes them. Programs store and compare "2026-12-24 19:13" and show it through `shown`.
use crate::Lang;

/// `iso` ("2026-12-24", with or without a time after it) as `lang` writes dates: "24/12/2026 19:13" in Spanish,
/// unchanged in the other languages. A text that does not start with a date stays as it is.
pub fn shown(lang: Lang, iso: &str) -> String {
    if lang != Lang::Es { return iso.into(); }
    let Some((date, rest)) = iso.split_at_checked(10) else { return iso.into() };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    match date.split('-').collect::<Vec<_>>()[..] {
        [y, m, d] if y.len() == 4 && m.len() == 2 && digits(y) && digits(m) && digits(d) => format!("{d}/{m}/{y}{rest}"),
        _ => iso.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_puts_the_day_first_and_keeps_the_time() {
        assert_eq!(shown(Lang::Es, "2026-12-24"), "24/12/2026");
        assert_eq!(shown(Lang::Es, "2026-12-24 19:13:43"), "24/12/2026 19:13:43");
        assert_eq!(shown(Lang::En, "2026-12-24 19:13"), "2026-12-24 19:13");
    }

    #[test]
    fn a_text_without_a_date_is_left_alone() {
        for s in ["", "2026", "no es fecha", "ñññññññññññ", "2026-1-024", "24/12/2026"] {
            assert_eq!(shown(Lang::Es, s), s);
        }
    }
}
