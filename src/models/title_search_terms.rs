//! What the text search sends to MariaDB for the words a reader typed
//! (`TitleModel::active_search`).
//!
//! InnoDB indexes `Saint-Germain` as two words. Its boolean mode reads a
//! hyphen as an operator, so a hyphenated word is sent as a group that asks
//! for each of its parts (#811): `(+Saint +Germain*)`.

/// Characters boolean mode reads as operators, the hyphen aside.
fn is_operator(c: char) -> bool {
    matches!(c, '+' | '~' | '<' | '>' | '(' | ')' | '"' | '@' | '*')
}

/// InnoDB indexes no word shorter than this (`innodb_ft_min_token_size`).
const MIN_INDEXED_CHARS: usize = 3;

/// InnoDB's default stopwords of `MIN_INDEXED_CHARS` characters or more:
/// never indexed, so asking for one finds nothing.
const STOPWORDS: [&str; 18] = [
    "about", "are", "com", "for", "from", "how", "that", "the", "this", "und", "was", "what",
    "when", "where", "who", "will", "with", "www",
];

fn is_indexed(part: &str) -> bool {
    part.chars().count() >= MIN_INDEXED_CHARS && !STOPWORDS.contains(&part.to_lowercase().as_str())
}

/// `query` for a `LIKE`, wildcards escaped. A hyphen inside a word is kept, as
/// names are stored with it (`Saint-Exupéry`, `J.-K. Huysmans`); any other one
/// is dropped, as the operators are.
pub fn like_text(query: &str) -> String {
    let typed: Vec<char> = query.chars().filter(|c| !is_operator(*c)).collect();
    let inside_a_word = |i: usize| {
        i > 0
            && !typed[i - 1].is_whitespace()
            && typed.get(i + 1).is_some_and(|c| !c.is_whitespace())
    };
    let kept: String = typed
        .iter()
        .enumerate()
        .filter(|(i, c)| **c != '-' || inside_a_word(*i))
        .map(|(_, c)| *c)
        .collect();
    kept.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// `query` for `AGAINST(? IN BOOLEAN MODE)`, the last word as a prefix; `None`
/// when it is too short for the index (a `LIKE` then answers).
pub fn boolean_query(query: &str) -> Option<String> {
    let cleaned: String = query.chars().filter(|c| !is_operator(*c)).collect();
    // A word of punctuation only is not indexed, and a last `%` is a syntax
    // error to the boolean parser.
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|word| word.contains(char::is_alphanumeric))
        .collect();
    let mut long_enough = false;
    let mut terms: Vec<String> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let last_word = i + 1 == words.len();
        let star = if last_word { "*" } else { "" };
        if !word.contains('-') {
            terms.push(format!("{word}{star}"));
            continue;
        }
        let parts: Vec<&str> = word
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|part| part.contains(char::is_alphanumeric))
            .collect();
        let mut group: Vec<String> = Vec::new();
        for (j, part) in parts.iter().enumerate() {
            let last_part = j + 1 == parts.len();
            if is_indexed(part) {
                long_enough = true;
                group.push(format!("+{part}{}", if last_part { star } else { "" }));
            } else if last_part && last_word {
                // Perhaps still being typed: it helps, it is not required.
                group.push(format!("{part}*"));
            }
        }
        if !group.is_empty() {
            terms.push(format!("({})", group.join(" ")));
        }
    }
    let plain = words.iter().filter(|w| !w.contains('-')).copied();
    let plain_len = plain.collect::<Vec<_>>().join(" ").len();
    (long_enough || plain_len >= MIN_INDEXED_CHARS).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hyphenated_word_asks_for_each_indexed_part() {
        for (typed, sent) in [
            ("Saint-Germain", "(+Saint +Germain*)"),
            ("Paris Saint-Germain", "Paris (+Saint +Germain*)"),
            ("Saint-Germain Paris", "(+Saint +Germain) Paris*"),
            ("L'Arc-en-ciel", "(+Arc +ciel*)"),
            ("X-Men", "(+Men*)"),
            ("Saint-Ge", "(+Saint Ge*)"),
            ("Vingt-et-un", "(+Vingt un*)"),
            ("Catch-the-wind", "(+Catch +wind*)"),
            ("Saint-Exupéry", "(+Saint +Exupéry*)"),
            ("-Germain-", "(+Germain*)"),
            ("Vingt-cinq %", "(+Vingt +cinq*)"),
            ("foo_bar-baz", "(+foo_bar +baz*)"),
        ] {
            assert_eq!(boolean_query(typed).as_deref(), Some(sent), "{typed}");
        }
    }

    #[test]
    fn a_query_without_hyphen_is_sent_as_before() {
        for (typed, sent) in [
            ("Tintin", "Tintin*"),
            ("Harry Potter", "Harry Potter*"),
            ("\"Harry\" +Potter*", "Harry Potter*"),
            ("l'étranger", "l'étranger*"),
        ] {
            assert_eq!(boolean_query(typed).as_deref(), Some(sent), "{typed}");
        }
        for short in ["", "le", "C++", "-", " - ", "E-T", "X-M", "%%%", "% %"] {
            assert_eq!(boolean_query(short), None, "{short}");
        }
    }

    #[test]
    fn like_keeps_a_hyphen_inside_a_word_only() {
        for (typed, text) in [
            ("Saint-Exupéry", "Saint-Exupéry"),
            ("Jean-Paul Sartre", "Jean-Paul Sartre"),
            ("J.-K. Huysmans", "J.-K. Huysmans"),
            ("-Sartre", "Sartre"),
            ("Sartre-", "Sartre"),
            ("-", ""),
            ("\"100%_\\\"", "100\\%\\_\\\\"),
        ] {
            assert_eq!(like_text(typed), text, "{typed}");
        }
    }
}
