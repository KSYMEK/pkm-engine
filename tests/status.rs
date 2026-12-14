//! The `status` command of `pkm-engine-cli`: missing card texts and deck checks.

use std::process::Command;

fn status(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_pkm-engine-cli"))
        .arg("status")
        .args(args)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn status_lists_missing_texts_by_cards_unlocked() {
    let text = status(&[]);
    let lines: Vec<&str> = text.lines().collect();
    let (summary, rows) = lines.split_last().unwrap();
    assert!(summary.starts_with("implemented "), "{summary}");
    assert!(summary.ends_with(" legal cards"), "{summary}");
    assert!(!rows.is_empty());
    let counts: Vec<u32> = rows
        .iter()
        .map(|r| r.split(" cards | ").next().unwrap().parse().unwrap())
        .collect();
    assert!(counts.windows(2).all(|w| w[0] >= w[1]), "sorted descending");
    assert!(
        rows.iter()
            .all(|r| r.chars().count() <= 80 + " cards | ".len() + 5)
    );
}

#[test]
fn status_of_a_complete_deck_is_ok() {
    assert_eq!(status(&["decks/meta/dragapult.txt"]).trim(), "OK");
}

#[test]
fn status_of_the_box_zoroark_rayquaza_decks_is_ok() {
    for name in ["basic-box", "ns-zoroark", "mega-rayquaza"] {
        assert_eq!(
            status(&[&format!("decks/meta/{name}.txt")]).trim(),
            "OK",
            "{name}"
        );
    }
}

#[test]
fn status_of_the_crustle_excadrill_alakazam_decks_is_ok() {
    for name in ["crustle", "mega-excadrill", "alakazam"] {
        assert_eq!(
            status(&[&format!("decks/meta/{name}.txt")]).trim(),
            "OK",
            "{name}"
        );
    }
}

#[test]
fn status_of_the_hydrapple_dhelmise_honchkrow_decks_is_ok() {
    for name in ["hydrapple", "dhelmise", "honchkrow"] {
        assert_eq!(
            status(&[&format!("decks/meta/{name}.txt")]).trim(),
            "OK",
            "{name}"
        );
    }
}

#[test]
fn status_of_the_newest_meta_decks_is_ok() {
    let names = [
        "talonflame-dusknoir",
        "mega-lucario",
        "festival-lead",
        "dragapult-blaziken",
        "lopunny-dudunsparce",
    ];
    for name in names {
        assert_eq!(
            status(&[&format!("decks/meta/{name}.txt")]).trim(),
            "OK",
            "{name}"
        );
    }
}

#[test]
fn status_counts_do_not_drop() {
    let text = status(&[]);
    let summary = text.lines().last().unwrap();
    let count: u32 = summary
        .strip_prefix("implemented ")
        .and_then(|r| r.split(' ').next())
        .unwrap()
        .parse()
        .unwrap();
    // The implemented count when this floor was last raised; it must only grow.
    assert!(count >= 1735, "{summary}");
}

#[test]
fn status_cards_lists_missing_texts_per_card() {
    let text = status(&["--cards"]);
    let lines: Vec<&str> = text.lines().collect();
    assert!(!lines.is_empty());
    for line in &lines {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 3, "{line}");
        assert!(["attack", "ability", "rule"].contains(&fields[1]), "{line}");
    }
    assert!(lines.contains(
        &"Team Rocket's Bother-Bot\trule\tTurn 1 of your opponent's face-down Prize cards face up and choose a random card from your opponent's hand. Your opponent reveals that card. You may have your opponent switch those cards. (That Prize card remains face up for the rest of the game.)"
    ));
    assert!(!lines.iter().any(|l| l.starts_with("Ultra Ball\t")));
}

#[test]
fn status_rejects_a_deck_with_cards() {
    let out = Command::new(env!("CARGO_BIN_EXE_pkm-engine-cli"))
        .args(["status", "some.txt", "--cards"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used with"));
}
