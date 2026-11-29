struct DrawIndirectArgs {
    vertex_count: atomic<u32>,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
};

struct ViewTransform {
    matrix: mat4x4<f32>,
    viewport_size: vec2<f32>,
}

struct GpuVertex {
    position: vec4<f32>,
    color: vec4<f32>,
};

struct GpuPoint {
    color: vec4<f32>,
    position: vec2<f32>,
    element_id: u32,
    selectable: u32,
};

struct GpuLine {
    color: vec4<f32>,
    point1: vec2<f32>,
    point2: vec2<f32>,
    element_id: u32,
    selectable: u32,
};

struct SelectionInfo {
    pointer_pos: vec2<f32>,
    hovered_element_id: atomic<u32>,
    has_hovered_element: atomic<u32>,
};

@group(0) @binding(0)
var<storage, read_write> vertices: array<GpuVertex>;

@group(0) @binding(1)
var<storage, read_write> draw_args: DrawIndirectArgs;

@group(0) @binding(2)
var<uniform> view_transform: ViewTransform;

@group(0) @binding(3)
var<storage, read_write> selection_info: SelectionInfo;

@group(0) @binding(4)
var<storage, read> points: array<GpuPoint>;
@group(0) @binding(5)
var<uniform> num_points: u32;

@group(0) @binding(6)
var<storage, read> lines: array<GpuLine>;
@group(0) @binding(7)
var<uniform> num_lines: u32;

struct Triangle {
    v0: GpuVertex,
    v1: GpuVertex,
    v2: GpuVertex,
};

const PI = 3.14159265358979f;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    var element_index = global_id.x;

    if (element_index < num_points) {
        generate_point(element_index);
        return;
    }
    element_index -= num_points;
    if (element_index < num_lines) {
        generate_line(element_index);
        return;
    }
    element_index -= num_lines;
}

fn generate_point(point_index: u32) {
    let point = points[point_index];

    var pointer_pos_ndc = selection_info.pointer_pos/view_transform.viewport_size * 2.0 - 1.0;
    pointer_pos_ndc.y = -pointer_pos_ndc.y;

    let num_triangles: u32 = 16; // must be at least 3.
                                 // also need to make sure there is enough space in
                                 // the vertex buffer
    /*
    let vertex_buf_index = atomicAdd(
        &draw_args.vertex_count,
        3u * num_triangles
    );
    */

    let center_world = vec4<f32>(point.position.x, -point.position.y, 0.0, 1.0);
    let center_ndc = (view_transform.matrix * center_world).xy;
    //let center_ndc = pointer_pos_ndc;

    let half_size = 3.0; // pixels

    let radius_hypotenuse_ndc = vec2<f32>(2f*half_size/view_transform.viewport_size.x, 2f*half_size/view_transform.viewport_size.y);

    for (var triangle_index = 0u; triangle_index < num_triangles; triangle_index = triangle_index + 1) {
        let start_angle = PI*2f / f32(num_triangles) * f32(triangle_index) + PI/2f;
        let end_angle = PI*2f / f32(num_triangles) * f32(triangle_index + 1) + PI/2f;

        let v1 = center_ndc.xy;
        let v2 = center_ndc.xy + vec2<f32>(cos(start_angle), sin(start_angle))*radius_hypotenuse_ndc;
        let v3 = center_ndc.xy + vec2<f32>(cos(end_angle), sin(end_angle))*radius_hypotenuse_ndc;

        new_triangle(v1, v2, v3, point.color, point.element_id, point.selectable);
        /*
        vertices[vertex_buf_index + triangle_index*3 + 0u].position = vec4<f32>(v1, 0.0, 1.0);
        vertices[vertex_buf_index + triangle_index*3 + 0u].color = point.color;
        vertices[vertex_buf_index + triangle_index*3 + 1u].position = vec4<f32>(v2, 0.0, 1.0);
        vertices[vertex_buf_index + triangle_index*3 + 1u].color = point.color;
        vertices[vertex_buf_index + triangle_index*3 + 2u].position = vec4<f32>(v3, 0.0, 1.0);
        vertices[vertex_buf_index + triangle_index*3 + 2u].color = point.color;

        if (point_within_triangle(pointer_pos_ndc, v1, v2, v3)) {
            atomicStore(
                &selection_info.hovered_element_id,
                point.element_id,
            );
            atomicStore(
                &selection_info.has_hovered_element,
                1,
            );
        }
        */
    }
}

fn generate_line(line_index: u32) {
    let line = lines[line_index];
    if (all(line.point1 == line.point2)) {
        return;
    }

    let width = 2f; // pixels

    let radius_hypotenuse_ndc = vec2<f32>(width/view_transform.viewport_size.x, width/view_transform.viewport_size.y);
    let dir = normalize(line.point2 - line.point1);
    let perpendicular_dir = vec2<f32>(dir.y, -dir.x);

    let p1_ndc = (view_transform.matrix * vec4<f32>(line.point1.x, -line.point1.y, 0.0, 1.0)).xy;
    let p2_ndc = (view_transform.matrix * vec4<f32>(line.point2.x, -line.point2.y, 0.0, 1.0)).xy;

    let v1 = p1_ndc + perpendicular_dir*radius_hypotenuse_ndc;
    let v2 = p1_ndc - perpendicular_dir*radius_hypotenuse_ndc;
    let v3 = p2_ndc + perpendicular_dir*radius_hypotenuse_ndc;
    let v4 = p2_ndc - perpendicular_dir*radius_hypotenuse_ndc;

    new_triangle(v1, v2, v3, line.color, line.element_id, line.selectable);
    new_triangle(v2, v3, v4, line.color, line.element_id, line.selectable);
}

fn new_triangle(v1: vec2<f32>, v2: vec2<f32>, v3: vec2<f32>, color: vec4<f32>, element_id: u32, selectable: u32) {
    var pointer_pos_ndc = selection_info.pointer_pos/view_transform.viewport_size * 2.0 - 1.0;
    pointer_pos_ndc.y = -pointer_pos_ndc.y;

    let vertex_buf_index = atomicAdd(
        &draw_args.vertex_count,
        3
    );

    vertices[vertex_buf_index + 0u].position = vec4<f32>(v1, 0.0, 1.0);
    vertices[vertex_buf_index + 0u].color = color;
    vertices[vertex_buf_index + 1u].position = vec4<f32>(v2, 0.0, 1.0);
    vertices[vertex_buf_index + 1u].color = color;
    vertices[vertex_buf_index + 2u].position = vec4<f32>(v3, 0.0, 1.0);
    vertices[vertex_buf_index + 2u].color = color;

    if (selectable != 0) {
        if (point_within_triangle(pointer_pos_ndc, v1, v2, v3)) {
            atomicStore(
                &selection_info.hovered_element_id,
                element_id,
            );
            atomicStore(
                &selection_info.has_hovered_element,
                1,
            );
        }
    }
}

fn point_within_triangle(point: vec2<f32>, v1: vec2<f32>, v2: vec2<f32>, v3: vec2<f32>) -> bool {
    let d1 = sign(point, v1, v2);
    let d2 = sign(point, v2, v3);
    let d3 = sign(point, v3, v1);
    let has_neg = d1 < 0 || d2 < 0 || d3 < 0;
    let has_pos = d1 > 0 || d2 > 0 || d3 > 0;
    return !(has_neg && has_pos);
}

fn sign(p1: vec2<f32>, p2: vec2<f32>, p3: vec2<f32>) -> f32 {
    return (p1[0] - p3[0]) * (p2[1] - p3[1]) - (p2[0] - p3[0]) * (p1[1] - p3[1]);
}
