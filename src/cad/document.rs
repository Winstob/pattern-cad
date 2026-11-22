use super::element::{LineDefinition, PointDefinition};
use super::expression::Expression;
use super::feature::Feature;
use super::model::CadModel;
use crate::cad::element::{Element, ElementDefinition};
use crate::cad::ids::*;
use crate::cad::model::{CadModelElement, CadModelLine, CadModelPoint};
use glam::*;

pub struct CadDocument {
    model: CadModel,

    history: Vec<Feature>,
    timeline_position: usize,

    next_element_id: ElementId,
    next_feature_id: FeatureId,
}

impl CadDocument {
    pub fn new() -> Self {
        CadDocument {
            model: CadModel::new(),
            history: Vec::new(),
            timeline_position: 0,
            next_element_id: ElementId(0),
            next_feature_id: FeatureId(0),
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

    fn allocate_feature_id(&mut self) -> FeatureId {
        let id = self.next_feature_id;
        self.next_feature_id = FeatureId(self.next_feature_id.0 + 1);
        id
    }

    pub fn add_point(&mut self, def: PointDefinition) {
        //println!("Add point: {:?}", def);
        let element_id = self.allocate_element_id();
        let point = Element {
            id: element_id,
            def: ElementDefinition::Point(def),
        };

        let feature_id = self.allocate_feature_id();
        let feature = Feature {
            id: feature_id,
            elements: vec![point],
        };

        self.history.insert(self.timeline_position, feature);
        self.timeline_position += 1;

        self.regenerate();
    }

    fn regenerate(&mut self) -> bool {
        // regenerate model with resolved coordinates from feature history
        self.model.clear();
        let mut prev_elements_solved = 0;
        loop {
            let mut num_elements: usize = 0;
            let mut elements_solved: usize = 0;
            for feature in self.history.iter() {
                for element in feature.elements.iter() {
                    num_elements += 1;
                    if Self::resolve_element(&element, &mut self.model) {
                        elements_solved += 1;
                    }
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
    fn resolve_element(element: &Element, model: &mut CadModel) -> bool {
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
                model.points.insert(
                    element.id,
                    CadModelElement {
                        element: CadModelPoint {
                            location: Vec2 { x, y },
                        },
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
                        if let Some(start_raw) = model.points.get(raw_start_id) {
                            start = start_raw.element.location
                        } else {
                            return false;
                        }
                        if let Some(end_raw) = model.points.get(raw_end_id) {
                            end = end_raw.element.location
                        } else {
                            return false;
                        }
                    }
                }
                model.lines.insert(
                    element.id,
                    CadModelElement {
                        element: CadModelLine {
                            start: start,
                            end: end,
                        },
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
