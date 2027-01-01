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
    Point(PointDefinition),
    Line(LineDefinition),
    EqualLengthConstraint(ElementId, ElementId),
    Dummy,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PointDefinition {
    Coordinates { x: Expression, y: Expression },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LineDefinition {
    Endpoints { start: ElementId, end: ElementId },
}
