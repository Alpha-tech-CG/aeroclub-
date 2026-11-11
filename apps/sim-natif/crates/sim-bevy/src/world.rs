//! Monde (engine/world) : terrain en relief, aérodrome (piste, balisage, PAPI),
//! soleil et cycle jour/nuit.


use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::flight::*;

// ---------------------------------------------------------------------------
// Terrain (engine/world) : relief procédural, MÊME fonction que la physique.
// ---------------------------------------------------------------------------
pub(crate) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Altitude du sol (m) à une position horizontale (nord, est).
pub(crate) fn terrain_height(north: f32, east: f32) -> f32 {
    let h = 28.0 * (north * 0.0016).sin() * (east * 0.0013).cos()
        + 12.0 * ((north + east) * 0.0032).sin()
        + 6.0 * (north * 0.006).cos() * (east * 0.005).sin();
    let d = (north * north + east * east).sqrt();
    let flat = smoothstep(300.0, 700.0, d); // aéroport plat autour de l'origine
    // Le relief retombe au niveau du sol au bord de la zone jouable (≈ 6 km) :
    // au-delà, le « sol lointain » de render.rs prend le relais sans falaise.
    let edge = 1.0 - smoothstep(4500.0, 5800.0, d);
    (h * flat * edge).max(0.0)
}

pub(crate) fn terrain_color(elev: f32) -> [f32; 4] {
    let t = (elev / 45.0).clamp(0.0, 1.0);
    let (lo, hi, k) = if t < 0.5 {
        ([0.26, 0.45, 0.24], [0.45, 0.38, 0.26], t * 2.0)
    } else {
        ([0.45, 0.38, 0.26], [0.78, 0.78, 0.80], (t - 0.5) * 2.0)
    };
    let c = |a: f32, b: f32| a + (b - a) * k;
    [c(lo[0], hi[0]), c(lo[1], hi[1]), c(lo[2], hi[2]), 1.0]
}

/// Construit un pavé de terrain 4 km × 4 km centré sur l'origine (1 chunk).
pub(crate) fn build_terrain_mesh() -> Mesh {
    const N: usize = 300; // cellules par côté (40 m)
    const SPAN: f32 = 12000.0; // couvre toute la zone où le relief existe
    let cell = SPAN / N as f32;
    let half = SPAN / 2.0;

    let mut positions = Vec::with_capacity((N + 1) * (N + 1));
    let mut normals = Vec::with_capacity((N + 1) * (N + 1));
    let mut colors = Vec::with_capacity((N + 1) * (N + 1));

    for j in 0..=N {
        for i in 0..=N {
            let east = -half + i as f32 * cell;
            let north = -half + j as f32 * cell;
            let elev = terrain_height(north, east);
            positions.push([east, elev, north]);
            colors.push(terrain_color(elev));
            // Normale par gradient du relief (différences finies).
            let d = 2.0;
            let dh_de = (terrain_height(north, east + d) - terrain_height(north, east - d)) / (2.0 * d);
            let dh_dn = (terrain_height(north + d, east) - terrain_height(north - d, east)) / (2.0 * d);
            let n = Vec3::new(-dh_de, 1.0, -dh_dn).normalize();
            normals.push([n.x, n.y, n.z]);
        }
    }

    let mut indices = Vec::with_capacity(N * N * 6);
    let w = (N + 1) as u32;
    for j in 0..N as u32 {
        for i in 0..N as u32 {
            let a = j * w + i;
            let (b, c, d) = (a + 1, a + w, a + w + 1);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Marque la lumière directionnelle qui joue le rôle du soleil.
#[derive(Component)]
pub(crate) struct Sun;

/// Heure du jeu (0–24 h) pour le cycle jour/nuit.
#[derive(Resource)]
pub(crate) struct GameClock {
    pub(crate) hours: f32,
}

impl Default for GameClock {
    fn default() -> Self {
        Self { hours: 9.0 } // on démarre en milieu de matinée
    }
}

/// Interpolation linéaire entre deux couleurs sRGB.
pub(crate) fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> Color {
    Color::srgb(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)
}

// ---------------------------------------------------------------------------
// Monde (engine/world + renderer).
// ---------------------------------------------------------------------------
pub(crate) fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Soleil.
    commands.spawn((
        DirectionalLight { illuminance: 11000.0, shadows_enabled: true, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.6, 0.0)),
        Sun,
    ));

    // Terrain en relief (couleurs par sommet → matériau blanc qui les laisse passer).
    let terrain_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(build_terrain_mesh())),
        MeshMaterial3d(terrain_mat),
        Transform::default(),
    ));

    // Piste (bande sombre Nord-Sud à l'origine).
    let runway_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.16, 0.18),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(15.0, 0.2, 600.0))),
        MeshMaterial3d(runway_mat),
        Transform::from_xyz(0.0, 0.1, 0.0),
    ));

    // --- Marquages et aérodrome (Jalon 2). ---
    let white = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.95, 0.95),
        perceptual_roughness: 1.0,
        ..default()
    });
    let light_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 1.0, 0.7),
        emissive: LinearRgba::rgb(5.0, 5.0, 2.0), // émissif → brille la nuit
        ..default()
    });
    let taxi_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.22, 0.24),
        perceptual_roughness: 1.0,
        ..default()
    });
    let building_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.78, 0.70),
        ..default()
    });
    let sock_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.45, 0.10),
        ..default()
    });

    let dash = meshes.add(Cuboid::new(0.5, 0.02, 12.0));
    let bar = meshes.add(Cuboid::new(1.0, 0.02, 6.0));
    let light = meshes.add(Cuboid::new(0.4, 0.4, 0.4));

    // Ligne d'axe (pointillés) + seuils.
    for i in -5..=5 {
        commands.spawn((
            Mesh3d(dash.clone()),
            MeshMaterial3d(white.clone()),
            Transform::from_xyz(0.0, 0.22, i as f32 * 45.0),
        ));
    }
    for end in [-287.0_f32, 287.0] {
        for k in -3..=3 {
            commands.spawn((
                Mesh3d(bar.clone()),
                MeshMaterial3d(white.clone()),
                Transform::from_xyz(k as f32 * 2.0, 0.22, end),
            ));
        }
    }

    // Feux de bord de piste (émissifs, visibles la nuit).
    for i in -6..=6 {
        for side in [-8.2_f32, 8.2] {
            commands.spawn((
                Mesh3d(light.clone()),
                MeshMaterial3d(light_mat.clone()),
                Transform::from_xyz(side, 0.4, i as f32 * 48.0),
            ));
        }
    }

    // Taxiway + apron.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(60.0, 0.15, 10.0))),
        MeshMaterial3d(taxi_mat.clone()),
        Transform::from_xyz(37.0, 0.08, -200.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(45.0, 0.15, 45.0))),
        MeshMaterial3d(taxi_mat.clone()),
        Transform::from_xyz(78.0, 0.08, -200.0),
    ));

    // Terminal.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(22.0, 8.0, 12.0))),
        MeshMaterial3d(building_mat.clone()),
        Transform::from_xyz(92.0, 4.0, -182.0),
    ));

    // Manche à air (mât + manche orange).
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.3, 5.0, 0.3))),
        MeshMaterial3d(building_mat.clone()),
        Transform::from_xyz(18.0, 2.5, -250.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.6, 1.2, 0.8))),
        MeshMaterial3d(sock_mat.clone()),
        Transform::from_xyz(19.2, 4.6, -250.0),
    ));

    // Feux PAPI : rampe de 4 feux à gauche de la piste, abeam la zone de
    // toucher. La couleur (blanc/rouge) est mise à jour par `update_papi`
    // selon la pente d'approche vue par l'avion.
    let papi_light = meshes.add(Cuboid::new(1.1, 0.5, 1.1));
    for (i, ang) in [2.5_f32, 2.83, 3.17, 3.5].into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(6.0, 6.0, 6.0),
            ..default()
        });
        commands.spawn((
            Mesh3d(papi_light.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(-14.0 - i as f32 * 3.0, 0.8, RWY_TD_NORTH),
            Papi { angle: ang },
        ));
    }
}

// ---------------------------------------------------------------------------
// Cycle jour/nuit : soleil animé et lumière selon l'heure (jour en 8 min).
// ---------------------------------------------------------------------------
pub(crate) fn update_daynight(
    time: Res<Time>,
    mut clock: ResMut<GameClock>,
    mut ambient: ResMut<AmbientLight>,
    mut q: Query<(&mut Transform, &mut DirectionalLight), With<Sun>>,
) {
    clock.hours = (clock.hours + time.delta_secs() * (24.0 / 480.0)) % 24.0;
    let h = clock.hours;

    // Progression du jour entre 6 h et 18 h ; élévation du soleil = sin.
    let day = ((h - 6.0) / 12.0).clamp(0.0, 1.0);
    let angle = day * std::f32::consts::PI;
    let elev = if (6.0..=18.0).contains(&h) { angle.sin() } else { 0.0 };

    // Direction vers le soleil (arc Est→Ouest dans le plan X-Y).
    let toward_sun = Vec3::new(angle.cos(), angle.sin().max(0.02), 0.25).normalize();
    for (mut t, mut light) in &mut q {
        t.look_to(-toward_sun, Vec3::Y); // la lumière voyage à l'opposé du soleil
        light.illuminance = 11000.0 * elev;
        light.color = lerp3([1.0, 0.6, 0.35], [1.0, 0.98, 0.95], elev); // chaud → blanc
    }

    ambient.brightness = 60.0 + 480.0 * elev;
    // (Les couleurs du ciel et de la brume sont gérées par `render::update_sky`.)
}

// --- ILS / approche (piste au cap Nord, on se pose en venant du Sud). ---
/// Zone de toucher visée (nord, m) ; la piste est centrée sur l'origine, on
/// atterrit vers le Nord au-dessus du seuil Sud (barres à nord ≈ -287).
pub(crate) const RWY_TD_NORTH: f32 = -260.0;

/// Pente de descente nominale (degrés).
pub(crate) const GS_DEG: f32 = 3.0;

/// Feu PAPI : blanc si l'angle de descente vu de l'avion dépasse `angle`,
/// rouge sinon. Deux blancs + deux rouges = sur le bon plan.
#[derive(Component)]
pub(crate) struct Papi {
    pub(crate) angle: f32,
}

/// Met à jour la couleur des feux PAPI selon la pente d'approche vue de l'avion.
pub(crate) fn update_papi(
    sim: Res<Sim>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    q: Query<(&Papi, &MeshMaterial3d<StandardMaterial>)>,
) {
    let pos = sim.0.state.position_arr();
    let along = (RWY_TD_NORTH - pos[0]).max(1.0);
    let gs = sim.0.state.altitude().atan2(along).to_degrees();
    for (papi, mat) in &q {
        if let Some(m) = materials.get_mut(&mat.0) {
            if gs >= papi.angle {
                m.base_color = Color::WHITE;
                m.emissive = LinearRgba::rgb(6.0, 6.0, 6.0);
            } else {
                m.base_color = Color::srgb(1.0, 0.12, 0.10);
                m.emissive = LinearRgba::rgb(6.0, 0.3, 0.2);
            }
        }
    }
}
