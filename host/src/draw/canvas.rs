//! The few things that all drawing here comes down to: figures, lines, texts and pictures. Each system does them in its own way.
//! Places are those of the game's picture.

#[cfg(windows)]
#[path = "canvas/direct2d.rs"]
mod made;
#[cfg(target_os = "android")]
#[path = "canvas/android.rs"]
mod made;

pub use made::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct At { pub x: f32, pub y: f32 }
pub fn at(x: f32, y: f32) -> At { At { x, y } }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

impl Spot {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn less(&self, by: f32) -> Spot { Spot { x: self.x + by, y: self.y + by, w: (self.w - 2.0 * by).max(0.0), h: (self.h - 2.0 * by).max(0.0) } }
}

/// What can be filled, drawn around, or cut out.
pub enum Figure {
    /// A rectangle with corners of this radius, at most half of its sides.
    Round(Spot, f32),
    Disc(Spot),
    /// Closed: from a point on, step by step.
    Shape(At, Vec<Step>),
}
pub enum Step { Line(At), /// A quarter of a circle with this radius, against the clock.
    Arc(At, f32) }

/// Height of a line of text for a size of 1, and where in it the letters stand. The same for every font, so that a panel
/// does not depend on which one is installed.
pub const LINE: f32 = 1.3;
pub const BASE: f32 = 1.03;
