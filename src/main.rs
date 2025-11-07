use std::f32::consts::PI;

use bevy::{
    asset::RenderAssetUsages,
    color::palettes::css::{LIME, RED, WHITE},
    mesh::PrimitiveTopology,
    prelude::*, winit::WinitSettings,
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
        .insert_resource(Vertices(Vec::new()))
        .add_systems(Startup, setup)
        .add_systems(Update, (draw_gizmos, keyboard_input))
        .add_observer(on_click_new_vertex)
        .add_observer(on_vertices_updated)
        .run();
}

#[derive(Resource)]
struct PolygonMesh(AssetId<Mesh>);

#[derive(Resource)]
struct PolygonTriangles(Vec<[f32; 3]>);

#[derive(Resource)]
struct Vertices(Vec<Vec2>);

#[derive(Event)]
struct VerticesUpdated;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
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

    commands.spawn((
        Mesh2d(mesh),
        MeshMaterial2d(materials.add(Color::from(WHITE))),
    ));
}

fn on_click_new_vertex(
    click: On<Pointer<Click>>,
    mut vertices: ResMut<Vertices>,
    camera: Single<(&Camera, &GlobalTransform)>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }

    let (camera, camera_transform) = *camera;
    if let Some(pos) = camera
        .viewport_to_world(camera_transform, click.pointer_location.position)
        .ok()
        .map(|ray| ray.origin.truncate())
    {
        let num_vertices = vertices.0.len();
        if num_vertices == 0 {
            vertices.0.push(pos);
        } else {
            vertices.0.push(pos);
        }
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
) {
    if vertices.0.is_empty() {
        return;
    }

    // Draw wireframe
    if !triangles.0.is_empty() {
        for i in (0..triangles.0.len()).step_by(3) {
            let linestrip = [
                Vec3::from(triangles.0[i]).truncate(),
                Vec3::from(triangles.0[i + 1]).truncate(),
                Vec3::from(triangles.0[i + 2]).truncate(),
                Vec3::from(triangles.0[i]).truncate(),
            ];
            gizmos.linestrip_2d(linestrip, RED);
        }
    }

    // Draw edges
    let mut linestrip = Vec::with_capacity(vertices.0.len() + 1);
    for i in 0..vertices.0.len() {
        gizmos.circle_2d(vertices.0[i], 5.0, LIME);
        linestrip.push(vertices.0[i]);
    }
    linestrip.push(vertices.0[0]);
    gizmos.linestrip_2d(linestrip, LIME);
}

fn on_vertices_updated(
    _event: On<VerticesUpdated>,
    vertices: Res<Vertices>,
    polygon_mesh: Res<PolygonMesh>,
    mut polygon_triangles: ResMut<PolygonTriangles>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if let Some(triangulated_mesh) = triangulate(&vertices.0) {
        polygon_triangles.0 = triangulated_mesh;
    } else {
        polygon_triangles.0 = Vec::new();
    }
    if let Some(mesh_handle) = meshes.get_mut(polygon_mesh.0) {
        mesh_handle.insert_attribute(Mesh::ATTRIBUTE_POSITION, polygon_triangles.0.clone());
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
