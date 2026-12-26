//! Author names as the sources give them (story 23-1, #591).
//!
//! A source sometimes sends a sentence where a name is expected, or a name
//! with cataloguing punctuation left at its end. Both became contributors of
//! the library ("Isaac Asimov ; traduit de l'anglais", "Seron,").
//!
//! Positive shapes only (Foundation Rule #20): what is not plainly one
//! person's name gives no author at all, never a repaired guess.

/// Words that stay in lower case inside a name ("Simone de Beauvoir").
const PARTICLES: &[&str] = &[
    "al", "da", "de", "del", "della", "den", "der", "des", "di", "do", "dos", "du", "el", "ibn",
    "la", "le", "ten", "ter", "van", "von", "y", "zu",
];

/// Words that open a statement without being a name, compared in lower case:
/// a group ("Collectif DAEM"), a role ("Dessins Hergé"), nobody ("Anonyme").
const NOT_A_FIRST_NAME: &[&str] = &[
    "anonyme", "collectif", "collective", "dessin", "dessins", "illustration", "illustrations",
    "photo", "photographie", "photographies", "photos", "scénario", "texte", "textes",
];

/// More words than this is a sentence or a list, not one name.
const MAX_NAME_WORDS: usize = 5;

/// Remove the separators left after a name: `"Seron,"` → `"Seron"`. A final
/// period is kept, it may belong to an initial or to "Jr.".
pub fn without_trailing_separator(name: &str) -> &str {
    name.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
}

/// The author a statement of responsibility (UNIMARC 200 $f) names, when its
/// first part is plainly one name; `None` for anything else.
///
/// ISBD separates the functions with " ; ": the first part is the main
/// responsibility, the others are translators, illustrators, and so on.
pub fn sole_name_of_statement(statement: &str) -> Option<String> {
    let first = statement.split(" ; ").next()?;
    let words: Vec<&str> = first.split_whitespace().collect();
    let (start, end) = (words.first()?, words.last()?);
    if words.len() > MAX_NAME_WORDS || !(is_name_word(start) || is_leading_particle(start)) {
        return None;
    }
    if NOT_A_FIRST_NAME.contains(&start.to_lowercase().as_str()) {
        return None;
    }
    // "Jean de" is a name cut short, not a name.
    if !is_name_word(end) || !words.iter().all(|w| is_name_word(w) || PARTICLES.contains(w)) {
        return None;
    }
    Some(words.join(" "))
}

/// "de Groot", "van Hamme": a name may start with a particle. "le" and "la"
/// are left out: they start a sentence as often ("la Fondation Cartier").
fn is_leading_particle(word: &str) -> bool {
    matches!(word, "de" | "den" | "der" | "di" | "du" | "ten" | "ter" | "van" | "von")
}

/// One capitalised word: letters, hyphens and apostrophes, with a period only
/// after an initial or a two-letter abbreviation ("J.", "J.-K.", "Ph.", not
/// "Ill." nor "réal."). `d'` and `l'` may come before the capital.
fn is_name_word(word: &str) -> bool {
    let core = ["d'", "d’", "l'", "l’"].iter().find_map(|p| word.strip_prefix(p)).unwrap_or(word);
    core.chars().next().is_some_and(char::is_uppercase)
        && core.split('-').all(|part| {
            let letters = part.strip_suffix('.');
            let body = letters.unwrap_or(part);
            !body.is_empty()
                && (letters.is_none() || body.split('.').all(|p| (1..=2).contains(&p.chars().count())))
                && body.chars().all(|c| {
                    c.is_alphabetic() || matches!(c, '\'' | '’') || (letters.is_some() && c == '.')
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trailing_separator_is_removed_and_a_period_kept() {
        for (raw, clean) in [
            ("Seron,", "Seron"),
            ("Dupa , ", "Dupa"),
            ("Derib ;", "Derib"),
            ("Tolkien, J. R. R.", "Tolkien, J. R. R."),
            ("Martin Luther King Jr.", "Martin Luther King Jr."),
            ("Pierre Seron", "Pierre Seron"),
            (",", ""),
        ] {
            assert_eq!(without_trailing_separator(raw), clean, "{raw}");
        }
    }

    #[test]
    fn a_statement_that_is_one_name_gives_it() {
        for (raw, name) in [
            ("Author Name", "Author Name"),
            ("Dupa", "Dupa"),
            ("Isaac Asimov ; traduit de l'anglais", "Isaac Asimov"),
            ("J.-K. Huysmans", "J.-K. Huysmans"),
            ("J.R.R. Tolkien", "J.R.R. Tolkien"),
            ("Simone de Beauvoir", "Simone de Beauvoir"),
            ("Jean d'Ormesson", "Jean d'Ormesson"),
            ("de Groot", "de Groot"),
            ("Flannery O'Connor", "Flannery O'Connor"),
            ("Élisabeth  Badinter", "Élisabeth Badinter"),
            ("William Hauptman", "William Hauptman"),
            ("José Ortega y Gasset", "José Ortega y Gasset"),
        ] {
            assert_eq!(sole_name_of_statement(raw).as_deref(), Some(name), "{raw}");
        }
    }

    /// Most were read in real BnF records without a 700 (2026-12-26), the
    /// others are the shapes next to them.
    #[test]
    fn a_statement_that_is_not_one_name_gives_no_author() {
        for raw in [
            "dessins de Seron",
            "desnario Seron",
            "Derib, Job, aut. adaptés",
            "Derib et Job, aut. adaptés",
            "Xavier Giacometti, réal.",
            "[auteur, Natacha Diaz]",
            "[sous la dir. de Marie Michelet, Valérie Katzaros]",
            "Marie-Pierre Levallois, dir. de publ. ",
            "collection dirigée par Giovanni Picci",
            "par Jean Dubois,... [et al.]",
            "Gregory Benford, Greg Bear, David Brin",
            "[photographies de] Lucie & Simon",
            "textes de... Laure Genillard, Pascal Neveux, Philippe Piguet",
            "Fondation de l'eau",
            "Ausstellung, Kathrin Baumstark, Ulrich Pohlmann",
            "la Fondation Cartier",
            "Paul Colin. Ill. de Jean Effel",
            "Texte Jean Dupont Dessins Paul Durand",
            "Jean de",
            "2 auteurs",
            "Collectif",
            "Collectif Georgette Sand",
            "COLLECTIF",
            "Anonyme",
            "Dessins Hergé",
            "Photo Jean Dupont",
            "Texte Zep Dessins Tebo",
            " ; traduit de l'anglais",
            "",
        ] {
            assert_eq!(sole_name_of_statement(raw), None, "{raw}");
        }
    }
}
