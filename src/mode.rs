use xo::{Answer, Armour, Item, Player};

const ARMOUR: [(Armour, &str); 4] = [
    (Armour::Head, "diamond_helmet"),
    (Armour::Chest, "diamond_chestplate"),
    (Armour::Legs, "diamond_leggings"),
    (Armour::Feet, "diamond_boots"),
];
pub(crate) const MIDFIGHT_DAMAGE: f32 = 0.5;
const FEATHER_FALLING: u8 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Sumo,
    Midfight,
}

impl Mode {
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "sumo" => Some(Self::Sumo),
            "midfight" => Some(Self::Midfight),
            _ => None,
        }
    }

    pub(crate) fn apply(self, answer: Answer) -> Answer {
        let amount = match self {
            Self::Sumo => 0.0,
            Self::Midfight => MIDFIGHT_DAMAGE,
        };
        answer.without_critical().with_damage(amount)
    }

    pub(crate) fn dress(self, player: Player) {
        player.clear_items();
        player.clear_effects();
        match self {
            Self::Sumo => {
                player.set_item(0, None);
                let boots = Item::new("golden_boots")
                    .unbreakable()
                    .enchant("feather_falling", FEATHER_FALLING);
                for piece in [Armour::Head, Armour::Chest, Armour::Legs] {
                    player.set_armour(piece, None);
                }
                player.set_armour(Armour::Feet, boots);
            }
            Self::Midfight => {
                player.set_item(0, Item::new("diamond_sword").unbreakable());
                for (piece, name) in ARMOUR {
                    player.set_armour(piece, Item::new(name).unbreakable());
                }
            }
        }
        player.hold(0);
        player.heal(f32::MAX);
    }
}
