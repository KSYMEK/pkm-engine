//! Fuzz tests on fixed meta decks and decks built around one kind of card.

use crate::coverage::trainer_key;
use crate::harness::{
    Mode, abilities, decks, dragapult, evolution, festival, fuzz, fuzz_attacking,
    fuzz_attacking_with, items_and_tools, knock_out_reactions, meta, modes, ns_zoroark,
    ns_zoroark_bother_bot, seeds, slowking, special_energy,
};
use pkm_engine::testing::print;

#[test]
fn dragapult_mirror_keeps_invariants() {
    let dragapult = dragapult();
    fuzz(&dragapult, &dragapult, 300, Mode::Uniform);
}

#[test]
fn dragapult_vs_vanilla_keeps_invariants() {
    let (_, water) = decks();
    fuzz(&dragapult(), &water, 200, Mode::Uniform);
}

#[test]
fn attacking_dragapult_mirror_keeps_invariants() {
    let dragapult = dragapult();
    fuzz_attacking(&dragapult, &dragapult, seeds(200, 10000));
}

#[test]
fn attacking_dragapult_vs_vanilla_keeps_invariants() {
    let (_, water) = decks();
    fuzz_attacking(&dragapult(), &water, seeds(200, 10000));
}

#[test]
fn slowking_mirror_keeps_invariants() {
    let slowking = slowking();
    fuzz(&slowking, &slowking, 300, Mode::Uniform);
}

#[test]
fn slowking_vs_dragapult_keeps_invariants() {
    fuzz(&slowking(), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_slowking_mirror_keeps_invariants() {
    let slowking = slowking();
    fuzz_attacking(&slowking, &slowking, seeds(200, 10000));
}

#[test]
fn attacking_slowking_vs_dragapult_keeps_invariants() {
    fuzz_attacking(&slowking(), &dragapult(), seeds(200, 10000));
}

#[test]
fn abilities_mirror_keeps_invariants() {
    let deck = abilities();
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn abilities_vs_slowking_keeps_invariants() {
    fuzz(&abilities(), &slowking(), 200, Mode::Uniform);
}

#[test]
fn attacking_abilities_mirror_keeps_invariants() {
    let deck = abilities();
    fuzz_attacking(&deck, &deck, seeds(200, 10000));
}

#[test]
fn ns_zoroark_mirror_keeps_invariants() {
    let deck = ns_zoroark();
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn attacking_ns_zoroark_mirror_keeps_invariants() {
    let deck = ns_zoroark();
    fuzz_attacking(&deck, &deck, seeds(200, 10000));
}

#[test]
fn ns_zoroark_with_bother_bot_mirror_keeps_invariants() {
    // Bother-Bot turns Prize cards face up, so the face-up Prize invariant is checked for real.
    let deck = ns_zoroark_bother_bot();
    let stats = fuzz(&deck, &deck, seeds(100, 1000), Mode::Uniform);
    let bother_bot = trainer_key(print("DRI", "172")).unwrap();
    assert!(stats.ran.0.contains(&bother_bot), "Bother-Bot never played");
}

#[test]
fn items_and_tools_mirror_keeps_invariants() {
    let deck = items_and_tools();
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn items_and_tools_vs_ns_zoroark_keeps_invariants() {
    fuzz(&items_and_tools(), &ns_zoroark(), 200, Mode::Uniform);
}

#[test]
fn basic_box_mirror_keeps_invariants() {
    let deck = meta("basic-box");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn basic_box_vs_dragapult_keeps_invariants() {
    fuzz(&meta("basic-box"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_basic_box_vs_dragapult_keeps_invariants() {
    let needed = ["markers", "discard_bench", "talonflame", "modified_hp_kos"];
    fuzz_attacking_with(&meta("basic-box"), &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn ns_zoroark_deck_mirror_keeps_invariants() {
    let deck = meta("ns-zoroark");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn ns_zoroark_deck_vs_dragapult_keeps_invariants() {
    fuzz(&meta("ns-zoroark"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_ns_zoroark_deck_vs_dragapult_keeps_invariants() {
    let needed = ["markers", "night_joker"];
    fuzz_attacking_with(
        &meta("ns-zoroark"),
        &dragapult(),
        seeds(200, 10000),
        &needed,
    );
}

#[test]
fn mega_rayquaza_mirror_keeps_invariants() {
    let deck = meta("mega-rayquaza");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn mega_rayquaza_vs_dragapult_keeps_invariants() {
    fuzz(&meta("mega-rayquaza"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_mega_rayquaza_vs_dragapult_keeps_invariants() {
    let needed = ["heals", "talonflame"];
    fuzz_attacking_with(
        &meta("mega-rayquaza"),
        &dragapult(),
        seeds(200, 10000),
        &needed,
    );
}

#[test]
fn mega_greninja_mirror_keeps_invariants() {
    let deck = meta("mega-greninja");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn mega_greninja_vs_dragapult_keeps_invariants() {
    fuzz(&meta("mega-greninja"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn evolution_mirror_keeps_invariants() {
    let deck = evolution();
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn evolution_vs_dragapult_keeps_invariants() {
    fuzz(&evolution(), &dragapult(), 200, Mode::Uniform);
}

#[test]
fn attacking_evolution_mirror_keeps_invariants() {
    let deck = evolution();
    let needed = ["effect_evolutions", "evolve_abilities", "modified_hp_kos"];
    fuzz_attacking_with(&deck, &deck, seeds(200, 10000), &needed);
}

#[test]
fn modes_mirror_keeps_invariants() {
    let deck = modes();
    fuzz(&deck, &deck, 300, Mode::Uniform);
    fuzz(&deck, &deck, 100, Mode::Builder);
}

#[test]
fn modes_vs_dragapult_keeps_invariants() {
    fuzz(&modes(), &dragapult(), 200, Mode::Uniform);
}

#[test]
fn crustle_mirror_keeps_invariants() {
    let deck = meta("crustle");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn crustle_vs_dragapult_keeps_invariants() {
    fuzz(&meta("crustle"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_crustle_vs_dragapult_keeps_invariants() {
    let needed = ["opp_hand", "attacker_counters", "ex_walled"];
    fuzz_attacking_with(&meta("crustle"), &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn mega_excadrill_mirror_keeps_invariants() {
    let deck = meta("mega-excadrill");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn mega_excadrill_vs_dragapult_keeps_invariants() {
    fuzz(&meta("mega-excadrill"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_mega_excadrill_vs_dragapult_keeps_invariants() {
    let needed = ["choose_mode"];
    let deck = meta("mega-excadrill");
    fuzz_attacking_with(&deck, &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn alakazam_mirror_keeps_invariants() {
    let deck = meta("alakazam");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn alakazam_vs_dragapult_keeps_invariants() {
    fuzz(&meta("alakazam"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_alakazam_vs_dragapult_keeps_invariants() {
    let needed = ["evolve_offers"];
    fuzz_attacking_with(&meta("alakazam"), &dragapult(), seeds(200, 10000), &needed);
}

/// Hydrapple, Dhelmise and Honchkrow: mirror, against Dragapult and attacking against it.
#[test]
fn hydrapple_mirror_keeps_invariants() {
    let deck = meta("hydrapple");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn hydrapple_vs_dragapult_keeps_invariants() {
    fuzz(&meta("hydrapple"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_hydrapple_vs_dragapult_keeps_invariants() {
    let needed = ["multi_unit_paid"];
    fuzz_attacking_with(&meta("hydrapple"), &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn dhelmise_mirror_keeps_invariants() {
    let deck = meta("dhelmise");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn dhelmise_vs_dragapult_keeps_invariants() {
    fuzz(&meta("dhelmise"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_dhelmise_vs_dragapult_keeps_invariants() {
    let needed = ["discard_up_to"];
    fuzz_attacking_with(&meta("dhelmise"), &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn honchkrow_mirror_keeps_invariants() {
    let deck = meta("honchkrow");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn honchkrow_vs_dragapult_keeps_invariants() {
    fuzz(&meta("honchkrow"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_honchkrow_vs_dragapult_keeps_invariants() {
    let needed = ["lock_opp_attack", "end_of_turn_discard", "multi_unit_paid"];
    let deck = meta("honchkrow");
    fuzz_attacking_with(&deck, &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn festival_mirror_keeps_invariants() {
    let deck = festival();
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn attacking_festival_mirror_keeps_invariants() {
    let deck = festival();
    fuzz_attacking_with(&deck, &deck, seeds(200, 10000), &["second_attack"]);
}

#[test]
fn attacking_festival_vs_dragapult_keeps_invariants() {
    let needed = ["second_attack"];
    fuzz_attacking_with(&festival(), &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn special_energy_mirror_keeps_invariants() {
    let deck = special_energy();
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn attacking_knock_out_reactions_vs_dragapult_keeps_invariants() {
    // Knock Outs at once (Phantom Dive's counters on the Bench) or one Knock Out with Amulet of
    // Hope bring reactions of different names: the current player orders them.
    let needed = ["choose_next_effect"];
    let deck = knock_out_reactions();
    fuzz_attacking_with(&deck, &dragapult(), seeds(200, 10000), &needed);
}

#[test]
fn attacking_special_energy_mirror_keeps_invariants() {
    let needed = ["multi_unit_paid", "jet_switch", "end_of_turn_discard"];
    let deck = special_energy();
    fuzz_attacking_with(&deck, &deck, seeds(200, 10000), &needed);
}

// Talonflame Dusknoir, Mega Lucario, Festival Lead, Dragapult Blaziken and Lopunny Dudunsparce:
// mirror, against Dragapult and attacking against it.

#[test]
fn talonflame_dusknoir_mirror_keeps_invariants() {
    let deck = meta("talonflame-dusknoir");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn talonflame_dusknoir_vs_dragapult_keeps_invariants() {
    fuzz(
        &meta("talonflame-dusknoir"),
        &dragapult(),
        300,
        Mode::Uniform,
    );
}

#[test]
fn attacking_talonflame_dusknoir_vs_dragapult_keeps_invariants() {
    fuzz_attacking(
        &meta("talonflame-dusknoir"),
        &dragapult(),
        seeds(200, 10000),
    );
}

#[test]
fn mega_lucario_mirror_keeps_invariants() {
    let deck = meta("mega-lucario");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn mega_lucario_vs_dragapult_keeps_invariants() {
    fuzz(&meta("mega-lucario"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_mega_lucario_vs_dragapult_keeps_invariants() {
    fuzz_attacking(&meta("mega-lucario"), &dragapult(), seeds(200, 10000));
}

#[test]
fn festival_lead_mirror_keeps_invariants() {
    let deck = meta("festival-lead");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn festival_lead_vs_dragapult_keeps_invariants() {
    fuzz(&meta("festival-lead"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_festival_lead_vs_dragapult_keeps_invariants() {
    fuzz_attacking(&meta("festival-lead"), &dragapult(), seeds(200, 10000));
}

#[test]
fn dragapult_blaziken_mirror_keeps_invariants() {
    let deck = meta("dragapult-blaziken");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn dragapult_blaziken_vs_dragapult_keeps_invariants() {
    fuzz(
        &meta("dragapult-blaziken"),
        &dragapult(),
        300,
        Mode::Uniform,
    );
}

#[test]
fn attacking_dragapult_blaziken_vs_dragapult_keeps_invariants() {
    fuzz_attacking(&meta("dragapult-blaziken"), &dragapult(), seeds(200, 10000));
}

#[test]
fn lopunny_dudunsparce_mirror_keeps_invariants() {
    let deck = meta("lopunny-dudunsparce");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn lopunny_dudunsparce_vs_dragapult_keeps_invariants() {
    fuzz(
        &meta("lopunny-dudunsparce"),
        &dragapult(),
        300,
        Mode::Uniform,
    );
}

#[test]
fn attacking_lopunny_dudunsparce_vs_dragapult_keeps_invariants() {
    fuzz_attacking(
        &meta("lopunny-dudunsparce"),
        &dragapult(),
        seeds(200, 10000),
    );
}

#[test]
fn mega_charizard_x_mirror_keeps_invariants() {
    let deck = meta("mega-charizard-x");
    fuzz(&deck, &deck, 300, Mode::Uniform);
}

#[test]
fn mega_charizard_x_vs_dragapult_keeps_invariants() {
    fuzz(&meta("mega-charizard-x"), &dragapult(), 300, Mode::Uniform);
}

#[test]
fn attacking_mega_charizard_x_vs_dragapult_keeps_invariants() {
    fuzz_attacking(&meta("mega-charizard-x"), &dragapult(), seeds(200, 10000));
}
