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

    pub fn add_feature(&mut self) -> FeatureId {
        let feature_id = self.allocate_feature_id();
        let feature = Feature {
            id: feature_id,
            elements: Default::default(),
        };

        self.history.insert(self.timeline_position, feature);
        self.timeline_position += 1;

        self.regenerate();

        feature_id
    }

    pub fn remove_feature(&mut self, feature_id: FeatureId) -> Result<(), String> {
        let mut found = false;
        let mut index = 0;
        self.history.retain(|feature| {
            if feature.id == feature_id {
                if index < self.timeline_position {
                    self.timeline_position -= 1;
                }
                found = true;
                false
            } else {
                index += 1;
                true
            }
        });
        self.regenerate();
        match found {
            true => Ok(()),
            false => Err(format!("Feature {feature_id:?} not found!")),
        }
    }

    pub fn add_element(
        &mut self,
        feature_id: FeatureId,
        element_def: ElementDefinition,
        selectable: bool,
    ) -> Result<ElementId, String> {
        let element_id = self.allocate_element_id();
        let element = Element {
            id: element_id,
            def: element_def,
            selectable,
        };

        self.get_feature(feature_id)?.elements.push(element); // why doesn't this work?
        println!("{element_id:?}");

        self.regenerate();
        Ok(element_id)
    }

    pub fn remove_element(
        &mut self,
        feature_id: FeatureId,
        element_id: ElementId,
    ) -> Result<(), String> {
        // TODO: make sure something actually got deleted
        self.get_feature(feature_id)?
            .elements
            .retain(|element| element.id != element_id);
        self.regenerate();
        Ok(())
    }

    pub fn remove_elements_except(
        &mut self,
        feature_id: FeatureId,
        element_ids: &[ElementId],
    ) -> Result<(), String> {
        self.get_feature(feature_id)?.elements.retain(|element| {
            for element_id in element_ids {
                if element.id == *element_id {
                    return true;
                }
            }
            false
        });
        Ok(())
    }

    pub fn set_element_selectability(
        &mut self,
        feature_id: FeatureId,
        element_id: ElementId,
        selectable: bool,
    ) -> Result<(), String> {
        for element in self.get_feature(feature_id)?.elements.iter_mut() {
            if element.id == element_id {
                element.selectable = selectable;
                break;
            }
        }
        self.regenerate();
        Ok(())
    }

    fn get_feature(&mut self, feature_id: FeatureId) -> Result<&mut Feature, String> {
        for feature in self.history.iter_mut() {
            if feature.id == feature_id {
                return Ok(feature);
            }
        }
        Err(format!("FeatureId {feature_id:?} not found!"))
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
