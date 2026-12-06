use super::element::{LineDefinition, PointDefinition};
use super::expression::Expression;
use super::model::CadModel;
use crate::cad::action::Action;
use crate::cad::element::{Element, ElementDefinition};
use crate::cad::ids::*;
use crate::cad::model::{CadModelElement, CadModelLine, CadModelPoint};
use glam::*;

pub struct CadDocument {
    model: CadModel,

    timeline: Vec<Element>,
    timeline_position: usize,

    in_progress_transaction: Option<Vec<ElementChange>>,
    transaction_history: Vec<Vec<ElementChange>>,
    transaction_future: Vec<Vec<ElementChange>>,

    next_element_id: ElementId,
}

#[derive(Debug, Clone)]
struct ElementChange(Option<ElementState>, Option<ElementState>); // (old, new)
#[derive(Debug, Clone)]
struct ElementState {
    timeline_position: Option<usize>,
    element: Element,
}

impl CadDocument {
    pub fn new() -> Self {
        CadDocument {
            model: CadModel::new(),
            timeline: Vec::new(),
            timeline_position: 0,
            in_progress_transaction: None,
            transaction_history: Vec::new(),
            transaction_future: Vec::new(),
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

    pub fn begin_transaction(&mut self) -> Result<(), String> {
        match self.in_progress_transaction {
            Some(_) => Err("Transaction already in progress!".to_string()),
            None => {
                self.in_progress_transaction = Some(Vec::new());
                Ok(())
            }
        }
    }

    fn apply_action(&mut self, action: Action) -> Result<(), String> {
        if self.in_progress_transaction.is_none() {
            return Err("No transaction in progress!".to_string());
        }
        let transaction = &mut self.in_progress_transaction.as_mut().unwrap();
        match action {
            Action::CreateElement(element) => {
                self.timeline
                    .insert(self.timeline_position, element.clone());

                // no coalescing to be done for creations
                transaction.push(ElementChange(
                    None,
                    Some(ElementState {
                        timeline_position: Some(self.timeline_position),
                        element,
                    }),
                ));

                self.timeline_position += 1;
            }
            Action::DeleteElement(element_id) => {
                let mut found_timeline_idx = None;
                let mut deleted_element = Element {
                    id: ElementId(0),
                    def: ElementDefinition::Dummy,
                    selectable: false,
                }; // not actually used, this is just here for compiler warnings
                for timeline_idx in (0..self.timeline_position).rev() {
                    if self.timeline[timeline_idx].id == element_id {
                        found_timeline_idx = Some(timeline_idx);
                        deleted_element = self.timeline[timeline_idx].clone();
                        self.timeline.remove(timeline_idx);
                        break;
                    }
                }
                if found_timeline_idx.is_none() {
                    return Err(
                        "DeleteElement element_id not found in visible timeline!".to_string()
                    );
                }
                let timeline_idx = found_timeline_idx.unwrap();

                // coalesce
                let mut found_action_idx = None;
                for action_idx in (0..transaction.len()).rev() {
                    if let Some(element_state) = &mut transaction[action_idx].1 {
                        if element_state.element.id == element_id {
                            found_action_idx = Some(action_idx);
                            break;
                        }
                    }
                }
                if let Some(action_idx) = found_action_idx {
                    transaction[action_idx].1 = None;
                } else {
                    transaction.push(ElementChange(
                        Some(ElementState {
                            timeline_position: Some(timeline_idx),
                            element: deleted_element,
                        }),
                        None,
                    ));
                }

                self.timeline_position -= 1;
            }
        }
        Ok(())
    }

    pub fn commit_transaction(&mut self) -> Result<(), String> {
        if self.in_progress_transaction.is_none() {
            return Err("No transaction in progress!".to_string());
        }
        self.transaction_history
            .push(self.in_progress_transaction.take().unwrap());
        self.transaction_future.clear();
        Ok(())
    }

    pub fn cancel_transaction(&mut self) -> Result<(), String> {
        if self.in_progress_transaction.is_none() {
            return Err("No transaction in progress!".to_string());
        }
        for change in self.in_progress_transaction.take().unwrap().iter().rev() {
            match (change.0.clone(), change.1.clone()) {
                (None, Some(curr_element_state)) => {
                    if let Some(timeline_idx) = curr_element_state.timeline_position {
                        self.timeline.remove(timeline_idx);
                        self.timeline_position -= 1;
                    }
                }
                (Some(prev_element_state), Some(curr_element_state)) => {
                    if let Some(timeline_idx) = curr_element_state.timeline_position {
                        self.timeline.remove(timeline_idx);
                        self.timeline_position -= 1;
                    }
                    if let Some(timeline_idx) = prev_element_state.timeline_position {
                        self.timeline
                            .insert(timeline_idx, prev_element_state.element);
                        self.timeline_position += 1;
                    }
                }
                (Some(prev_element_state), None) => {
                    if let Some(timeline_idx) = prev_element_state.timeline_position {
                        self.timeline
                            .insert(timeline_idx, prev_element_state.element);
                        self.timeline_position += 1;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn new_element(&mut self, element_def: ElementDefinition) -> Result<ElementId, String> {
        let element_id = self.allocate_element_id();
        let element = Element {
            id: element_id,
            def: element_def,
            selectable: true,
        };
        self.apply_action(Action::CreateElement(element))?;
        Ok(element_id)
    }

    pub fn remove_element(&mut self, element_id: ElementId) -> Result<(), String> {
        // TODO: make sure something actually got deleted
        //self.timeline.retain(|element| element.id != element_id);
        self.apply_action(Action::DeleteElement(element_id))?;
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
            ElementDefinition::Dummy => {}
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
