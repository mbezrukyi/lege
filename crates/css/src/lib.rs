mod backgrounds;
pub mod cascade;
mod colour;
mod conditions;
pub mod counter_style;
pub mod directionality;
pub mod fonts;
mod properties;
mod scanner;
mod selector;
pub mod stylesheet;
mod table_attributes;
#[cfg(test)]
mod test_tree;

pub use backgrounds::{Offset, PaintedPicture, PaintedPosition, PaintedSize};
pub use content::{BoxArea, Repeat, Repeats};
pub use stylesheet::Stylesheet;

pub enum Child<'a, E> {
    Element(E),
    Text(&'a str),
}

pub trait Element: Sized {
    fn name(&self) -> &str;
    fn attribute(&self, name: &str) -> Option<&str>;
    fn parent(&self) -> Option<Self>;
    fn previous_sibling(&self) -> Option<Self>;
    fn next_sibling(&self) -> Option<Self>;
    fn children(&self) -> impl Iterator<Item = Child<'_, Self>>;
}
