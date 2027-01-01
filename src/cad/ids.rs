#[derive(Debug, Copy, Clone, Eq, Hash, PartialEq, PartialOrd)]
pub struct ElementId(pub u32); // need to be compatible with gpu types, so this should
// probably stay u32.

impl std::fmt::Display for ElementId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
