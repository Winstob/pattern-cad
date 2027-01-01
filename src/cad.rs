mod action;
mod constraint_solver;
mod document;
mod element;
mod expression;
pub mod ids;
pub mod model;
pub mod tool;
pub mod view;

use crate::cad::ids::ElementId;
use crate::cad::model::CadModel;
use crate::commands::UiCommand;
use crate::ui::{ViewportEvent, ViewportInput};
use document::CadDocument;
use element::{ElementDefinition, LineDefinition, PointDefinition};
use expression::Expression;
use tool::*;
use view::CadView;

pub struct CadEngine {
    document: Option<CadDocument>,
    active_tool: CadTool,
    hovered_element: Option<ElementId>,
    view: CadView,
}

impl CadEngine {
    pub fn new() -> Self {
        CadEngine {
            document: None,
            active_tool: CadTool::Select,
            hovered_element: None,
            view: CadView::default(),
        }
    }

    pub fn get_model(&self) -> Option<&CadModel> {
        match &self.document {
            Some(doc) => Some(doc.get_model()),
            None => None,
        }
    }

    pub fn get_view(&self) -> &CadView {
        &self.view
    }

    pub fn handle_ui_command(&mut self, cmd: UiCommand) -> Result<(), String> {
        match cmd {
            UiCommand::NewDocument => {
                self.document = Some(CadDocument::new());
                self.active_tool = CadTool::Select;
            }
            UiCommand::OpenDocument => {
                println!("Open File!");
                self.active_tool = CadTool::Select;
            }
            UiCommand::SelectTool { tool } => {
                self.active_tool = tool;
            }
            UiCommand::CancelTool => match self.active_tool {
                CadTool::DrawLine(drawline_state) => match drawline_state {
                    DrawLineState::PickStart => self.active_tool = CadTool::Select,
                    DrawLineState::PickEnd { .. } => {
                        let model = self.document.as_mut().unwrap();
                        model.cancel_transaction()?;
                        self.active_tool = CadTool::DrawLine(DrawLineState::PickStart);
                    }
                },
                _ => self.active_tool = CadTool::Select,
            },
            UiCommand::Undo => {
                if let Some(model) = self.document.as_mut() {
                    model.cancel_transaction()?;
                    model.undo_transaction()?;
                    self.active_tool = CadTool::Select;
                }
            }
            UiCommand::Redo => {
                if let Some(model) = self.document.as_mut() {
                    model.cancel_transaction()?;
                    model.redo_transaction()?;
                    self.active_tool = CadTool::Select;
                }
            }
        }
        Ok(())
    }

    pub fn handle_input(
        &mut self,
        input: &mut ViewportInput,
        pixels_per_mm: f32,
    ) -> Result<(), String> {
        let model = match self.document {
            Some(_) => self.document.as_mut().unwrap(),
            None => return Ok(()),
        };
        for event in input.take_pending_events() {
            match (&self.active_tool, event) {
                (CadTool::DrawPoint, ViewportEvent::Click { position }) => {
                    let world_pos =
                        self.view
                            .viewport_to_world(&position, &input.viewport_size, pixels_per_mm);
                    model.begin_transaction()?;
                    let _feature_id = model.new_element(ElementDefinition::Point(
                        PointDefinition::Coordinates {
                            x: Expression::Constant(world_pos.x.into()),
                            y: Expression::Constant(world_pos.y.into()),
                        },
                    ))?;
                    model.commit_transaction()?;
                }
                (
                    CadTool::DrawLine(DrawLineState::PickStart),
                    ViewportEvent::Click { position },
                ) => {
                    let world_pos =
                        self.view
                            .viewport_to_world(&position, &input.viewport_size, pixels_per_mm);

                    model.begin_transaction()?;
                    let (owns_start_point, start_point_id) = match self.hovered_element {
                        Some(selection) => (false, selection),
                        None => (
                            true,
                            model.new_element(ElementDefinition::Point(
                                PointDefinition::Coordinates {
                                    x: Expression::Constant(world_pos.x.into()),
                                    y: Expression::Constant(world_pos.y.into()),
                                },
                            ))?,
                        ),
                    };
                    let line_id =
                        model.new_element(ElementDefinition::Line(LineDefinition::Endpoints {
                            start: start_point_id,
                            end: start_point_id,
                        }))?;

                    self.active_tool = CadTool::DrawLine(DrawLineState::PickEnd {
                        line_id,
                        owns_start_point,
                        owns_end_point: false,
                    });
                }
                (
                    CadTool::DrawLine(DrawLineState::PickEnd {
                        line_id,
                        owns_start_point: _,
                        owns_end_point,
                    }),
                    ViewportEvent::Click { position: _ },
                ) => {
                    // MouseMoved event handles where to place the line, so we
                    // just have to update the selectability and state here.
                    if *owns_end_point {
                        let end_point_id = match &model.get_element(*line_id)?.def {
                            ElementDefinition::Line(LineDefinition::Endpoints {
                                start: _,
                                end,
                            }) => *end,
                            def => {
                                return Err(format!(
                                    "Couldn't get endpoint from in-progress line element: {def:?}"
                                ));
                            }
                        };
                        model.get_element(end_point_id)?.selectable = true;
                    }
                    model.get_element(*line_id)?.selectable = true;
                    model.commit_transaction()?;

                    // start the next line
                    model.begin_transaction()?;
                    let start_point_id = match &model.get_element(*line_id)?.def {
                        ElementDefinition::Line(LineDefinition::Endpoints { start: _, end }) => {
                            *end
                        }
                        def => {
                            return Err(format!(
                                "Couldn't get endpoint from in-progress line element: {def:?}"
                            ));
                        }
                    };
                    let line_id = model
                        .new_element(ElementDefinition::Line(LineDefinition::Endpoints {
                            start: start_point_id,
                            end: start_point_id,
                        }))
                        .expect("Feature should already exist during creation");

                    self.active_tool = CadTool::DrawLine(DrawLineState::PickEnd {
                        line_id: line_id,
                        owns_start_point: false,
                        owns_end_point: false,
                    });
                }
                (
                    CadTool::DrawLine(DrawLineState::PickEnd {
                        line_id,
                        owns_start_point,
                        owns_end_point,
                    }),
                    ViewportEvent::MouseMoved { position },
                ) => 'arm: {
                    let world_pos =
                        self.view
                            .viewport_to_world(&position, &input.viewport_size, pixels_per_mm);

                    let (start_point_id, end_point_id) = match &model.get_element(*line_id)?.def {
                        ElementDefinition::Line(LineDefinition::Endpoints { start, end }) => {
                            (*start, *end)
                        }
                        def => {
                            return Err(format!(
                                "Couldn't get endpoint from in-progress line element: {def:?}"
                            ));
                        }
                    };

                    let (owns_end_point_new, end_point_id_new) = match self.hovered_element {
                        Some(selection) => {
                            // don't do anything unless the new endpoint is a Point
                            if let Ok(element) = model.get_element(selection)
                                && matches!(element.def, ElementDefinition::Point(..))
                            {
                                (false, selection)
                            } else {
                                break 'arm;
                            }
                        }
                        None => (
                            true,
                            model.new_element(ElementDefinition::Point(
                                PointDefinition::Coordinates {
                                    x: Expression::Constant(world_pos.x.into()),
                                    y: Expression::Constant(world_pos.y.into()),
                                },
                            ))?,
                        ),
                    };

                    if *owns_end_point {
                        model.remove_element(end_point_id)?;
                    }
                    model.remove_element(*line_id)?;

                    let line_id =
                        model.new_element(ElementDefinition::Line(LineDefinition::Endpoints {
                            start: start_point_id,
                            end: end_point_id_new,
                        }))?;
                    if owns_end_point_new {
                        model.get_element(end_point_id_new)?.selectable = false;
                    }
                    model.get_element(line_id)?.selectable = false;

                    self.active_tool = CadTool::DrawLine(DrawLineState::PickEnd {
                        line_id,
                        owns_start_point: *owns_start_point,
                        owns_end_point: owns_end_point_new,
                    });
                }
                (
                    CadTool::EqualLengthConstraint(EqualLengthConstraintState::PickStart),
                    ViewportEvent::Click { position: _ },
                ) => match self.hovered_element {
                    Some(selection) => {
                        if let Ok(element) = model.get_element(selection)
                            && matches!(element.def, ElementDefinition::Line(..))
                        {
                            self.active_tool = CadTool::EqualLengthConstraint(
                                EqualLengthConstraintState::PickEnd {
                                    start_element_id: element.id,
                                },
                            );
                        }
                    }
                    _ => (),
                },
                (
                    CadTool::EqualLengthConstraint(EqualLengthConstraintState::PickEnd {
                        start_element_id,
                    }),
                    ViewportEvent::Click { position: _ },
                ) => {
                    let end_element_id_opt = match self.hovered_element {
                        Some(selection) => {
                            if let Ok(element) = model.get_element(selection)
                                && matches!(element.def, ElementDefinition::Line(..))
                                && element.id != *start_element_id
                            {
                                Some(element.id)
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    if let Some(end_element_id) = end_element_id_opt {
                        model.begin_transaction()?;
                        model.new_element(ElementDefinition::EqualLengthConstraint(
                            *start_element_id,
                            end_element_id,
                        ))?;
                        model.commit_transaction()?;
                        self.active_tool =
                            CadTool::EqualLengthConstraint(EqualLengthConstraintState::PickStart);
                    }
                }
                (_tool, _event) => (),
            }
        }
        model.regenerate()?;
        Ok(())
    }

    pub fn set_hovered_element(&mut self, element_id: Option<ElementId>) {
        //println!("Hovered Element: {element_id:?}");
        self.hovered_element = element_id;
    }

    pub fn get_hovered_element(&self) -> Option<ElementId> {
        self.hovered_element
    }
}
