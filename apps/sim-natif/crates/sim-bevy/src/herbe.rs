//! Herbe en relief près du sol : vue depuis un avion au roulage ou en courte
//! finale, la texture du sol est plate. Autour de la caméra (sous 80 m), des
//! touffes d'herbe (trois plans croisés, brins découpés dans une texture
//! générée) sont posées par tuiles de 16 m, à des places tirées d'un hachage
//! (toujours les mêmes) — jamais sur les pistes, dans la ville ni dans l'eau.
//!
//! Coût maîtrisé : une tuile = un maillage, matériau partagé (un seul appel de
//! dessin par tuile) ; portée et densité selon le préréglage graphique.

use std::collections::HashMap;

use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::camera::ChaseCam;
use crate::render::{Graphics, Preset};

/// Côté d'une tuile (m).
const TUILE: f32 = 16.0;
/// Au-dessus de cette hauteur sol (m), l'herbe ne se voit plus : rien.
const PLAFOND: f32 = 80.0;

/// Portée (m) et touffes par tuile selon le préréglage.
fn reglage(p: Preset) -> (f32, usize) {
    match p {
        Preset::Bas => (48.0, 160),
        Preset::Moyen => (72.0, 240),
        Preset::Haut => (100.0, 320),
        Preset::Ultra => (140.0, 400),
    }
}

#[derive(Component)]
struct TuileHerbe;

#[derive(Resource, Default)]
struct Herbe {
    materiau: Option<Handle<StandardMaterial>>,
    tuiles: HashMap<(i32, i32), Entity>,
    preset: Option<Preset>,
}

pub(crate) struct HerbePlugin;

impl Plugin for HerbePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Herbe>().add_systems(Update, maj_herbe.after(crate::camera::update_camera));
    }
}

fn hash(i: i32, j: i32, k: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x8da6_b343) ^ (j as u32).wrapping_mul(0xd816_3841) ^ k.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

/// Brins d'herbe : touffes verticales effilées, plus denses en bas ; alpha
/// découpé (masque), vert-jaune clair (la teinte vient des sommets).
fn texture_brins() -> Image {
    const L: u32 = 128;
    const H: u32 = 128;
    let mut a = vec![0u8; (L * H) as usize];
    for b in 0..46u32 {
        let x0 = hash(b as i32, 7, 1) * L as f32;
        let haut = 0.45 + 0.55 * hash(b as i32, 7, 2);
        let pench = (hash(b as i32, 7, 3) - 0.5) * 30.0;
        let large = 1.6 + 2.2 * hash(b as i32, 7, 4);
        for y in 0..H {
            let v = y as f32 / H as f32; // 0 en haut, 1 en bas
            let t = 1.0 - v; // hauteur relative du brin
            if t > haut {
                continue;
            }
            let k = t / haut;
            let cx = x0 + pench * k * k;
            let demi = large * (1.0 - k).max(0.08);
            let xa = (cx - demi).floor() as i32;
            let xb = (cx + demi).ceil() as i32;
            for x in xa..=xb {
                let xx = x.rem_euclid(L as i32) as u32;
                a[(y * L + xx) as usize] = 255;
            }
        }
    }
    let mut data = Vec::with_capacity((L * H * 4) as usize);
    for y in 0..H {
        for x in 0..L {
            let v = y as f32 / H as f32;
            // Base des brins plus sombre (ombre au pied de la touffe).
            let l = (0.55 + 0.45 * (1.0 - v)) * 255.0;
            data.extend_from_slice(&[l as u8, l as u8, l as u8, a[(y * L + x) as usize]]);
        }
    }
    Image::new(Extent3d { width: L, height: H, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// L'herbe pousse-t-elle ici ? (ni piste ni bâtiment, ni ville, ni eau)
fn pousse(north: f32, east: f32) -> bool {
    if crate::aerodrome::airfield_distance(north, east) <= 0.0 {
        // Dans l'enceinte : partout sauf sur les revêtements et le parking.
        return !crate::aerodrome::sur_revetement(north, east, 1.5) && !crate::aeroclub::sur_parking(Vec2::new(east, north));
    }
    crate::region::urban_density(north, east) < 0.25 && crate::region::shore_distance(north, east) > 6.0
}

/// Maillage d'une tuile : `n` touffes de trois plans croisés.
fn maillage_tuile(ti: i32, tj: i32, n: usize) -> Option<Mesh> {
    let (mut pos, mut nor, mut uv, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    for k in 0..n as u32 {
        let east = (ti as f32 + hash(ti, tj, k * 7)) * TUILE;
        let north = (tj as f32 + hash(ti, tj, k * 7 + 1)) * TUILE;
        if !pousse(north, east) {
            continue;
        }
        let sol = crate::world::terrain_mesh_height(north, east);
        let haut = 0.22 + 0.45 * hash(ti, tj, k * 7 + 2).powi(2);
        let large = haut * (1.1 + 0.6 * hash(ti, tj, k * 7 + 3));
        let rot = hash(ti, tj, k * 7 + 4) * std::f32::consts::PI;
        // Teinte : herbe sèche (jaune paille) ↔ verte, selon des plaques.
        let plaque = hash((east / 9.0).floor() as i32, (north / 9.0).floor() as i32, 99);
        let sec = (0.35 + 0.65 * plaque) * (0.8 + 0.2 * hash(ti, tj, k * 7 + 5));
        let c = [0.42 + 0.33 * sec, 0.50 + 0.12 * sec, 0.20 + 0.04 * sec, 1.0];
        let u0 = (hash(ti, tj, k * 7 + 6) * 4.0).floor() / 4.0;
        for p in 0..3 {
            let a = rot + p as f32 * std::f32::consts::PI / 3.0;
            let (dx, dz) = (a.cos() * large / 2.0, a.sin() * large / 2.0);
            let base = pos.len() as u32;
            let (x, z) = (east, -north);
            for (sx, sy, su, sv) in [(-1.0, 0.0, 0.0, 1.0), (1.0, 0.0, 0.25, 1.0), (1.0, 1.0, 0.25, 0.0), (-1.0, 1.0, 0.0, 0.0)] {
                pos.push([x + dx * sx, sol + haut * sy, z + dz * sx]);
                // Normales vers le haut : l'herbe s'éclaire comme le sol.
                nor.push([0.0, 1.0, 0.0]);
                uv.push([u0 + su, sv]);
                col.push(c);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    if idx.is_empty() {
        return None;
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    Some(m)
}

/// Pose et retire les tuiles d'herbe autour de la caméra.
fn maj_herbe(
    mut commands: Commands,
    gfx: Res<Graphics>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
    mut herbe: ResMut<Herbe>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    generation: Res<crate::monde::Generation>,
    mut vue: Local<crate::monde::Generation>,
) {
    // Bascule de région : les tuiles ont été retirées avec le décor régional.
    if *vue != *generation {
        *vue = *generation;
        herbe.tuiles.clear();
    }
    let Ok(cam) = cams.get_single() else { return };
    let p = cam.translation();
    let (east, north) = (p.x, -p.z);
    let hauteur = p.y - crate::world::terrain_mesh_height(north, east);
    // Préréglage changé : on repart de zéro (densité différente).
    if herbe.preset != Some(gfx.preset) {
        herbe.preset = Some(gfx.preset);
        for (_, e) in herbe.tuiles.drain() {
            commands.entity(e).despawn();
        }
    }
    let (portee, n) = reglage(gfx.preset);
    let voulues: Vec<(i32, i32)> = if hauteur > PLAFOND || std::env::var("ACADEMIE_SANS").unwrap_or_default().split(',').any(|x| x == "herbe") {
        Vec::new()
    } else {
        let r = (portee / TUILE).ceil() as i32;
        let (ci, cj) = ((east / TUILE).floor() as i32, (north / TUILE).floor() as i32);
        let mut v = Vec::new();
        for i in ci - r..=ci + r {
            for j in cj - r..=cj + r {
                let (ce, cn) = ((i as f32 + 0.5) * TUILE, (j as f32 + 0.5) * TUILE);
                if (ce - east).hypot(cn - north) < portee + TUILE * 0.7 {
                    v.push((i, j));
                }
            }
        }
        v
    };
    // Retraits.
    let garder: std::collections::HashSet<(i32, i32)> = voulues.iter().copied().collect();
    let a_retirer: Vec<(i32, i32)> = herbe.tuiles.keys().filter(|k| !garder.contains(k)).copied().collect();
    for k in a_retirer {
        if let Some(e) = herbe.tuiles.remove(&k) {
            commands.entity(e).despawn();
        }
    }
    if voulues.is_empty() {
        return;
    }
    let mat = herbe
        .materiau
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(images.add(texture_brins())),
                alpha_mode: AlphaMode::Mask(0.5),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.95,
                reflectance: 0.15,
                ..default()
            })
        })
        .clone();
    // Ajouts (quelques tuiles par image au plus : pas d'à-coup).
    let mut faits = 0;
    for k in voulues {
        if herbe.tuiles.contains_key(&k) || faits >= 6 {
            continue;
        }
        faits += 1;
        let e = match maillage_tuile(k.0, k.1, n) {
            Some(m) => commands
                .spawn((crate::monde::Regional, Mesh3d(meshes.add(m)), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster, NotShadowReceiver, TuileHerbe, Name::new("Herbe")))
                .id(),
            // Tuile sans herbe (piste, ville) : on retient qu'elle est faite.
            None => commands.spawn((crate::monde::Regional, Transform::default(), TuileHerbe)).id(),
        };
        herbe.tuiles.insert(k, e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pas_d_herbe_sur_la_piste_mais_a_cote() {
        // Centre de la piste 05/23 : revêtement.
        let (n, e) = crate::aerodrome::rwy_to_ned(0.0, 0.0);
        assert!(!pousse(n, e));
        // 80 m de l'axe, entre piste et taxiway ou au-delà : herbe.
        let (n2, e2) = crate::aerodrome::rwy_to_ned(0.0, -80.0);
        let (n3, e3) = crate::aerodrome::rwy_to_ned(0.0, 80.0);
        assert!(pousse(n2, e2) || pousse(n3, e3));
    }

    #[test]
    fn tuile_deterministe() {
        let (n, e) = crate::aerodrome::rwy_to_ned(0.0, 120.0);
        let (i, j) = ((e / TUILE).floor() as i32, (n / TUILE).floor() as i32);
        let a = maillage_tuile(i, j, 160).map(|m| m.count_vertices());
        let b = maillage_tuile(i, j, 160).map(|m| m.count_vertices());
        assert_eq!(a, b);
    }
}

