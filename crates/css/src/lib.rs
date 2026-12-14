mod cascade;
mod conditions;
mod properties;
mod scanner;
mod selector;
mod stylesheet;
#[cfg(test)]
mod test_tree;

pub use cascade::{Style, Styles, TextAlign};
pub use conditions::Screen;
pub use stylesheet::{Imports, NoImports, Stylesheet};

pub trait Element: Sized {
    fn name(&self) -> &str;
    fn attribute(&self, name: &str) -> Option<&str>;
    fn parent(&self) -> Option<Self>;
    fn previous_sibling(&self) -> Option<Self>;
    fn next_sibling(&self) -> Option<Self>;
    fn is_empty(&self) -> bool;
}
