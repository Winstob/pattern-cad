use super::constraint_solver::ConstraintSolver;
use super::expression::Expression;
use super::model::CadModel;
use crate::cad::action::Action;
use crate::cad::element::{Element, ElementDefinition};
use crate::cad::ids::*;
use crate::cad::model::{CadModelElement, CadModelLine, CadModelPoint};
use glam::*;
use std::collections::HashMap;
use std::collections::HashSet;

pub struct CadDocument {
    model: CadModel,

    timeline: Vec<Element>,
    timeline_position: usize,

    in_progress_transaction: Option<Vec<ElementChange>>,
    transaction_history: Vec<Vec<ElementChange>>,
    transaction_future: Vec<Vec<ElementChange>>,

    next_element_id: ElementId,
    freed_element_ids: HashSet<ElementId>,
}

#[derive(Debug, Clone, PartialEq)]
struct ElementChange(Option<ElementState>, Option<ElementState>); // (old, new)
#[derive(Debug, Clone, PartialEq)]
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
            freed_element_ids: HashSet::new(),
        }
    }

    pub fn get_model(&self) -> &CadModel {
        &self.model
    }

    fn allocate_element_id(&mut self) -> ElementId {
        let id: ElementId;
        if let Some(found_val) = self.freed_element_ids.iter().next() {
            let found_val = found_val.clone();
            id = self.freed_element_ids.take(&found_val).unwrap();
        } else {
            id = self.next_element_id;
            self.next_element_id = ElementId(self.next_element_id.0 + 1);
        }
        println!("Allocated Element ID {id:?}");
        id
    }

    fn free_element_id(&mut self, element_id: ElementId) -> Result<(), String> {
        if element_id >= self.next_element_id || self.freed_element_ids.contains(&element_id) {
            return Err(format!(
                "Element ID {element_id:?} not allocated, so can't be freed"
            ));
        } else {
            self.freed_element_ids.insert(element_id);
            Ok(())
        }
    }

    fn unfree_element_id(&mut self, element_id: ElementId) -> Result<(), String> {
        // sounds dumb, because it probably is. allocate a specific element ID.
        if self.freed_element_ids.remove(&element_id) {
            Ok(())
        } else {
            return Err(format!("Element ID {element_id:?} already allocated!"));
        }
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
        match action {
            Action::CreateElement(element) => {
                self.timeline
                    .insert(self.timeline_position, element.clone());

                // no coalescing to be done for creations
                let transaction = &mut self.in_progress_transaction.as_mut().unwrap();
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
                        self.free_element_id(element_id)?;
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

                let transaction = &mut self.in_progress_transaction.as_mut().unwrap();
                transaction.push(ElementChange(
                    Some(ElementState {
                        timeline_position: Some(timeline_idx),
                        element: deleted_element,
                    }),
                    None,
                ));

                self.timeline_position -= 1;
            }
        }
        Ok(())
    }

    pub fn commit_transaction(&mut self) -> Result<(), String> {
        if self.in_progress_transaction.is_none() {
            return Err("No transaction in progress!".to_string());
        }
        let mut curr_transaction = self.in_progress_transaction.take().unwrap();
        curr_transaction.retain(|element_change| element_change.0 != element_change.1);
        self.transaction_history.push(curr_transaction);
        self.transaction_future.clear();
        Ok(())
    }

    pub fn cancel_transaction(&mut self) -> Result<(), String> {
        if self.in_progress_transaction.is_none() {
            //return Err("No transaction in progress!".to_string());
            return Ok(());
        }
        let changes = self.in_progress_transaction.take().unwrap();
        self.apply_element_changes(changes, true)?;
        Ok(())
    }

    fn apply_element_changes(
        &mut self,
        changes: Vec<ElementChange>,
        reverse: bool,
    ) -> Result<(), String> {
        let changes_iter: Box<dyn Iterator<Item = ElementChange>> = match reverse {
            false => Box::new(changes.into_iter()),
            true => Box::new(changes.into_iter().rev()),
        };
        for change in changes_iter {
            let state_from;
            let state_to;
            match reverse {
                false => {
                    state_from = change.0;
                    state_to = change.1;
                }
                true => {
                    state_from = change.1;
                    state_to = change.0;
                }
            }
            match (state_from, state_to) {
                (Some(curr_element_state), None) => {
                    if let Some(timeline_idx) = curr_element_state.timeline_position {
                        self.free_element_id(curr_element_state.element.id)?;
                        self.timeline.remove(timeline_idx);
                        self.timeline_position -= 1;
                    }
                }
                (Some(curr_element_state), Some(to_element_state)) => {
                    if let Some(timeline_idx) = curr_element_state.timeline_position {
                        self.free_element_id(curr_element_state.element.id)?;
                        self.timeline.remove(timeline_idx);
                        self.timeline_position -= 1;
                    }
                    if let Some(timeline_idx) = to_element_state.timeline_position {
                        self.unfree_element_id(to_element_state.element.id)?;
                        self.timeline.insert(timeline_idx, to_element_state.element);
                        self.timeline_position += 1;
                    }
                }
                (None, Some(to_element_state)) => {
                    if let Some(timeline_idx) = to_element_state.timeline_position {
                        self.unfree_element_id(to_element_state.element.id)?;
                        self.timeline.insert(timeline_idx, to_element_state.element);
                        self.timeline_position += 1;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn undo_transaction(&mut self) -> Result<(), String> {
        if let Some(transaction) = self.transaction_history.pop() {
            self.apply_element_changes(transaction.clone(), true)?;
            self.transaction_future.push(transaction);
        }
        Ok(())
    }

    pub fn redo_transaction(&mut self) -> Result<(), String> {
        if let Some(transaction) = self.transaction_future.pop() {
            self.apply_element_changes(transaction.clone(), false)?;
            self.transaction_history.push(transaction);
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

    pub fn regenerate(&mut self) -> Result<(), String> {
        // regenerate model with resolved coordinates from feature history
        self.model.clear();
        let mut constraint_solver = ConstraintSolver::new();
        let mut equations = Vec::<Expression>::new();
        // this loop should work because element in the timeline should not depend on future
        // elements. so we should be able to just make anything, as long as its in timeline order.
        for element in self.timeline.iter() {
            match &element.def {
                ElementDefinition::Point(x, y) => {
                    constraint_solver.add_variable(element.id, "x", x.solve(&HashMap::default())?);
                    constraint_solver.add_variable(element.id, "y", y.solve(&HashMap::default())?);
                }

                ElementDefinition::Line(start, end) => {
                    let x_start_var_id = constraint_solver.get_variable(*start, "x")?;
                    let y_start_var_id = constraint_solver.get_variable(*start, "y")?;
                    let x_end_var_id = constraint_solver.get_variable(*end, "x")?;
                    let y_end_var_id = constraint_solver.get_variable(*end, "y")?;
                    let x_dist = constraint_solver.get_variable_value(x_end_var_id)?
                        - constraint_solver.get_variable_value(x_start_var_id)?;
                    let y_dist = constraint_solver.get_variable_value(y_end_var_id)?
                        - constraint_solver.get_variable_value(y_start_var_id)?;
                    let len_var_id = constraint_solver.add_variable(
                        element.id,
                        "length",
                        (x_dist * x_dist + y_dist * y_dist).sqrt(),
                    );
                    equations.push(Expression::Subtract(
                        Box::new(Expression::Add(
                            Box::new(Expression::Multiply(
                                Box::new(Expression::Subtract(
                                    Box::new(Expression::Variable(x_end_var_id)),
                                    Box::new(Expression::Variable(x_start_var_id)),
                                )),
                                Box::new(Expression::Subtract(
                                    Box::new(Expression::Variable(x_end_var_id)),
                                    Box::new(Expression::Variable(x_start_var_id)),
                                )),
                            )),
                            Box::new(Expression::Multiply(
                                Box::new(Expression::Subtract(
                                    Box::new(Expression::Variable(y_end_var_id)),
                                    Box::new(Expression::Variable(y_start_var_id)),
                                )),
                                Box::new(Expression::Subtract(
                                    Box::new(Expression::Variable(y_end_var_id)),
                                    Box::new(Expression::Variable(y_start_var_id)),
                                )),
                            )),
                        )),
                        Box::new(Expression::Multiply(
                            Box::new(Expression::Variable(len_var_id)),
                            Box::new(Expression::Variable(len_var_id)),
                        )),
                    ));
                }

                ElementDefinition::EqualLengthConstraint(first, second) => {
                    let first_var_id = constraint_solver.get_variable(*first, "length")?;
                    let second_var_id = constraint_solver.get_variable(*second, "length")?;
                    equations.push(Expression::Subtract(
                        Box::new(Expression::Variable(first_var_id)),
                        Box::new(Expression::Variable(second_var_id)),
                    ));
                }

                ElementDefinition::Dummy => {
                    return Err("Dummy element should never be constructed!".to_owned());
                }
            }
        }

        constraint_solver.solve(equations)?;
        for element in self.timeline.iter() {
            match &element.def {
                ElementDefinition::Point(..) => {
                    let x = constraint_solver
                        .get_variable_value(constraint_solver.get_variable(element.id, "x")?)?;
                    let y = constraint_solver
                        .get_variable_value(constraint_solver.get_variable(element.id, "y")?)?;

                    self.model.points.insert(
                        element.id,
                        CadModelElement {
                            element: CadModelPoint {
                                location: Vec2 {
                                    x: x as f32,
                                    y: y as f32,
                                },
                            },
                            selectable: element.selectable,
                        },
                    );
                }
                ElementDefinition::Line(start_id, end_id) => {
                    let start: Vec2 = self.model.points.get(&start_id).unwrap().element.location;
                    let end: Vec2 = self.model.points.get(&end_id).unwrap().element.location;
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
                _ => (),
            }
        }
        Ok(())
    }
}
