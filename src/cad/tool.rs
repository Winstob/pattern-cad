use crate::cad::ids::{ElementId, FeatureId};

#[derive(Debug, Clone, Copy)]
pub enum CadTool {
    Select,
    DrawLine(DrawLineState),
    DrawPoint,
}

#[derive(Debug, Clone, Copy)]
pub enum DrawLineState {
    PickStart,
    PickEnd {
        feature_id: FeatureId,
        start_point_id: ElementId,
        end_point_id: ElementId,
        line_id: ElementId,
    },
}
