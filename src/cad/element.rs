use crate::cad::expression::Expression;
use crate::cad::ids::ElementId;

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub id: ElementId,
    pub def: ElementDefinition,
    pub selectable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElementDefinition {
    Point(Expression, Expression), // x, y
    Line(ElementId, ElementId),    // start, end points
    EqualLengthConstraint(ElementId, ElementId),
    Dummy,
}
