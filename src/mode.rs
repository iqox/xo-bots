use xo_server::api::{Control, Damage, Enchantment, ItemStack, Module, PlayerId};

const ARMOUR: [&str; 4] = [
    "diamond_helmet",
    "diamond_chestplate",
    "diamond_leggings",
    "diamond_boots",
];
pub(crate) const MIDFIGHT_DAMAGE: f32 = 0.5;
const FEATHER_FALLING: u8 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Sumo,
    Midfight,
}

impl Mode {
    pub(crate) const NAMES: [&str; 2] = ["sumo", "midfight"];

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "sumo" => Some(Self::Sumo),
            "midfight" => Some(Self::Midfight),
            _ => None,
        }
    }

    pub(crate) fn apply(self, damage: &mut Damage) {
        damage.is_critical = false;
        damage.amount = match self {
            Self::Sumo => 0.0,
            Self::Midfight => MIDFIGHT_DAMAGE,
        };
    }

    pub(crate) fn dress<M: Module>(self, level: &mut Control<'_, M>, id: PlayerId) {
        let piece = |name| level.item(name, 1).map(ItemStack::unbreakable);
        let (sword, armour) = match self {
            Self::Sumo => {
                let boots = piece("golden_boots");
                let boots = boots
                    .map(|boots| boots.enchanted(Enchantment::FeatherFalling, FEATHER_FALLING));
                (None, [None, None, None, boots])
            }
            Self::Midfight => (piece("diamond_sword"), ARMOUR.map(piece)),
        };
        let Some(mut player) = level.player(id) else {
            return;
        };
        player
            .clear_items()
            .clear_effects()
            .set_item(0, sword)
            .hold(0)
            .heal(f32::MAX);
        for (slot, item) in armour.into_iter().enumerate() {
            player.set_armour(slot, item);
        }
    }
}
