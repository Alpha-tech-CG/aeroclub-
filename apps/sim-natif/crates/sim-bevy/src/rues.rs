//! Rues au niveau du sol : chaussées, pistes et trottoirs des chunks OSM.
//!
//! `tools/blender/osm_vers_glb.py` pose les chaussées AU-DESSUS du sol photo
//! (`CHAUSSEE_DESSUS`), avec des UV le long de la voie dans le 2e jeu d'UV
//! (u = 0..1 en travers, v = longueur / 10 m ; trottoirs et bordures : mètres / 2).
//! Ce module remplace leurs couleurs unies par des textures procédurales :
//!
//! - `chaussee_nue` : carrefours et ronds-points — bitume sans marquage ;
//! - `chaussee_axe` : grands axes — bitume, lignes de rive, axe discontinu,
//!   traces d'usure, sable rabattu sur les bords ;
//! - `chaussee_rue` : rues goudronnées de quartier — bitume usé, fissures,
//!   rapiéçages, bas-côtés ensablés ;
//! - `piste` : rues en terre — latérite rouge, ornières, sable ;
//! - `trottoir` : dalles de béton de 50 cm ; `bordure` : béton de bordure.
//!
//! Tout est généré au démarrage (rien à licencier), avec mipmaps.

use std::collections::HashMap;

use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;

use crate::decor::{fbm, hash, make_image};

/// Hauteur (m) de la chaussée au-dessus du relief (= osm_vers_glb.py) : au-dessus
/// du sol photo HD drapé à +0,7 m (hd.rs).
pub(crate) const CHAUSSEE_DESSUS: f32 = 0.95;
/// Hauteur (m) du trottoir au-dessus de la chaussée (= osm_vers_glb.py).
pub(crate) const TROTTOIR_HAUT: f32 = 0.15;

/// Altitude du dessus de la chaussée en (nord, est) : `CHAUSSEE_DESSUS` au-dessus
/// du relief, moins l'écart du sol photo sur l'aérodrome (`hd::dessus_hd`,
/// +0,14 m au lieu de +0,7 m ; même règle dans osm_vers_glb.py).
pub(crate) fn hauteur_chaussee(north: f32, east: f32) -> f32 {
    // Sur le relief affiché, comme le sol photo (hd.rs) et les routes de Blender.
    crate::world::terrain_mesh_height(north, east) + CHAUSSEE_DESSUS - (0.7 - crate::hd::dessus_hd(north, east))
}

#[derive(Resource)]
pub(crate) struct TexturesRues {
    axe: Handle<Image>,
    nue: Handle<Image>,
    rue: Handle<Image>,
    piste: Handle<Image>,
    trottoir: Handle<Image>,
    bordure: Handle<Image>,
}

impl FromWorld for TexturesRues {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self {
            axe: images.add(image_axe()),
            nue: images.add(image_nue()),
            rue: images.add(image_rue()),
            piste: images.add(image_piste()),
            trottoir: images.add(image_trottoir()),
            bordure: images.add(image_bordure()),
        }
    }
}

/// Matériau de rue pour un nom de matériau glTF (None : pas une rue).
fn texture_rue<'a>(t: &'a TexturesRues, nom: &str) -> Option<(&'a Handle<Image>, f32)> {
    match nom {
        "chaussee_axe" => Some((&t.axe, 0.82)),
        "chaussee_nue" => Some((&t.nue, 0.82)),
        "chaussee_rue" => Some((&t.rue, 0.88)),
        "piste" => Some((&t.piste, 0.97)),
        "trottoir" => Some((&t.trottoir, 0.9)),
        "bordure" => Some((&t.bordure, 0.85)),
        _ => None,
    }
}

#[derive(Component)]
pub(crate) struct RueFaite;

#[derive(Resource, Default)]
pub(crate) struct MateriauxRues(HashMap<String, Handle<StandardMaterial>>);

/// Remplace les couleurs unies des rues par leurs textures (2e jeu d'UV).
pub(crate) fn texturer_rues(
    mut commands: Commands,
    tex: Res<TexturesRues>,
    mut cache: ResMut<MateriauxRues>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>, Option<&Mesh3d>), Without<RueFaite>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (e, nom, mut mat, mesh) in &mut q {
        // `try_insert` : la tuile peut avoir été déchargée entre-temps (même image).
        commands.entity(e).try_insert(RueFaite);
        if let Some(h) = materiau_rue(&nom.0, &tex, &mut cache, &mut materials) {
            mat.0 = h;
            // Dessus des chaussées et trottoirs : normales verticales. Les quads
            // posés sur le relief ne sont pas plans, chaque triangle avait sa
            // propre normale et le goudron se couvrait de triangles plus ou
            // moins sombres. (Les flancs de bordure gardent les leurs.)
            if nom.0 != "bordure" {
                if let Some(m) = mesh.and_then(|m| meshes.get_mut(&m.0)) {
                    redresser_normales(m);
                }
            }
        }
    }
}

/// Normales tournées vers le haut (> 30° d'inclinaison seulement) → verticales.
fn redresser_normales(m: &mut Mesh) {
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(n)) = m.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        for v in n.iter_mut() {
            if v[1] > 0.5 {
                *v = [0.0, 1.0, 0.0];
            }
        }
    }
}

/// Matériau texturé d'une rue d'après son nom glTF (« chaussee_rue »,
/// « trottoir »…), partagé avec les chunks ; UV dans le 2e jeu.
pub(crate) fn materiau_rue(nom: &str, tex: &TexturesRues, cache: &mut MateriauxRues, materials: &mut Assets<StandardMaterial>) -> Option<Handle<StandardMaterial>> {
    let (image, rugosite) = texture_rue(tex, nom)?;
    Some(
        cache
            .0
            .entry(nom.to_string())
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(image.clone()),
                    base_color_channel: bevy::pbr::UvChannel::Uv1,
                    perceptual_roughness: rugosite,
                    reflectance: 0.3,
                    ..default()
                })
            })
            .clone(),
    )
}

const S: u32 = 512;

fn uv(x: u32, y: u32) -> (f32, f32) {
    (x as f32 / S as f32, y as f32 / S as f32)
}

fn melange(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Bitume : gris sombre uniforme, granulats fins. `usure` éclaircit (vieux bitume).
fn bitume(x: u32, y: u32, usure: f32, graine: u32) -> [f32; 3] {
    let (u, v) = uv(x, y);
    let n = fbm(u, v, 4, 5, graine);
    let fin = hash(x as i32, y as i32, graine + 1);
    // Nuances très légères : de loin, un goudron d'un seul ton.
    let mut g = 0.19 + usure * 0.05 + 0.02 * (n - 0.5) + 0.04 * (fin - 0.5);
    if fin > 0.982 {
        g += 0.09; // granulat clair
    }
    [g * 1.02, g, g * 0.96]
}

/// Sable / latérite rabattus sur les bords de chaussée (0 au centre, 1 au bord).
fn ensablement(u: f32, v: f32, largeur: f32, graine: u32) -> f32 {
    let bord = u.min(1.0 - u);
    let bruit = fbm(u * 0.5, v, 6, 3, graine);
    ((largeur * (0.6 + 0.8 * bruit) - bord) / largeur.max(1e-3)).clamp(0.0, 1.0)
}

const SABLE: [f32; 3] = [0.63, 0.50, 0.36];
const LATERITE: [f32; 3] = [0.60, 0.36, 0.22];

/// Grand axe (couvre la largeur × 10 m) : lignes de rive, axe 4 m / 6 m.
fn image_axe() -> Image {
    make_image(S, |x, y| {
        let (u, v) = uv(x, y);
        let mut c = bitume(x, y, 0.0, 101);
        // Traces de roulement (plus sombres, lissées) dans chaque voie.
        let trace = |c0: f32| (-((u - c0) / 0.05).powi(2)).exp();
        let t = trace(0.22) + trace(0.32) + trace(0.68) + trace(0.78);
        c = c.map(|k| k * (1.0 - 0.05 * t));
        // Marquage blanc usé.
        let usure = fbm(u * 2.0, v * 4.0, 8, 3, 107);
        let blanc = [0.86, 0.86, 0.82];
        let rive = (0.035..0.06).contains(&u) || (0.94..0.965).contains(&u);
        let axe = (0.49..0.51).contains(&u) && v < 0.4;
        if (rive || axe) && usure > 0.28 {
            c = melange(c, blanc, 0.9);
        }
        melange(c, SABLE, 0.5 * ensablement(u, v, 0.02, 109))
    })
}

/// Goudron sans marquage (carrefours, ronds-points) : même bitume que les
/// grands axes, d'un seul ton, pour que les rubans qui s'y croisent se fondent.
fn image_nue() -> Image {
    make_image(S, |x, y| bitume(x, y, 0.0, 101))
}

/// Rue de quartier : bitume usé, fissures, nids-de-poule, bords ensablés.
fn image_rue() -> Image {
    make_image(S, |x, y| {
        let (u, v) = uv(x, y);
        let mut c = bitume(x, y, 0.9, 201);
        // Fissures : lignes fines là où un bruit passe par 0,5.
        let f = fbm(u, v, 6, 3, 203);
        if (f - 0.5).abs() < 0.006 {
            c = c.map(|k| k * 0.55);
        }
        // Bitume d'un seul ton (pas de plaques) ; un peu de sable sur les bords.
        melange(c, melange(SABLE, LATERITE, 0.4), 0.6 * ensablement(u, v, 0.05, 207))
    })
}

/// Piste en terre : latérite, ornières, sable, flaques sèches.
fn image_piste() -> Image {
    make_image(S, |x, y| {
        let (u, v) = uv(x, y);
        let n = fbm(u, v, 4, 5, 301);
        let fin = hash(x as i32, y as i32, 302);
        let mut c = melange(LATERITE, SABLE, 0.35 + 0.5 * fbm(u, v, 2, 3, 303));
        c = c.map(|k| k * (0.88 + 0.22 * n + 0.08 * (fin - 0.5)));
        // Ornières (plus sombres et tassées).
        let orn = |c0: f32| (-((u - c0) / 0.04).powi(2)).exp();
        c = c.map(|k| k * (1.0 - 0.18 * (orn(0.3) + orn(0.7))));
        // Cailloux.
        if fin > 0.992 {
            c = [0.55, 0.52, 0.48];
        }
        // Bords herbeux.
        let herbe = ensablement(u, v, 0.06, 305);
        melange(c, [0.36, 0.42, 0.20], 0.7 * herbe)
    })
}

/// Trottoir (2 m × 2 m) : dalles de béton clair de 50 cm, joints marqués,
/// salissures : bien plus clair et plus chaud que le goudron.
fn image_trottoir() -> Image {
    make_image(S, |x, y| {
        let (u, v) = uv(x, y);
        let (cx, cy) = ((u * 4.0) as i32, (v * 4.0) as i32);
        let joint = (u * 4.0).fract() < 0.035 || (v * 4.0).fract() < 0.035;
        let dalle = 0.70 + 0.06 * hash(cx, cy, 401);
        let n = fbm(u, v, 4, 4, 403);
        let fin = hash(x as i32, y as i32, 404);
        let mut g = dalle + 0.08 * (n - 0.5) + 0.04 * (fin - 0.5);
        if joint {
            g *= 0.6;
        }
        let c = [g * 1.03, g, g * 0.90];
        // Poussière rouge dans les joints et par plaques.
        melange(c, LATERITE, 0.25 * (fbm(u, v, 3, 2, 405) - 0.5).max(0.0) * 3.0)
    })
}

/// Bordure : éléments de 1 m peints en noir et blanc, comme le long des
/// avenues de Brazzaville ; salissures vers le bas (v = 0 au pied).
fn image_bordure() -> Image {
    make_image(S, |x, y| {
        let (u, v) = uv(x, y);
        let n = fbm(u, v, 4, 4, 501);
        let fin = hash(x as i32, y as i32, 502);
        // u en mètres / 2 : une répétition = un élément blanc de 1 m, un noir de 1 m.
        let blanc = u.fract() < 0.5;
        let base = if blanc { 0.84 } else { 0.10 };
        let mut g = base + 0.05 * (n - 0.5) + 0.03 * (fin - 0.5);
        if (u * 2.0).fract() < 0.02 || ((u * 2.0).fract() - 0.5).abs() < 0.01 {
            g *= 0.7; // joint entre éléments
        }
        let c = [g, g * 0.99, g * 0.96];
        melange(c, [0.30, 0.24, 0.20], (0.35 - v).max(0.0) * 1.6)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_rues_reconnus() {
        let mut images = Assets::<Image>::default();
        let t = TexturesRues {
            axe: images.add(Image::default()),
            nue: images.add(Image::default()),
            rue: images.add(Image::default()),
            piste: images.add(Image::default()),
            trottoir: images.add(Image::default()),
            bordure: images.add(Image::default()),
        };
        for n in ["chaussee_axe", "chaussee_nue", "chaussee_rue", "piste", "trottoir", "bordure"] {
            assert!(texture_rue(&t, n).is_some(), "{n}");
        }
        assert!(texture_rue(&t, "mur_1").is_none());
    }

    #[test]
    fn normales_de_chaussee_redressees() {
        let mut m = Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.1, 0.99, 0.05], [0.0, 0.0, 1.0]]);
        redresser_normales(&mut m);
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        assert_eq!(n[0], [0.0, 1.0, 0.0]);
        assert_eq!(n[1], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn goudron_uniforme_et_trottoir_bien_plus_clair() {
        let lum = |img: &Image, x0: f32, x1: f32| {
            let v: Vec<f32> = (0..S)
                .step_by(4)
                .flat_map(|y| ((x0 * S as f32) as u32..(x1 * S as f32) as u32).step_by(4).map(move |x| (x, y)))
                .map(|(x, y)| img.data[((y * S + x) * 4) as usize] as f32)
                .collect();
            let m = v.iter().sum::<f32>() / v.len() as f32;
            (m, (v.iter().map(|a| (a - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt())
        };
        // Milieu de la chaussée : écart-type faible (pas de plaques).
        let (m_rue, e_rue) = lum(&image_rue(), 0.3, 0.7);
        let (_, e_axe) = lum(&image_axe(), 0.1, 0.45);
        assert!(e_rue < 14.0 && e_axe < 14.0, "rue {e_rue} axe {e_axe}");
        let (m_trot, _) = lum(&image_trottoir(), 0.0, 1.0);
        assert!(m_trot > m_rue + 60.0, "trottoir {m_trot} rue {m_rue}");
    }

    #[test]
    fn marquage_present_sur_l_axe() {
        // Ligne de rive blanche à u ≈ 0,05 ; bitume sombre au milieu de la voie.
        let img = image_axe();
        let px = |x: u32, y: u32| img.data[((y * S + x) * 4) as usize];
        let rive = (0..S).map(|y| px((0.047 * S as f32) as u32, y) as u32).sum::<u32>() / S;
        let voie = (0..S).map(|y| px((0.27 * S as f32) as u32, y) as u32).sum::<u32>() / S;
        assert!(rive > voie + 60, "rive {rive} voie {voie}");
    }
}
