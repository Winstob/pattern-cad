use crate::cad::expression::Expression;
use crate::cad::ids::ElementId;

#[derive(Debug)]
pub struct Element {
    pub id: ElementId,
    pub def: ElementDefinition,
    pub selectable: bool,
}

#[derive(Debug)]
pub enum ElementDefinition {
    Point(PointDefinition),
    Line(LineDefinition),
}

#[derive(Debug)]
pub enum PointDefinition {
    Coordinates { x: Expression, y: Expression },
}

#[derive(Debug)]
pub enum LineDefinition {
    Endpoints { start: ElementId, end: ElementId },
}
