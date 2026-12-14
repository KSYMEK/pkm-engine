//! Attack templates that flip coins and nothing else.

use super::small;
use crate::effects::{Cond, Dest, Filter, Op, Zone, search};

/// The attack program of a key of this family, and the test that checks it; `None` when
/// no arm fits.
pub(super) fn template(key: &str, p: &[u16]) -> Option<(&'static str, Vec<Op>)> {
    let dmg = Op::AttackDamage;
    let found = match (key, p) {
        ("Flip a coin. If tails, this attack does nothing.", []) => (
            "whimsy_tackle_does_nothing_on_tails",
            vec![Op::FlipOrStop, dmg],
        ),
        // Coins. The printed damage is the "x" or the "+" of the attack (checked against the data
        // by `data_shapes_match_the_templates`).
        ("Flip # coins. This attack does # damage for each heads.", [n, _]) => (
            "flip_coins_times_counts_every_coin",
            vec![Op::FlipCoinsTimes(small(n)?), dmg],
        ),
        ("Flip a coin until you get tails. This attack does # damage for each heads.", [_]) => (
            "ball_roll_counts_heads_until_tails",
            vec![Op::FlipUntilTailsTimes, dmg],
        ),
        (
            "If any of your Pokémon were Knocked Out by damage from an attack during your opponent's last turn, this attack does # more damage.",
            [n],
        ) => (
            "orichalcum_fang_after_a_ko_by_attack_damage",
            vec![Op::BonusDamage(*n, Cond::KoByAttackLastTurn), dmg],
        ),
        ("Flip a coin. If heads, this attack does # more damage.", [n]) => (
            "play_rough_adds_thirty_on_heads",
            vec![Op::FlipCoins { coins: 1, per: *n }, dmg],
        ),
        ("Flip # coins. This attack does # more damage for each heads.", [n, per]) => (
            "scissor_swing_adds_thirty_per_heads",
            vec![
                Op::FlipCoins {
                    coins: small(n)?,
                    per: *per,
                },
                dmg,
            ],
        ),
        (
            "Flip a coin until you get tails. This attack does # more damage for each heads.",
            [n],
        ) => (
            "until_tails_bonus_counts_every_head",
            vec![Op::FlipUntilTailsBonus(*n), dmg],
        ),
        (
            "Flip a coin. If heads, search your deck for a card and put it into your hand. Then, shuffle your deck.",
            [],
        ) => (
            "strolls_so_much_searches_a_card_on_heads",
            vec![
                dmg,
                Op::FlipOrStop,
                search(Zone::Deck, Filter::Any, 1, Dest::Hand),
                Op::ShuffleDeck,
            ],
        ),
        // The damage is printed (Tyrantrum 160, Diglett none), the coins only count the cards.
        (
            "Flip a coin until you get tails. For each heads, discard the top card of your opponent's deck.",
            [],
        ) => (
            "relentless_burrowing_mills_a_card_per_heads",
            vec![dmg, Op::FlipUntilTailsHeads, Op::MillOppTimes],
        ),
        _ => return None,
    };
    Some(found)
}
