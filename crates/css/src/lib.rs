mod cascade;
mod parser;
mod selector;

pub use cascade::{Style, Styles, TextAlign};

pub trait Element: Sized {
    fn name(&self) -> &str;
    fn id(&self) -> Option<&str>;
    fn has_class(&self, class: &str) -> bool;
    fn parent(&self) -> Option<Self>;
}
