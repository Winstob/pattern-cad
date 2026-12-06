use crate::cad::element::Element;
use crate::cad::ids::ElementId;

pub enum Action {
    CreateElement(Element),
    DeleteElement(ElementId),
}
