use crate::cad::ids::ElementId;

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
        line_id: ElementId,
        owns_start_point: bool,
        owns_end_point: bool,
    },
}
