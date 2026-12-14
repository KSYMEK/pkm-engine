//! Deck parsing (PTCG Live / Limitless text format) and validation.

use std::error::Error;
use std::fmt;

use crate::cards::{CardId, EnergyType, card, find_basic_energy, find_print, is_implemented};

#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub cards: Vec<CardId>,
}

#[derive(Debug, PartialEq)]
pub enum DeckError {
    BadLine { line_no: usize, line: String },
    UnknownCard { line_no: usize, line: String },
}

#[derive(Debug, PartialEq)]
pub enum DeckProblem {
    WrongSize(usize),
    TooManyCopies { name: String, count: usize },
    TooManyAceSpec(usize),
    NoBasicPokemon,
    NotLegal(Vec<String>),
    NotImplemented(Vec<String>),
}

impl fmt::Display for DeckError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            DeckError::BadLine { line_no, line } => {
                write!(f, "line {line_no}: cannot parse \"{line}\"")
            }
            DeckError::UnknownCard { line_no, line } => {
                write!(f, "line {line_no}: unknown card \"{line}\"")
            }
        }
    }
}

impl Error for DeckError {}

impl fmt::Display for DeckProblem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            DeckProblem::WrongSize(n) => write!(f, "deck has {n} cards (needs 60)"),
            DeckProblem::TooManyCopies { name, count } => {
                write!(f, "{count} copies of {name} (max 4)")
            }
            DeckProblem::TooManyAceSpec(n) => write!(f, "{n} ACE SPEC cards (max 1)"),
            DeckProblem::NoBasicPokemon => write!(f, "no Basic Pokemon"),
            DeckProblem::NotLegal(names) => {
                write!(f, "not legal in Standard: {}", names.join(", "))
            }
            DeckProblem::NotImplemented(names) => {
                write!(f, "not implemented yet: {}", names.join(", "))
            }
        }
    }
}

/// Problems of both decks, as returned by `Game::new`.
#[derive(Debug)]
pub struct InvalidDecks {
    pub problems: [Vec<DeckProblem>; 2],
}

impl fmt::Display for InvalidDecks {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut parts = Vec::new();
        for (label, problems) in ["A", "B"].iter().zip(&self.problems) {
            if !problems.is_empty() {
                let list: Vec<String> = problems.iter().map(|p| p.to_string()).collect();
                parts.push(format!("deck {label}: {}", list.join(", ")));
            }
        }
        write!(f, "{}", parts.join("; "))
    }
}

impl Error for InvalidDecks {}

impl Deck {
    pub fn parse(text: &str) -> Result<Deck, DeckError> {
        let mut cards = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line_no = i + 1;
            let line = line.trim();
            let words: Vec<&str> = line.split_whitespace().collect();
            // Empty lines, section headers ("Pokémon: 24", "Trainer:") and
            // the "Total Cards: 60" footer are skipped.
            if words.is_empty() || words[0].ends_with(':') || line.starts_with("Total Cards") {
                continue;
            }
            let bad = || DeckError::BadLine {
                line_no,
                line: line.to_string(),
            };
            if words.len() < 4 {
                return Err(bad());
            }
            let count: usize = words[0].parse().map_err(|_| bad())?;
            let name = words[1..words.len() - 2].join(" ");
            let set = if words[words.len() - 2] == "SVP" {
                "PR-SV"
            } else {
                words[words.len() - 2]
            };
            let number = words[words.len() - 1];
            let id = find_print(set, number)
                .or_else(|| energy_by_name(&name).map(find_basic_energy))
                .ok_or(DeckError::UnknownCard {
                    line_no,
                    line: line.to_string(),
                })?;
            for _ in 0..count {
                cards.push(id);
            }
        }
        Ok(Deck { cards })
    }

    /// Empty result means the deck is legal and playable.
    pub fn problems(&self) -> Vec<DeckProblem> {
        self.problems_with(is_implemented)
    }

    /// `problems` with the "every text has a program" check passed in (tests use made-up ones:
    /// every legal card has its programs, and a card without them must still be refused).
    fn problems_with(&self, implemented: impl Fn(CardId) -> bool) -> Vec<DeckProblem> {
        let mut out = Vec::new();
        if self.cards.len() != 60 {
            out.push(DeckProblem::WrongSize(self.cards.len()));
        }

        // Vec of (name, count) in first-seen order (no HashMap iteration).
        let mut counts: Vec<(String, usize)> = Vec::new();
        for &id in &self.cards {
            let c = card(id);
            if c.is_basic_energy() {
                continue;
            }
            match counts.iter_mut().find(|(n, _)| *n == c.name) {
                Some(entry) => entry.1 += 1,
                None => counts.push((c.name.clone(), 1)),
            }
        }
        for (name, count) in counts {
            if count > 4 {
                out.push(DeckProblem::TooManyCopies { name, count });
            }
        }

        let aces = self
            .cards
            .iter()
            .filter(|&&id| card(id).is_ace_spec())
            .count();
        if aces > 1 {
            out.push(DeckProblem::TooManyAceSpec(aces));
        }
        if !self.cards.iter().any(|&id| card(id).is_basic_pokemon()) {
            out.push(DeckProblem::NoBasicPokemon);
        }

        let illegal = names_failing(&self.cards, |id| card(id).legal);
        if !illegal.is_empty() {
            out.push(DeckProblem::NotLegal(illegal));
        }
        let missing = names_failing(&self.cards, implemented);
        if !missing.is_empty() {
            out.push(DeckProblem::NotImplemented(missing));
        }
        out
    }
}

/// Unique names (first-seen order) of cards for which `passes` is false.
fn names_failing(cards: &[CardId], passes: impl Fn(CardId) -> bool) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for &id in cards {
        let name = &card(id).name;
        if !passes(id) && !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

/// "Basic Fire Energy", "Fire Energy", "Basic {R} Energy", "{R} Energy".
fn energy_by_name(name: &str) -> Option<EnergyType> {
    let name = name.strip_prefix("Basic ").unwrap_or(name);
    let kind = name.strip_suffix(" Energy")?;
    match kind {
        "Grass" | "{G}" => Some(EnergyType::Grass),
        "Fire" | "{R}" => Some(EnergyType::Fire),
        "Water" | "{W}" => Some(EnergyType::Water),
        "Lightning" | "{L}" => Some(EnergyType::Lightning),
        "Psychic" | "{P}" => Some(EnergyType::Psychic),
        "Fighting" | "{F}" => Some(EnergyType::Fighting),
        "Darkness" | "{D}" => Some(EnergyType::Darkness),
        "Metal" | "{M}" => Some(EnergyType::Metal),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn total_cards_footer_is_skipped() {
        let text = fs::read_to_string("decks/vanilla-fire.txt").unwrap();
        let deck = Deck::parse(&format!(
            "{text}
Total Cards: 60
"
        ))
        .unwrap();
        assert_eq!(deck.cards.len(), 60);
    }

    #[test]
    fn vanilla_decks_are_valid() {
        for path in ["decks/vanilla-fire.txt", "decks/vanilla-water.txt"] {
            let deck = Deck::parse(&fs::read_to_string(path).unwrap()).unwrap();
            assert_eq!(deck.cards.len(), 60);
            assert_eq!(deck.problems(), vec![]);
        }
    }

    #[test]
    fn dragapult_deck_is_playable() {
        let text = fs::read_to_string("decks/meta/dragapult.txt").unwrap();
        let deck = Deck::parse(&text).unwrap();
        assert_eq!(deck.cards.len(), 60);
        assert_eq!(deck.problems(), vec![]);
    }

    #[test]
    fn slowking_deck_is_playable() {
        let text = fs::read_to_string("decks/meta/slowking.txt").unwrap();
        let deck = Deck::parse(&text).unwrap();
        assert_eq!(deck.cards.len(), 60);
        assert_eq!(deck.problems(), vec![]);
    }

    #[test]
    fn box_zoroark_rayquaza_decks_are_playable() {
        for name in ["basic-box", "ns-zoroark", "mega-rayquaza"] {
            let text = fs::read_to_string(format!("decks/meta/{name}.txt")).unwrap();
            let deck = Deck::parse(&text).unwrap();
            assert_eq!(deck.cards.len(), 60, "{name}");
            assert_eq!(deck.problems(), vec![], "{name}");
        }
    }

    #[test]
    fn crustle_excadrill_alakazam_decks_are_playable() {
        for name in ["crustle", "mega-excadrill", "alakazam"] {
            let text = fs::read_to_string(format!("decks/meta/{name}.txt")).unwrap();
            let deck = Deck::parse(&text).unwrap();
            assert_eq!(deck.cards.len(), 60, "{name}");
            assert_eq!(deck.problems(), vec![], "{name}");
        }
    }

    #[test]
    fn hydrapple_dhelmise_honchkrow_decks_are_playable() {
        for name in ["hydrapple", "dhelmise", "honchkrow"] {
            let text = fs::read_to_string(format!("decks/meta/{name}.txt")).unwrap();
            let deck = Deck::parse(&text).unwrap();
            assert_eq!(deck.cards.len(), 60, "{name}");
            assert_eq!(deck.problems(), vec![], "{name}");
        }
    }

    #[test]
    fn limitless_list_parses_and_is_playable() {
        let deck =
            Deck::parse(&fs::read_to_string("tests/fixtures/ns-zoroark.txt").unwrap()).unwrap();
        assert_eq!(deck.cards.len(), 60);
        let dark = find_basic_energy(EnergyType::Darkness);
        assert_eq!(deck.cards.iter().filter(|&&c| c == dark).count(), 8); // "Darkness Energy MEE 15" via name fallback
        assert_eq!(deck.problems(), vec![]);
    }

    #[test]
    fn illegal_cards_are_reported_by_name() {
        let charmander = find_print("ASC", "20").unwrap();
        let ids = vec![charmander; 2];
        assert_eq!(
            names_failing(&ids, |_| false),
            vec!["Charmander".to_string()]
        );
        assert!(names_failing(&ids, |_| true).is_empty());
    }

    /// Rule 6: a deck with a card that has no program for every text is refused, with the names
    /// of those cards (here a made-up check says Charmander has none).
    #[test]
    fn unimplemented_cards_are_reported_by_name() {
        let deck = Deck::parse(&fs::read_to_string("decks/vanilla-fire.txt").unwrap()).unwrap();
        let charmander = find_print("ASC", "20").unwrap();
        assert_eq!(
            deck.problems_with(|c| c != charmander),
            vec![DeckProblem::NotImplemented(vec!["Charmander".to_string()])]
        );
        assert!(deck.problems_with(|_| true).is_empty());
    }

    #[test]
    fn energy_name_variants() {
        for line in [
            "1 Basic {D} Energy SVE 7",
            "1 Basic Darkness Energy SVE 7",
            "1 Darkness Energy MEE 15",
        ] {
            assert_eq!(
                Deck::parse(line).unwrap().cards,
                vec![find_basic_energy(EnergyType::Darkness)]
            );
        }
    }

    #[test]
    fn bad_lines() {
        assert!(matches!(
            Deck::parse("abc"),
            Err(DeckError::BadLine { line_no: 1, .. })
        ));
        assert!(matches!(
            Deck::parse("Pokémon: 1\n4 Foo XYZ 999"),
            Err(DeckError::UnknownCard { line_no: 2, .. })
        ));
    }

    #[test]
    fn problems_display_for_humans() {
        assert_eq!(
            DeckProblem::WrongSize(59).to_string(),
            "deck has 59 cards (needs 60)"
        );
        assert_eq!(
            DeckProblem::NotImplemented(vec!["Ultra Ball".into(), "Iono".into()]).to_string(),
            "not implemented yet: Ultra Ball, Iono"
        );
        assert_eq!(
            DeckProblem::NotLegal(vec!["X".into(), "Y".into()]).to_string(),
            "not legal in Standard: X, Y"
        );
        let e = DeckError::UnknownCard {
            line_no: 3,
            line: "4 Foo XYZ 999".into(),
        };
        assert_eq!(e.to_string(), "line 3: unknown card \"4 Foo XYZ 999\"");
    }

    #[test]
    fn rule_problems() {
        let p = |t: &str| Deck::parse(t).unwrap().problems();
        assert!(
            p("5 Charmander ASC 20\n55 Basic Fire Energy SVE 2").contains(
                &DeckProblem::TooManyCopies {
                    name: "Charmander".into(),
                    count: 5
                }
            )
        );
        assert!(
            p("1 Charmander ASC 20\n58 Basic Fire Energy SVE 2")
                .contains(&DeckProblem::WrongSize(59))
        );
        assert!(p("60 Basic Fire Energy SVE 2").contains(&DeckProblem::NoBasicPokemon));
        assert!(p("1 Charmander ASC 20\n1 Master Ball TEF 153\n1 Awakening Drum TEF 141\n57 Basic Fire Energy SVE 2")
            .contains(&DeckProblem::TooManyAceSpec(2)));
    }
}
