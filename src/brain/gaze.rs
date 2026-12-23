use super::Brain;
use super::space::{ahead, wrap};

const UNSEEN_ANGLE: f64 = 60.0;
const CENTRED: f64 = 0.12;

#[derive(Debug, Default)]
pub(crate) struct Gaze {
    aimed: f64,
    sweep: f64,
    side: f64,
    chosen_at: Option<u64>,
    pub(crate) is_unseen: bool,
}

impl Brain {
    pub(crate) fn follow_gaze(&mut self) {
        let [x, z] = ahead(self.rival.yaw);
        let x = self.rival.at[0] + x * self.flat - self.at[0];
        let z = self.rival.at[2] + z * self.flat - self.at[2];
        let (sin, cos) = self.look.to_radians().sin_cos();
        let aimed = x * cos + z * sin;
        let gaze = &mut self.gaze;
        gaze.sweep += (aimed - gaze.aimed - gaze.sweep) * 0.4;
        gaze.aimed = aimed;
        gaze.is_unseen = wrap(self.rival.yaw - self.look - 180.0).abs() > UNSEEN_ANGLE;
    }

    pub(crate) fn out_of_sight(&mut self) -> f64 {
        if self.since(self.gaze.chosen_at) < 3 && self.gaze.side != 0.0 {
            return self.gaze.side;
        }
        let soon = self.gaze.aimed + self.gaze.sweep * 3.0;
        if soon.abs() >= CENTRED {
            self.gaze.side = -soon.signum();
        } else if self.gaze.side == 0.0 {
            self.gaze.side = self.dice.side();
        }
        self.gaze.chosen_at = Some(self.tick);
        self.gaze.side
    }
}
