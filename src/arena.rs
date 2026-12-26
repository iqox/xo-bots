use xo::{block_at, fill};

const HALF: i32 = 24;
const HEIGHT: i32 = 10;
const FROM_CENTRE: f32 = 8.5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arena {
    centre: [i32; 3],
}

impl Arena {
    #[must_use]
    pub const fn at(centre: [i32; 3]) -> Self {
        Self { centre }
    }

    #[must_use]
    pub fn entrance(self) -> [f32; 3] {
        self.beside_centre(-FROM_CENTRE)
    }

    #[must_use]
    pub fn rival_entrance(self) -> [f32; 3] {
        self.beside_centre(FROM_CENTRE)
    }

    pub(crate) const fn half() -> f32 {
        HALF as f32 + 0.5
    }

    pub(crate) fn within(self, position: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = self.centre.map(|axis| axis as f32);
        let [own_x, own_y, own_z] = position;
        [own_x - x - 0.5, own_y - y, own_z - z - 0.5]
    }

    fn beside_centre(self, distance: f32) -> [f32; 3] {
        let [x, y, z] = self.centre.map(|axis| axis as f32);
        [x + 0.5 + distance, y, z + 0.5]
    }

    pub(crate) fn has_floor(self) -> bool {
        let [x, y, z] = self.centre;
        let outer = HALF + 1;
        let corners = [
            [x - outer, y - 1, z - outer],
            [x + outer, y - 1, z - outer],
            [x - outer, y - 1, z + outer],
            [x + outer, y - 1, z + outer],
        ];
        corners
            .into_iter()
            .all(|place| block_at(place).is_some_and(|block| block.is("smooth_stone")))
            && block_at([x, y - 1, z])
                .is_some_and(|block| block.is("smooth_stone") || block.is("polished_andesite"))
    }

    pub(crate) fn build(self) {
        let [x, y, z] = self.centre;
        let (outer, top) = (HALF + 1, y + HEIGHT);
        fill(
            [x - outer, y - 1, z - outer],
            [x + outer, y - 1, z + outer],
            "smooth_stone",
        );
        fill(
            [x, y - 1, z - HALF],
            [x, y - 1, z + HALF],
            "polished_andesite",
        );
        for side in [-outer, outer] {
            for (from, to, block) in [
                (y, top - 1, "stone_bricks"),
                (top, top, "polished_andesite"),
            ] {
                fill(
                    [x - outer, from, z + side],
                    [x + outer, to, z + side],
                    block,
                );
                fill(
                    [x + side, from, z - outer],
                    [x + side, to, z + outer],
                    block,
                );
            }
        }
        fill([x - HALF, y, z - HALF], [x + HALF, top, z + HALF], "air");
    }
}

impl Default for Arena {
    fn default() -> Self {
        Self::at([10_000, 100, 10_000])
    }
}
