#[derive(Debug, Copy, Clone, Eq, Hash, PartialEq, PartialOrd)]
pub struct ElementId(pub u32); // need to be compatible with gpu types, so this should
// probably stay u32.
