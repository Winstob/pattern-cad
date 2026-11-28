mod document;
mod element;
mod expression;
mod feature;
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
use tool::{CadTool, DrawLineState};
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

    pub fn handle_ui_command(&mut self, cmd: UiCommand) {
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
        }
    }

    pub fn handle_input(&mut self, input: &mut ViewportInput, pixels_per_mm: f32) {
        for event in input.take_pending_events() {
            match (&self.active_tool, event) {
                (CadTool::DrawPoint, ViewportEvent::Click { position }) => {
                    let world_pos =
                        self.view
                            .viewport_to_world(&position, &input.viewport_size, pixels_per_mm);
                    let model = self
                        .document
                        .as_mut()
                        .expect("Model should be loaded before adding geometry!");
                    let feature_id = model.add_feature();
                    model.add_element(
                        feature_id,
                        ElementDefinition::Point(PointDefinition::Coordinates {
                            x: Expression::Constant(world_pos.x.into()),
                            y: Expression::Constant(world_pos.y.into()),
                        }),
                    );
                }
                (CadTool::DrawLine(drawline_state), ViewportEvent::Click { position }) => {
                    let model = self
                        .document
                        .as_mut()
                        .expect("Model should be loaded before adding geometry!");
                    let world_pos =
                        self.view
                            .viewport_to_world(&position, &input.viewport_size, pixels_per_mm);

                    match drawline_state {
                        DrawLineState::PickStart => {
                            let feature_id = model.add_feature();
                            let start_point_id = match self.hovered_element {
                                Some(selection) => selection,
                                None => model
                                    .add_element(
                                        feature_id,
                                        ElementDefinition::Point(PointDefinition::Coordinates {
                                            x: Expression::Constant(world_pos.x.into()),
                                            y: Expression::Constant(world_pos.y.into()),
                                        }),
                                    )
                                    .expect("Feature should already exist during creation"),
                            };
                            let line_id = model
                                .add_element(
                                    feature_id,
                                    ElementDefinition::Line(LineDefinition::Endpoints {
                                        start: start_point_id,
                                        end: start_point_id,
                                    }),
                                )
                                .expect("Feature should already exist during creation");

                            self.active_tool = CadTool::DrawLine(DrawLineState::PickEnd {
                                feature_id: feature_id,
                                start_point_id: start_point_id,
                                line_id: line_id,
                            });
                        }
                        DrawLineState::PickEnd {
                            feature_id,
                            start_point_id,
                            line_id,
                        } => {
                            model.remove_element(*feature_id, *line_id);
                            let end_point_id = match self.hovered_element {
                                Some(selection) => selection,
                                None => model
                                    .add_element(
                                        *feature_id,
                                        ElementDefinition::Point(PointDefinition::Coordinates {
                                            x: Expression::Constant(world_pos.x.into()),
                                            y: Expression::Constant(world_pos.y.into()),
                                        }),
                                    )
                                    .expect("Feature should already exist during creation"),
                            };
                            model.add_element(
                                *feature_id,
                                ElementDefinition::Line(LineDefinition::Endpoints {
                                    start: *start_point_id,
                                    end: end_point_id,
                                }),
                            );
                            self.active_tool = CadTool::DrawLine(DrawLineState::PickStart);
                        }
                        _ => (),
                    };
                }
                (tool, event) => todo!(
                    "input event not yet handled! (tool: [{:?}] event: [{:?}]",
                    tool,
                    event
                ),
            }
        }
    }

    pub fn set_hovered_element(&mut self, element_id: Option<ElementId>) {
        //println!("Hovered Element: {element_id:?}");
        self.hovered_element = element_id;
    }

    pub fn get_hovered_element(&self) -> Option<ElementId> {
        self.hovered_element
    }
}
