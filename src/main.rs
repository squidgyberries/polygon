use std::f32::consts::PI;

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*, winit::WinitSettings};
use bevy_egui::{
    EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui,
    input::{egui_wants_any_keyboard_input, egui_wants_any_pointer_input},
};

fn main() {
    App::new()
        .insert_resource(WinitSettings::desktop_app())
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Polygon Triangulator".into(),
                present_mode: bevy::window::PresentMode::AutoVsync,
                resizable: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .init_resource::<State>()
        .insert_resource(Vertices(Vec::new()))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                draw_gizmos,
                handle_click.run_if(not(egui_wants_any_pointer_input)),
                keyboard_input.run_if(not(egui_wants_any_keyboard_input)),
            ),
        )
        .add_systems(EguiPrimaryContextPass, ui_system)
        .add_observer(on_vertices_updated)
        .add_observer(on_polygon_color_updated)
        .run();
}

#[derive(Resource)]
struct PolygonMesh(AssetId<Mesh>);

#[derive(Resource)]
struct PolygonTriangles(Vec<[f32; 3]>);

#[derive(Resource)]
struct PolygonMaterial(AssetId<ColorMaterial>);

#[derive(Resource)]
struct Vertices(Vec<Vec2>);

#[derive(Resource)]
struct State {
    vertices: usize,
    triangles: usize,
    draw_wireframe: bool,
    draw_edges: bool,
    draw_points: bool,
    wireframe_color: egui::Color32,
    edge_color: egui::Color32,
    point_color: egui::Color32,
    polygon_color: egui::Color32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            vertices: 0,
            triangles: 0,
            draw_wireframe: true,
            draw_edges: true,
            draw_points: true,
            wireframe_color: egui::Color32::RED,
            edge_color: egui::Color32::GREEN,
            point_color: egui::Color32::GREEN,
            polygon_color: egui::Color32::WHITE,
        }
    }
}

#[derive(Event)]
struct VerticesUpdated;

#[derive(Event)]
struct PolygonColorUpdated;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    state: Res<State>,
) {
    commands.spawn(Camera2d);

    let triangles = Vec::new();
    let mesh = meshes.add(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, triangles.clone()),
    );
    commands.insert_resource(PolygonMesh(mesh.id()));
    commands.insert_resource(PolygonTriangles(triangles));

    let material = materials.add(Color::from(Srgba::from_u8_array(
        state.polygon_color.to_array(),
    )));
    commands.insert_resource(PolygonMaterial(material.id()));

    commands.spawn((Mesh2d(mesh), MeshMaterial2d(material)));
}

fn handle_click(
    mut vertices: ResMut<Vertices>,
    mouse_button_input: Res<ButtonInput<MouseButton>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    windows: Query<&Window>,
    mut commands: Commands,
) {
    let Ok(windows) = windows.single() else {
        return;
    };

    let (camera, camera_transform) = *camera;
    if let Some(pos) = windows
        .cursor_position()
        .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor).ok())
        .map(|ray| ray.origin.truncate())
        && mouse_button_input.just_released(MouseButton::Left)
    {
        let num_vertices = vertices.0.len();
        if num_vertices == 0 {
            vertices.0.push(pos);
        } else {
            vertices.0.push(pos);
        }
        commands.trigger(VerticesUpdated);
    }

    if mouse_button_input.just_released(MouseButton::Right) {
        vertices.0.pop();
        commands.trigger(VerticesUpdated);
    }
}

fn keyboard_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut vertices: ResMut<Vertices>,
    mut commands: Commands,
) {
    if keys.just_pressed(KeyCode::Escape) {
        vertices.0 = Vec::new();
        commands.trigger(VerticesUpdated);
    }
}

fn draw_gizmos(
    mut gizmos: Gizmos,
    vertices: Res<Vertices>,
    triangles: Res<PolygonTriangles>,
    state: Res<State>,
) {
    if vertices.0.is_empty() {
        return;
    }

    // Draw wireframe
    if state.draw_wireframe && !triangles.0.is_empty() {
        for i in (0..triangles.0.len()).step_by(3) {
            let linestrip = [
                Vec3::from(triangles.0[i]).truncate(),
                Vec3::from(triangles.0[i + 1]).truncate(),
                Vec3::from(triangles.0[i + 2]).truncate(),
                Vec3::from(triangles.0[i]).truncate(),
            ];
            gizmos.linestrip_2d(
                linestrip,
                Srgba::from_u8_array(state.wireframe_color.to_array()),
            );
        }
    }

    // Draw edges
    if state.draw_edges {
        let mut linestrip = Vec::with_capacity(vertices.0.len() + 1);
        for i in 0..vertices.0.len() {
            linestrip.push(vertices.0[i]);
        }
        linestrip.push(vertices.0[0]);
        gizmos.linestrip_2d(
            linestrip,
            Srgba::from_u8_array(state.edge_color.to_array()),
        );
    }

    // Draw points
    if state.draw_points {
        for i in 0..vertices.0.len() {
            gizmos.circle_2d(
                vertices.0[i],
                5.0,
                Srgba::from_u8_array(state.point_color.to_array()),
            );
        }
    }
}

fn on_vertices_updated(
    _event: On<VerticesUpdated>,
    vertices: Res<Vertices>,
    polygon_mesh: Res<PolygonMesh>,
    mut polygon_triangles: ResMut<PolygonTriangles>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut state: ResMut<State>,
) {
    if let Some(triangulated_mesh) = triangulate(&vertices.0) {
        polygon_triangles.0 = triangulated_mesh;
    } else {
        polygon_triangles.0 = Vec::new();
    }
    if let Some(mesh_handle) = meshes.get_mut(polygon_mesh.0) {
        mesh_handle.insert_attribute(Mesh::ATTRIBUTE_POSITION, polygon_triangles.0.clone());
    }
    state.vertices = vertices.0.len();
    state.triangles = polygon_triangles.0.len() / 3;
}

fn on_polygon_color_updated(
    _event: On<PolygonColorUpdated>,
    state: Res<State>,
    polygon_material: Res<PolygonMaterial>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    if let Some(material_handle) = materials.get_mut(polygon_material.0) {
        material_handle.color = Color::from(Srgba::from_u8_array(state.polygon_color.to_array()));
    }
}

fn triangulate(vertices: &Vec<Vec2>) -> Option<Vec<[f32; 3]>> {
    if vertices.len() < 3 {
        return None;
    }

    let mut linked_vertices = Vec::with_capacity(vertices.len());
    for i in 0..vertices.len() {
        let next_i = (i + 1) % vertices.len();
        let prev_i = if i == 0 { vertices.len() - 1 } else { i - 1 };
        linked_vertices.push((vertices[i], next_i, prev_i));
    }

    let is_ccw = check_ccw(&linked_vertices);

    let mut out = Vec::with_capacity((linked_vertices.len() - 2) * 3);

    let mut i: usize = 0;
    let mut cycle_start_i = i;
    let mut cycle_started = false;
    loop {
        if i == cycle_start_i {
            if cycle_started {
                return None;
            } else {
                cycle_started = true;
            }
        }

        let (vertex, next_i, prev_i) = linked_vertices[i];
        let next_vertex = linked_vertices[next_i].0;
        let prev_vertex = linked_vertices[prev_i].0;

        let mut is_ear = true;

        let angle = if is_ccw {
            (next_vertex - vertex).angle_to(prev_vertex - vertex)
        } else {
            (prev_vertex - vertex).angle_to(next_vertex - vertex)
        };
        if angle < 0.0 || angle > PI {
            is_ear = false;
        }

        if is_ear {
            let mut j: usize = linked_vertices[next_i].1;
            loop {
                if j == prev_i {
                    // Visited all points
                    break;
                }

                let check_vertex = linked_vertices[j].0;

                let check1 = (vertex - prev_vertex).perp_dot(check_vertex - prev_vertex);
                let check2 = (next_vertex - vertex).perp_dot(check_vertex - vertex);
                let check3 = (prev_vertex - next_vertex).perp_dot(check_vertex - next_vertex);

                if check1.is_sign_negative() == check2.is_sign_negative()
                    && check2.is_sign_negative() == check3.is_sign_negative()
                {
                    is_ear = false;
                    break;
                }

                j = linked_vertices[j].1;
            }
        }

        if is_ear {
            out.push([prev_vertex.x, prev_vertex.y, 0.0]);
            out.push([vertex.x, vertex.y, 0.0]);
            out.push([next_vertex.x, next_vertex.y, 0.0]);

            linked_vertices[next_i].2 = prev_i;
            linked_vertices[prev_i].1 = next_i;

            // Check if done
            if linked_vertices[next_i].1 == prev_i {
                break;
            }

            cycle_start_i = next_i;
            cycle_started = false;
        }

        i = next_i;
    }

    return Some(out);
}

fn check_ccw(linked_vertices: &Vec<(Vec2, usize, usize)>) -> bool {
    let mut sum = 0.0;

    for vertex in linked_vertices {
        sum += vertex.0.perp_dot(linked_vertices[vertex.1].0);
    }

    return sum > 0.0;
}

fn ui_system(mut contexts: EguiContexts, mut state: ResMut<State>, mut commands: Commands) -> Result {
    egui::Window::new("Config")
        .title_bar(false)
        .movable(false)
        .collapsible(false)
        .resizable(false)
        .show(contexts.ctx_mut()?, |ui| {
            ui.label(format!("Vertices: {}", state.vertices));
            ui.label(format!("Triangles: {}", state.triangles));
            ui.checkbox(&mut state.draw_wireframe, "Draw Wireframe");
            ui.checkbox(&mut state.draw_edges, "Draw Edges");
            ui.checkbox(&mut state.draw_points, "Draw Points");
            ui.label("Wireframe Color");
            ui.color_edit_button_srgba(&mut state.wireframe_color);
            ui.label("Edge Color");
            ui.color_edit_button_srgba(&mut state.edge_color);
            ui.label("Point Color");
            ui.color_edit_button_srgba(&mut state.point_color);
            ui.label("Polygon Color");
            let polygon_color_ui = ui.color_edit_button_srgba(&mut state.polygon_color);
            if polygon_color_ui.changed() {
                commands.trigger(PolygonColorUpdated);
            }
        });

    Ok(())
}
