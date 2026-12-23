#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Idle,
    Sampling,
    Magnifying,
}
#[derive(Clone, Copy)]
pub enum Command {
    Select,
    Zoom,

    Cancel,
}
impl Mode {
    pub fn next(self, command: Command, valid: bool) -> Self {
        match (self, command) {
            (Self::Idle, Command::Select) | (Self::Magnifying, Command::Select) => Self::Sampling,
            (Self::Sampling, Command::Zoom) if valid => Self::Magnifying,
            (_, Command::Cancel) => Self::Idle,
            _ => self,
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
impl RectPx {
    pub fn between(a: (i32, i32), b: (i32, i32)) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            width: (a.0 - b.0).abs(),
            height: (a.1 - b.1).abs(),
        }
    }
    pub fn valid(self) -> bool {
        self.width >= 8 && self.height >= 8
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flow() {
        use Command::*;
        use Mode::*;
        assert_eq!(Idle.next(Select, false), Sampling);
        assert_eq!(Sampling.next(Zoom, false), Sampling);
        assert_eq!(Sampling.next(Zoom, true), Magnifying);
        assert_eq!(Magnifying.next(Select, true), Sampling);
        assert_eq!(Magnifying.next(Cancel, true), Idle);
    }
    #[test]
    fn reverse_drag() {
        assert_eq!(
            RectPx::between((-10, 20), (-50, 2)),
            RectPx {
                x: -50,
                y: 2,
                width: 40,
                height: 18
            }
        );
    }
}
