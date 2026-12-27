//! A one-dimensional range for sliders, thumb positioning and dragging.
//! The same conversion is used for drawing and hit input at any DPI.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    min: f32,
    max: f32,
}

pub const GRID_WIDTH: Scale = Scale::new(136., 380.);
pub const DEFAULT_GRID_WIDTH: f32 = 226.;

impl Scale {
    pub const fn new(min: f32, max: f32) -> Self {
        assert!(min <= max);
        Self { min, max }
    }

    pub fn clamp(self, value: f32) -> f32 {
        value.clamp(self.min, self.max)
    }

    pub fn position(self, value: f32, start: f32, length: f32) -> f32 {
        if self.min == self.max || length <= 0. {
            return start;
        }
        start + (self.clamp(value) - self.min) * length / (self.max - self.min)
    }

    pub fn value_at(self, p: f32, start: f32, length: f32) -> f32 {
        if length <= 0. {
            return self.min;
        }
        self.min + (self.max - self.min) * ((p - start) / length).clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_round_trips_at_compact_and_full_widths() {
        for length in [72., 98., 98.5] {
            for n in [136., 226., 258., 380.] {
                let x = GRID_WIDTH.position(n, 953.5, length);
                assert!((GRID_WIDTH.value_at(x, 953.5, length) - n).abs() < 0.001);
            }
        }
    }

    #[test]
    fn dragging_outside_or_without_travel_is_bounded() {
        assert_eq!(GRID_WIDTH.value_at(-40., 0., 72.), 136.);
        assert_eq!(GRID_WIDTH.value_at(80., 0., 72.), 380.);
        assert_eq!(GRID_WIDTH.value_at(900., 0., 0.), 136.);
        let empty = Scale::new(0., 0.);
        assert_eq!(empty.position(5., 24., 50.), 24.);
        assert_eq!(empty.value_at(12., 24., 50.), 0.);
    }
}
