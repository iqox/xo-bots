use super::Brain;

pub(crate) const BODY: f64 = 0.3;

pub(crate) type Point = [f64; 3];

pub(crate) fn wrap(degrees: f64) -> f64 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

pub(crate) fn flat_between(one: Point, other: Point) -> f64 {
    (one[0] - other[0]).hypot(one[2] - other[2])
}

pub(crate) fn ahead(yaw: f64) -> [f64; 2] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [-sin, cos]
}

impl Brain {
    pub(crate) fn is_inside(&self, at: Point) -> bool {
        at[0].abs() < self.half && at[2].abs() < self.half
    }

    pub(crate) fn room(&self, at: Point, [x, z]: [f64; 2]) -> f64 {
        let free = |place: f64, way: f64| {
            if way.abs() > 0.35 {
                (self.half - BODY - way.signum() * place) / way.abs()
            } else {
                f64::INFINITY
            }
        };
        free(at[0], x).min(free(at[2], z))
    }

    pub(crate) fn clearance(&self, at: Point) -> f64 {
        self.half - BODY - at[0].abs().max(at[2].abs())
    }

    pub(crate) fn towards_rival(&self) -> [f64; 2] {
        let flat = self.flat.max(0.001);
        [
            (self.rival.at[0] - self.at[0]) / flat,
            (self.rival.at[2] - self.at[2]) / flat,
        ]
    }
}
