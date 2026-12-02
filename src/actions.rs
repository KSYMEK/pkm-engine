//! Every decision a player can make.

use crate::cards::CardId;
use crate::state::Slot;

/// Whose Pokemon a slot refers to, relative to the deciding player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Mine,
    Theirs,
}

/// The largest `ChooseNumber` the action space holds (docs/interface.md).
pub const MAX_NUMBER: u8 = 60;

/// `Attack(i)`: the Active's attack `i`, also the answer to a `ChooseAttack` decision (Seek
/// Inspiration). `AttackWith`: the Active uses attack `index` of Bench `bench` (Memory Helix).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    GoFirst,
    GoSecond,
    ChooseNumber(u8),
    ChooseCard(CardId),
    ChooseSlot { side: Side, slot: Slot },
    Done,
    Yes,
    PlayBasic(CardId),
    PlayTrainer(CardId),
    AttachEnergy { card: CardId, target: Slot },
    AttachTool { card: CardId, target: Slot },
    Evolve { card: CardId, target: Slot },
    UseAbility { slot: Slot, index: u8 },
    UseStadium,
    Retreat { to: u8 },
    Attack(u8),
    AttackWith { bench: u8, index: u8 },
    EndTurn,
}
