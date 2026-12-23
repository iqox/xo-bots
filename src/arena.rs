use xo_server::api::{Control, EditError, Module, Zone};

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
    pub fn zone(self) -> Zone {
        let [x, y, z] = self.centre;
        let outer = HALF + 1;
        Zone::between(
            [x - outer, y - 1, z - outer],
            [x + outer, y + HEIGHT, z + outer],
        )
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

    pub(crate) fn build<M: Module>(self, level: &mut Control<'_, M>) -> Result<(), EditError> {
        let [x, y, z] = self.centre;
        let (outer, top) = (HALF + 1, y + HEIGHT);
        let floor = Zone::between([x - outer, y - 1, z - outer], [x + outer, y - 1, z + outer]);
        let line = Zone::between([x, y - 1, z - HALF], [x, y - 1, z + HALF]);
        let inside = Zone::between([x - HALF, y, z - HALF], [x + HALF, top, z + HALF]);
        let mut parts = vec![(floor, "smooth_stone"), (line, "polished_andesite")];
        for side in [-outer, outer] {
            let along_x =
                |from, to| Zone::between([x - outer, from, z + side], [x + outer, to, z + side]);
            let along_z =
                |from, to| Zone::between([x + side, from, z - outer], [x + side, to, z + outer]);
            for wall in [along_x(y, top - 1), along_z(y, top - 1)] {
                parts.push((wall, "stone_bricks"));
            }
            for edge in [along_x(top, top), along_z(top, top)] {
                parts.push((edge, "polished_andesite"));
            }
        }
        parts.push((inside, "air"));
        for (zone, name) in parts {
            if let Some(block) = level.block(name) {
                level.fill(zone, block)?;
            }
        }
        Ok(())
    }
}

impl Default for Arena {
    fn default() -> Self {
        Self::at([10_000, 100, 10_000])
    }
}
