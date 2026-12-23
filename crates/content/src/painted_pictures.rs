use crate::{Length, PictureFile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaintedPicturesIndex(pub usize);

#[derive(Debug, Clone, PartialEq)]
pub struct PaintedPicture {
    pub file: PictureFile,
    pub size: PaintedSize,
    pub position: PaintedPosition,
    pub repeat: Repeats,
    pub origin: BoxArea,
    pub clip: BoxArea,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintedSize {
    Contain,
    Cover,
    Given { width: Length, height: Length },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintedPosition {
    pub horizontal: Offset,
    pub vertical: Offset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offset {
    pub share_of_free_room: f32,
    pub distance: Length,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repeats {
    pub horizontal: Repeat,
    pub vertical: Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Repeat,
    Space,
    Round,
    Once,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxArea {
    Border,
    Padding,
    Content,
}
