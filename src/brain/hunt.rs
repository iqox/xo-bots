use super::Brain;
use super::space::ahead;
use super::style::Style;
use crate::mode::Mode;

const JUMP_FROM: f64 = 8.0;
const CHASE_JUMP: f64 = 3.4;
const COMBO_JUMP: f64 = 3.0;
const COMBO_FLED: i32 = 2;
const TRUSTED_FLED: f64 = 10.0;

#[derive(Debug, Default)]
pub(crate) struct Hunt {
    pub(crate) is_chasing: bool,
    pub(crate) fled: i32,
    is_faced: bool,
    speed: f64,
    doubt: f64,
}

impl Brain {
    pub(crate) fn hunt(&mut self) {
        let was = self.hunt.fled;
        self.hunt.is_chasing = false;
        self.hunt.is_faced = false;
        if self.flat < 0.05 || self.flat > 40.0 {
            self.hunt.fled = 0;
            return;
        }
        let [x, z] = self.towards_rival();
        let gone_x = self.rival.at[0] - self.rival.seen[0];
        let gone_z = self.rival.at[2] - self.rival.seen[2];
        self.hunt.speed += (gone_x * x + gone_z * z - self.hunt.speed) * 0.3;
        let [ahead_x, ahead_z] = ahead(self.rival.yaw);
        let facing = -ahead_x * x - ahead_z * z;
        self.hunt.is_faced = facing > 0.5;
        self.hunt.fled = if facing < -0.2 && self.hunt.speed > 0.1 {
            was + 1
        } else if facing > 0.2 {
            0
        } else {
            (was - 2).max(0)
        };
        let fled = self.hunt.fled;
        let is_combo = self.landed >= 2 && self.since_struck() <= 30;
        self.hunt.is_chasing = fled >= 3 || fled >= COMBO_FLED && is_combo;
        if !self.hunt.is_chasing && was >= 3 && fled == 0 {
            let was_tricked = was < 20 && self.since_struck() > 30;
            let change = if was_tricked { 0.35 } else { -0.15 };
            self.hunt.doubt = (self.hunt.doubt + change).clamp(0.0, 1.0);
            self.play(Style::Spacing, 40);
        }
    }

    pub(crate) fn leaps(&mut self) -> bool {
        let Hunt {
            is_chasing,
            fled,
            speed,
            doubt,
            ..
        } = self.hunt;
        if self.flat > JUMP_FROM {
            return is_chasing || self.dice.chance(0.04);
        }
        if !is_chasing {
            return false;
        }
        if self.landed >= 2 && self.since_struck() <= 30 {
            return self.flat > COMBO_JUMP && speed > 0.1 && fled >= COMBO_FLED;
        }
        let is_trusted = f64::from(fled) >= TRUSTED_FLED * (1.0 + 3.0 * doubt);
        self.flat > CHASE_JUMP && speed > 0.18 && is_trusted
    }

    pub(crate) fn brakes(&self) -> bool {
        self.mode == Mode::Midfight
            && !self.is_grounded
            && !self.was_pushed
            && self.hunt.is_faced
            && !self.hunt.is_chasing
            && self.flat < 4.2
            && !self.is_winning()
    }
}
