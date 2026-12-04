use crate::cad::ids::ElementId;
use glam::*;
use std::collections::HashMap;

pub struct CadModel {
    pub points: HashMap<ElementId, CadModelElement<CadModelPoint>>,
    pub lines: HashMap<ElementId, CadModelElement<CadModelLine>>,
}

impl CadModel {
    pub fn new() -> Self {
        CadModel {
            points: HashMap::new(),
            lines: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.lines.clear();
    }

    pub fn element_exists(&self, element_id: ElementId) -> bool {
        self.points.contains_key(&element_id) || self.lines.contains_key(&element_id)
    }
}

pub struct CadModelElement<T> {
    pub element: T,
    pub selectable: bool,
}

#[derive(Debug)]
pub struct CadModelPoint {
    pub location: Vec2,
}

#[derive(Debug)]
pub struct CadModelLine {
    pub start: Vec2,
    pub end: Vec2,
}
