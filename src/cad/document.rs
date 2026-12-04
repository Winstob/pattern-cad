use super::element::{LineDefinition, PointDefinition};
use super::expression::Expression;
use super::model::CadModel;
use crate::cad::element::{Element, ElementDefinition};
use crate::cad::ids::*;
use crate::cad::model::{CadModelElement, CadModelLine, CadModelPoint};
use glam::*;

pub struct CadDocument {
    model: CadModel,

    timeline: Vec<Element>,
    timeline_position: usize,

    next_element_id: ElementId,
}

impl CadDocument {
    pub fn new() -> Self {
        CadDocument {
            model: CadModel::new(),
            timeline: Vec::new(),
            timeline_position: 0,
            next_element_id: ElementId(0),
        }
    }

    pub fn get_model(&self) -> &CadModel {
        &self.model
    }

    fn allocate_element_id(&mut self) -> ElementId {
        let id = self.next_element_id;
        self.next_element_id = ElementId(self.next_element_id.0 + 1);
        id
    }

    pub fn new_element(
        &mut self,
        element_def: ElementDefinition,
    ) -> Result<ElementId, String> {
        let element_id = self.allocate_element_id();
        let element = Element {
            id: element_id,
            def: element_def,
            selectable: true,
        };
        self.timeline.insert(self.timeline_position, element);
        Ok(element_id)
    }

    pub fn remove_element(
        &mut self,
        element_id: ElementId,
    ) -> Result<(), String> {
        // TODO: make sure something actually got deleted
        self.timeline
            .retain(|element| element.id != element_id);
        Ok(())
    }

    pub fn get_element(&mut self, element_id: ElementId) -> Result<&mut Element, String> {
        for element in self.timeline.iter_mut() {
            if element.id == element_id {
                return Ok(element);
            }
        }
        Err(format!("ElementId {element_id:?} not found!"))
    }

    pub fn regenerate(&mut self) -> bool {
        // regenerate model with resolved coordinates from feature history
        self.model.clear();
        let mut prev_elements_solved = 0;
        loop {
            let mut num_elements: usize = 0;
            let mut elements_solved: usize = 0;
            for element in self.timeline.clone().iter() {
                num_elements += 1;
                if self.resolve_element(element) {
                    elements_solved += 1;
                }
            }
            if elements_solved == num_elements {
                return true;
            } else if elements_solved == prev_elements_solved {
                return false;
            }
            prev_elements_solved = elements_solved;
        }
    }

    /// Given a Cad element, resolve its final coordinates and store
    /// it in the CadModel. If the required information cannot be derived,
    /// return false. Otherwise if successful, return true.
    fn resolve_element(&mut self, element: &Element) -> bool {
        if self.model.element_exists(element.id) {
            return true;
        }
        match &element.def {
            ElementDefinition::Point(definition) => {
                let x: f32;
                let y: f32;
                match definition {
                    PointDefinition::Coordinates { x: raw_x, y: raw_y } => {
                        match Self::evaluate_expression(&raw_x) {
                            Some(val) => x = val as f32,
                            None => return false,
                        };
                        match Self::evaluate_expression(&raw_y) {
                            Some(val) => y = val as f32,
                            None => return false,
                        };
                    }
                }
                self.model.points.insert(
                    element.id,
                    CadModelElement {
                        element: CadModelPoint {
                            location: Vec2 { x, y },
                        },
                        selectable: element.selectable,
                    },
                );
            }
            ElementDefinition::Line(definition) => {
                let start: Vec2;
                let end: Vec2;
                match definition {
                    LineDefinition::Endpoints {
                        start: raw_start_id,
                        end: raw_end_id,
                    } => {
                        if let Some(start_raw) = self.model.points.get(&raw_start_id) {
                            start = start_raw.element.location
                        } else {
                            return false;
                        }
                        if let Some(end_raw) = self.model.points.get(&raw_end_id) {
                            end = end_raw.element.location
                        } else {
                            return false;
                        }
                    }
                }
                self.model.lines.insert(
                    element.id,
                    CadModelElement {
                        element: CadModelLine {
                            start: start,
                            end: end,
                        },
                        selectable: element.selectable,
                    },
                );
            }
        }
        return true;
    }

    fn evaluate_expression(expression: &Expression) -> Option<f64> {
        match expression {
            Expression::Constant(val) => Some(*val),
        }
    }
}
