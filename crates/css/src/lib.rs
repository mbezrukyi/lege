pub mod cascade;
mod colour;
mod conditions;
pub mod counter_style;
mod properties;
mod scanner;
mod selector;
pub mod stylesheet;
mod table_attributes;
#[cfg(test)]
mod test_tree;

pub use stylesheet::Stylesheet;

pub trait Element: Sized {
    fn name(&self) -> &str;
    fn attribute(&self, name: &str) -> Option<&str>;
    fn parent(&self) -> Option<Self>;
    fn previous_sibling(&self) -> Option<Self>;
    fn next_sibling(&self) -> Option<Self>;
    fn is_empty(&self) -> bool;
}
