//! Monde (engine/world) : terrain en relief, soleil et cycle jour/nuit.
//! L'aérodrome FCBB est dans `aerodrome.rs`, arbres et nuages dans `decor.rs`.


use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::aerodrome::airfield_distance;
use crate::decor::{Textures, GRASS_TILE_M};
use crate::region::{ground_tint, with_river, region_e, region_n};

// ---------------------------------------------------------------------------
// Terrain (engine/world) : relief procédural, MÊME fonction que la physique.
// ---------------------------------------------------------------------------
pub(crate) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Élévation de l'aérodrome principal de la région active (m) — FCBB : 319 m /
/// 1 048 ft. Toutes les altitudes de la simulation sont au-dessus de la mer.
pub(crate) fn field_elev() -> f32 {
    crate::region::r().elev
}

/// Altitude du sol (m, au-dessus de la mer) à une position horizontale (nord,
/// est) : plateau à l'altitude du terrain + collines procédurales, vallée du
/// fleuve Congo (données réelles, `region.rs`), aérodrome aplani.
pub(crate) fn terrain_height(north: f32, east: f32) -> f32 {
    // Au bord de la région détaillée (3 km), son relief se fond dans le relief
    // national (Copernicus DEM, entre les villes) ; sans lui, dans un plateau à
    // l'altitude du terrain.
    let border = (east - region_e()[0]).min(region_e()[1] - east).min(north - region_n()[0]).min(region_n()[1] - north);
    let edge = smoothstep(0.0, 3000.0, border);
    let loin = || crate::region::relief_national(north, east).unwrap_or_else(field_elev);
    let natural = if edge <= 0.0 {
        loin()
    } else if let Some(dem) = crate::region::mnt(north, east) {
        // Relief réel de la ville (Copernicus DEM, 90 m).
        let ici = crate::region::avec_rivage(dem, north, east);
        if edge >= 1.0 { ici } else { loin() + (ici - loin()) * edge }
    } else {
        // Brazzaville : relief procédural autour du plateau, fleuve réel.
        let h = 28.0 * (north * 0.0016).sin() * (east * 0.0013).cos()
            + 12.0 * ((north + east) * 0.0032).sin()
            + 6.0 * (north * 0.006).cos() * (east * 0.005).sin();
        let ici = with_river(field_elev() + h.max(0.0) * edge, north, east);
        if edge >= 1.0 { ici } else { loin() + (ici - loin()) * edge }
    };
    // Aérodrome plat (piste, taxiways, aire de trafic), raccord en 500 m.
    let flat = smoothstep(0.0, 500.0, airfield_distance(north, east));
    field_elev() + (natural - field_elev()) * flat
}

/// Écrit le relief de la région dans un fichier, pour que les outils hors jeu
/// (script Blender) posent routes et bâtiments sur EXACTEMENT le même sol.
/// Format : « RELF », u32 nx, u32 ny, f32 est0, f32 nord0, f32 pas, puis nx × ny
/// f32 (rangées du Sud vers le Nord), petit-boutiste.
pub(crate) fn export_relief(path: &str) -> std::io::Result<()> {
    use std::io::Write;
    // Relief AFFICHÉ (`terrain_mesh_height`), sur une grille qui tombe sur les
    // nœuds du maillage (80 m / 4) : routes et maisons de Blender suivent le sol
    // et la photo HD drapés dessus. Le vrai relief, convexe aux plis (bord de
    // la plaine à 319 m), passe jusqu'à ~1 m sous le maillage : la photo
    // recouvrait alors la chaussée.
    const STEP: f32 = TERRAIN_CELL / 4.0;
    let nx = ((region_e()[1] - region_e()[0]) / STEP) as u32 + 1;
    let ny = ((region_n()[1] - region_n()[0]) / STEP) as u32 + 1;
    let mut buf = Vec::with_capacity(24 + (nx * ny * 4) as usize);
    buf.extend_from_slice(b"RELF");
    buf.extend_from_slice(&nx.to_le_bytes());
    buf.extend_from_slice(&ny.to_le_bytes());
    for v in [region_e()[0], region_n()[0], STEP] {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    for j in 0..ny {
        for i in 0..nx {
            let h = terrain_mesh_height(region_n()[0] + j as f32 * STEP, region_e()[0] + i as f32 * STEP);
            buf.extend_from_slice(&h.to_le_bytes());
        }
    }
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::File::create(path)?.write_all(&buf)
}

/// Sol pour la physique : le relief, ou la surface du fleuve (amerrissage)
/// là où il est plus bas que l'eau.
pub(crate) fn ground_height(north: f32, east: f32) -> f32 {
    // La surface de l'eau ne porte l'avion que là où il y a de l'eau : une vallée
    // plus basse que la rivière voisine reste une vallée.
    let sol = terrain_height(north, east);
    if crate::region::sur_eau(north, east) {
        sol.max(crate::region::niveau_eau_en(north, east))
    } else {
        sol
    }
}

pub(crate) fn terrain_color(elev: f32) -> [f32; 4] {
    let t = (elev / 45.0).clamp(0.0, 1.0);
    let (lo, hi, k) = if t < 0.5 {
        // Savane herbeuse (vert-jaune) → terre latéritique sur les pentes.
        ([0.50, 0.58, 0.30], [0.62, 0.52, 0.34], t * 2.0)
    } else {
        // Collines boisées.
        ([0.62, 0.52, 0.34], [0.32, 0.44, 0.22], (t - 0.5) * 2.0)
    };
    let c = |a: f32, b: f32| a + (b - a) * k;
    [c(lo[0], hi[0]), c(lo[1], hi[1]), c(lo[2], hi[2]), 1.0]
}

/// Pas du maillage du relief (m).
pub(crate) const TERRAIN_CELL: f32 = 80.0;

/// Altitude du maillage AFFICHÉ du relief (interpolée sur ses triangles, et
/// non la fonction lisse) : ce qu'on pose dessus ne le traverse pas.
pub(crate) fn terrain_mesh_height(north: f32, east: f32) -> f32 {
    let c = TERRAIN_CELL;
    let x = ((east - region_e()[0]) / c).max(0.0);
    let y = ((north - region_n()[0]) / c).max(0.0);
    let (i, j) = (x.floor(), y.floor());
    let (fx, fy) = (x - i, y - j);
    let node = |di: f32, dj: f32| terrain_height(region_n()[0] + (j + dj) * c, region_e()[0] + (i + di) * c);
    let (a, b, cc, d) = (node(0.0, 0.0), node(1.0, 0.0), node(0.0, 1.0), node(1.0, 1.0));
    // Mêmes triangles que build_terrain_mesh : (a, b, c) puis (b, d, c).
    if fx + fy <= 1.0 {
        a + (b - a) * fx + (cc - a) * fy
    } else {
        d + (cc - d) * (1.0 - fx) + (b - d) * (1.0 - fy)
    }
}

/// Construit le relief de toute la région de Brazzaville (48 × 36 km, mailles
/// de 80 m).
/// Avec `satellite`, les couleurs viennent de l'image Sentinel-2 (UV 0 =
/// position dans la région) : sommets blancs. Sinon, couleurs procédurales et
/// texture de savane répétée (UV 1).
#[allow(dead_code)] // maillage complet d'un seul tenant (outils, tests)
pub(crate) fn build_terrain_mesh(satellite: bool) -> Mesh {
    let nx = ((region_e()[1] - region_e()[0]) / TERRAIN_CELL) as usize;
    let ny = ((region_n()[1] - region_n()[0]) / TERRAIN_CELL) as usize;
    build_terrain_tile(satellite, 0, 0, nx, ny)
}

/// Tuile du relief : mailles [i0, i0+nx] × [j0, j0+ny] de la grille régionale
/// (mêmes sommets que le maillage complet : pas de couture entre tuiles).
pub(crate) fn build_terrain_tile(satellite: bool, i0: usize, j0: usize, nx: usize, ny: usize) -> Mesh {
    const CELL: f32 = TERRAIN_CELL;

    let n_verts = (nx + 1) * (ny + 1);
    let mut positions = Vec::with_capacity(n_verts);
    let mut normals = Vec::with_capacity(n_verts);
    let mut colors = Vec::with_capacity(n_verts);
    let mut uvs = Vec::with_capacity(n_verts);
    let mut uvs_tuile = Vec::with_capacity(n_verts);
    let (w, h) = (region_e()[1] - region_e()[0], region_n()[1] - region_n()[0]);

    for j in 0..=ny {
        for i in 0..=nx {
            let east = region_e()[0] + (i0 + i) as f32 * CELL;
            let north = region_n()[0] + (j0 + j) as f32 * CELL;
            let elev = terrain_height(north, east);
            positions.push([east, elev, -north]); // z Bevy = Sud
            // Image satellite : Nord en haut (v = 0 au bord nord).
            uvs.push([(east - region_e()[0]) / w, (region_n()[1] - north) / h]);
            uvs_tuile.push([east / GRASS_TILE_M, north / GRASS_TILE_M]);
            // Normale par gradient du relief (différences finies).
            // (à l'échelle de la maille : un relief réel à 90 m donnait des facettes).
            let d = CELL / 2.0;
            let dh_de = (terrain_height(north, east + d) - terrain_height(north, east - d)) / (2.0 * d);
            let dh_dn = (terrain_height(north + d, east) - terrain_height(north - d, east)) / (2.0 * d);
            let n = Vec3::new(-dh_de, 1.0, dh_dn).normalize();
            normals.push([n.x, n.y, n.z]);
            // Estompage léger : l'image satellite garde ses couleurs, les
            // collines, plateaux et vallées ressortent.
            let k = estompage(n);
            let c = if satellite { [1.0, 1.0, 1.0, 1.0] } else { ground_tint(north, east, terrain_color(elev - field_elev())) };
            colors.push([c[0] * k, c[1] * k, c[2] * k, 1.0]);
        }
    }

    let mut indices = Vec::with_capacity(nx * ny * 6);
    let w = (nx + 1) as u32;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let a = j * w + i;
            let (b, c, d) = (a + 1, a + w, a + w + 1);
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs_tuile);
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
        // Milieu de matinée ; `ACADEMIE_HEURE=h` (captures de nuit, crépuscule).
        let h = std::env::var("ACADEMIE_HEURE").ok().and_then(|v| v.parse().ok()).unwrap_or(9.0);
        Self { hours: h }
    }
}

/// Part de « nuit » pour l'éclairage urbain (0 = plein jour, 1 = nuit) : les
/// lampes s'allument quand le soleil passe sous +2° et sont toutes allumées à
/// −6° (fin du crépuscule civil), selon la vraie heure du coucher du jour.
pub(crate) fn nuit(h: f32) -> f32 {
    let y = crate::atmosphere::soleil_vrai(h).y;
    1.0 - smoothstep(-0.105, 0.035, y)
}

/// Interpolation linéaire entre deux couleurs sRGB.
// ---------------------------------------------------------------------------
// Monde (engine/world + renderer).
// ---------------------------------------------------------------------------
pub(crate) fn setup_world(mut commands: Commands) {
    // Soleil (commun à toutes les régions).
    commands.spawn((
        DirectionalLight { illuminance: 11000.0, shadows_enabled: true, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.6, 0.0)),
        Sun,
    ));
}

/// Estompage cartographique (lumière conventionnelle du nord-ouest) : 1 sur le
/// plat, plus clair face à la lumière, plus sombre à l'opposé. Rend le relief
/// lisible à toute heure, sans en changer l'altitude.
pub(crate) fn estompage(normale: Vec3) -> f32 {
    // Repère Bevy : x = est, z = sud.
    let l = Vec3::new(-0.55, 0.72, -0.42).normalize();
    (1.0 + (normale.dot(l) - l.y) * 1.5).clamp(0.62, 1.25)
}

/// Tuiles de relief encore à construire (les plus proches de l'avion en fin de liste).
#[derive(Resource, Default)]
pub(crate) struct ReliefEnAttente {
    tuiles: Vec<(usize, usize, usize, usize)>,
    mat: Option<Handle<crate::sol_detail::MatSol>>,
    satellite: bool,
    /// Tuiles en calcul dans des fils à part.
    taches: Vec<bevy::tasks::Task<Mesh>>,
}

fn tuile_relief(meshes: &mut Assets<Mesh>, r: &ReliefEnAttente, i0: usize, j0: usize, w: usize, h: usize) -> impl Bundle {
    let m = meshes.add(build_terrain_tile(r.satellite, i0, j0, w, h));
    bundle_relief(m, r.mat.clone().unwrap_or_default())
}

fn bundle_relief(m: Handle<Mesh>, mat: Handle<crate::sol_detail::MatSol>) -> impl Bundle {
    (
        crate::monde::Regional,
        Mesh3d(m),
        MeshMaterial3d(mat),
        Transform::default(),
        Name::new("Relief"),
        // Le relief (collines douces) ne projette pas d'ombre visible :
        // le redessiner dans chaque cascade coûtait cher pour rien.
        bevy::pbr::NotShadowCaster,
    )
}

/// Construit quelques tuiles de relief en attente par image.
pub(crate) fn construire_relief_progressif(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, file: Option<ResMut<ReliefEnAttente>>) {
    use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool};
    let Some(mut file) = file else { return };
    let f = &mut *file;
    // Tuiles calculées : seule la pose reste sur le fil principal.
    let mat = f.mat.clone().unwrap_or_default();
    let mut poses = 0;
    f.taches.retain_mut(|t| {
        if poses >= 3 {
            return true;
        }
        let Some(m) = block_on(future::poll_once(t)) else { return true };
        commands.spawn(bundle_relief(meshes.add(m), mat.clone()));
        poses += 1;
        false
    });
    let region = crate::region::r();
    let satellite = f.satellite;
    while f.taches.len() < 6 {
        let Some((i0, j0, w, h)) = f.tuiles.pop() else { break };
        f.taches.push(AsyncComputeTaskPool::get().spawn(async move { crate::region::avec_region(region, || build_terrain_tile(satellite, i0, j0, w, h)) }));
    }
}

/// Relief détaillé de la région active (planning `monde::ConstruireMonde`).
pub(crate) fn setup_relief(
    avion: Option<Res<crate::flight::Sim>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    tex: Res<Textures>,
    mut sols: ResMut<Assets<crate::sol_detail::MatSol>>,
    detail: Res<crate::sol_detail::Detail>,
    generation: Res<crate::monde::Generation>,
    prebati: Res<crate::monde::Prebati>,
) {
    // Ville préparée à l'avance (`villes.rs`) : son relief est déjà à l'écran.
    if generation.0 > 0 && prebati.0.as_deref() == Some(crate::region::r().id.as_str()) {
        commands.insert_resource(ReliefEnAttente::default());
        return;
    }
    // Terrain en relief : image satellite Sentinel-2 si elle est installée,
    // sinon couleurs par sommet × texture de savane répétée.
    let satellite = tex.sol.as_ref().map(|(h, _)| h.clone());
    // + texture de détail près de la caméra (`sol_detail`).
    let terrain_mat = sols.add(detail.sol_nature(StandardMaterial {
        base_color: Color::WHITE,
        base_color_channel: if satellite.is_some() { bevy::pbr::UvChannel::Uv0 } else { bevy::pbr::UvChannel::Uv1 },
        base_color_texture: Some(satellite.clone().unwrap_or_else(|| tex.grass.clone())),
        perceptual_roughness: 0.95,
        ..default()
    }));
    // Relief en tuiles de ~3 km : le moteur n'envoie au GPU que les tuiles
    // dans le champ de la caméra (un seul maillage de 540 000 triangles était
    // toujours dessiné en entier).
    let nx = ((region_e()[1] - region_e()[0]) / TERRAIN_CELL) as usize;
    let ny = ((region_n()[1] - region_n()[0]) / TERRAIN_CELL) as usize;
    let pas = (3000.0 / TERRAIN_CELL) as usize;
    // Tuiles à moins de 12 km de l'avion : tout de suite (départ au sol) ; les
    // autres, quelques-unes par image (`construire_relief_progressif`) : à la
    // bascule de région en vol, la ville est loin et l'image ne gèle pas.
    let (an, ae) = avion.map_or((0.0, 0.0), |s| (s.0.state.position.x, s.0.state.position.y));
    let mut file = Vec::new();
    for j0 in (0..ny).step_by(pas) {
        for i0 in (0..nx).step_by(pas) {
            let (w, h) = (pas.min(nx - i0), pas.min(ny - j0));
            let c = Vec2::new(region_e()[0] + (i0 as f32 + w as f32 / 2.0) * TERRAIN_CELL, region_n()[0] + (j0 as f32 + h as f32 / 2.0) * TERRAIN_CELL);
            file.push((c.distance(Vec2::new(ae, an)), i0, j0, w, h));
        }
    }
    file.sort_by(|a, b| b.0.total_cmp(&a.0)); // les plus proches à la fin (pop)
    let mut en_attente = ReliefEnAttente { tuiles: Vec::new(), mat: Some(terrain_mat.clone()), satellite: satellite.is_some(), taches: Vec::new() };
    for (d, i0, j0, w, h) in file {
        // En vol (bascule), seul le sol tout proche est construit d'un bloc.
        if d < if generation.0 > 0 { 3_500.0 } else { 12_000.0 } {
            commands.spawn(tuile_relief(&mut meshes, &en_attente, i0, j0, w, h));
        } else {
            en_attente.tuiles.push((i0, j0, w, h));
        }
    }
    commands.insert_resource(en_attente);

    // L'aérodrome (piste 05/23, bâtiments) est construit par `aerodrome.rs`.
}

// ---------------------------------------------------------------------------
// Cycle jour/nuit : soleil animé et lumière selon l'heure (jour en 8 min).
// ---------------------------------------------------------------------------

/// Direction vers le soleil (repère monde : vraie course du jour, selon la
/// date et la position de la région) et élévation (sinus de la hauteur, 0
/// quand il est couché). La direction est bornée juste au-dessus de
/// l'horizon pour l'éclairage (ombres) ; le ciel utilise `atmosphere::soleil_vrai`.
pub(crate) fn soleil(h: f32) -> (Vec3, f32) {
    let s = crate::atmosphere::soleil_vrai(h);
    (Vec3::new(s.x, s.y.max(0.02), s.z).normalize(), s.y.max(0.0))
}

/// Éclairement du soleil (lux de jeu) perpendiculairement à ses rayons, avant
/// l'atmosphère. L'atmosphère (`transmission_soleil`) l'atténue ; l'angle
/// d'incidence sur chaque surface est compté par le rendu, pas ici.
const ECLAIREMENT_SOLEIL: f32 = 12_500.0;

pub(crate) fn update_daynight(
    time: Res<Time>,
    mut clock: ResMut<GameClock>,
    mut q: Query<(&mut Transform, &mut DirectionalLight), With<Sun>>,
) {
    if std::env::var("ACADEMIE_HEURE_FIGE").is_err() {
        let avant = clock.hours;
        clock.hours = (clock.hours + time.delta_secs() * (24.0 / 480.0)) % 24.0;
        if clock.hours < avant {
            crate::atmosphere::jour_suivant();
        }
    }
    let (toward_sun, _) = soleil(clock.hours);
    for (mut t, mut light) in &mut q {
        t.look_to(-toward_sun, Vec3::Y); // la lumière voyage à l'opposé du soleil
        // Couleur et force : la lumière qui traverse l'atmosphère (même modèle
        // que le ciel) — blanche à midi, dorée puis rouge au ras de l'horizon,
        // éteinte une fois le disque passé sous l'horizon.
        let tr = crate::atmosphere::transmission_soleil(crate::atmosphere::soleil_vrai(clock.hours), field_elev());
        let m = tr.max_element().max(1e-4);
        let lum = tr.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        light.illuminance = ECLAIREMENT_SOLEIL * lum;
        light.color = Color::linear_rgb(tr.x / m, tr.y / m, tr.z / m);
    }

    // L'ambiance (ciel + reste uniforme) est réglée par `ciel_env::ambiance`.
    // (Les couleurs du ciel et de la brume sont gérées par `render::update_sky`.)
}
