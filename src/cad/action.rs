use crate::cad::element::Element;
use crate::cad::ids::ElementId;

pub enum Action {
    CreateElement(Element),
    DeleteElement(ElementId),
}

pub struct ActionGroup {
    pub actions: Vec<Action>,
}

impl ActionGroup {
    pub fn new() -> Self {
        ActionGroup {
            actions: Vec::new(),
        }
    }
}
