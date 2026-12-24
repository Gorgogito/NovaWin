//! Names and search terms of the emojis and symbols in the languages that have them.
use super::*;

type Labels = &'static [(&'static str, &'static str, &'static str)]; // character, name, search terms

/// The names in `lang`, in the order of EMOJIS / SYMBOLS; None = only the English ones exist.
pub(super) fn labels(sym_mode: bool, lang: Lang) -> Option<Labels> {
    match lang {
        Lang::ZhTw => Some(if sym_mode { SYMBOLS_TW } else { EMOJIS_TW }),
        Lang::Es => Some(if sym_mode { SYMBOLS_ES } else { EMOJIS_ES }),
        _ => None,
    }
}

/// Lower case without accents: "corazon" finds "corazón".
pub(super) fn fold(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n',
        _ => c,
    }).collect()
}
