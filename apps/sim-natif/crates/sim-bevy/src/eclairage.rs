//! Éclairage public de nuit : lampadaires à sodium (orangés) le long des
//! grands axes (réseau routier OSM de la circulation) et projecteurs de l'aire
//! de trafic de Maya-Maya. Lampes émissives regroupées par tuile de 3 km (un
//! maillage par tuile), allumées au crépuscule ; mâts invisibles de loin.
//! Une lampe fait 1,2 m : exagéré au sol, mais c'est ce qui donne de l'avion
//! les colliers de points orange caractéristiques d'une ville la nuit.

use std::collections::HashMap;

use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::trafic::Reseau;
use crate::world::{nuit, terrain_mesh_height, GameClock};

/// Espacement (m) des lampadaires selon la classe de route (0 grands axes … 2 tertiaires).
const ESPACEMENT: [f32; 3] = [32.0, 40.0, 55.0];
const TUILE: f32 = 3000.0;

#[derive(Resource)]
pub(crate) struct Eclairage {
    sodium: Handle<StandardMaterial>,
    projecteurs: Handle<StandardMaterial>,
}

#[derive(Component)]
pub(crate) struct Lampes;

/// Pied des mâts de lampadaires (est, nord) : obstacles de la voiture du joueur.
#[derive(Resource, Default)]
pub(crate) struct PiedsLampadaires(pub(crate) Vec<Vec2>);

/// Ajoute un petit cube (lampe) centré en `c`, côté `s`.
fn cube(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, idx: &mut Vec<u32>, c: Vec3, s: f32) {
    let h = s / 2.0;
    let faces = [
        (Vec3::Y, [Vec3::new(-h, h, -h), Vec3::new(-h, h, h), Vec3::new(h, h, h), Vec3::new(h, h, -h)]),
        (Vec3::NEG_Y, [Vec3::new(-h, -h, h), Vec3::new(-h, -h, -h), Vec3::new(h, -h, -h), Vec3::new(h, -h, h)]),
        (Vec3::X, [Vec3::new(h, -h, -h), Vec3::new(h, h, -h), Vec3::new(h, h, h), Vec3::new(h, -h, h)]),
        (Vec3::NEG_X, [Vec3::new(-h, -h, h), Vec3::new(-h, h, h), Vec3::new(-h, h, -h), Vec3::new(-h, -h, -h)]),
        (Vec3::Z, [Vec3::new(h, -h, h), Vec3::new(h, h, h), Vec3::new(-h, h, h), Vec3::new(-h, -h, h)]),
        (Vec3::NEG_Z, [Vec3::new(-h, -h, -h), Vec3::new(-h, h, -h), Vec3::new(h, h, -h), Vec3::new(h, -h, -h)]),
    ];
    for (n, q) in faces {
        let i0 = pos.len() as u32;
        for v in q {
            pos.push((c + v).to_array());
            nor.push(n.to_array());
        }
        idx.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0, i0 + 2, i0 + 3]);
    }
}

fn maillage(pos: Vec<[f32; 3]>, nor: Vec<[f32; 3]>, idx: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx))
}

/// Lampadaires le long des voies de classe ≤ 2, des deux côtés pour les grands
/// axes, d'un côté sinon ; hors aérodrome. Chaque entrée : position (est, nord)
/// de la lanterne et direction unitaire du mât vers la chaussée.
pub(crate) fn lampadaires(reseau: &Reseau) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::new();
    for v in reseau.voies.iter() {
        if v.classe > 2 {
            continue;
        }
        let pas = ESPACEMENT[v.classe as usize];
        let mut s = pas / 2.0;
        while s < v.longueur() {
            let (p, d) = v.point(s);
            let n = Vec2::new(-d.y, d.x);
            let cotes: &[f32] = if v.classe == 0 { &[-1.0, 1.0] } else { &[1.0] };
            for &k in cotes {
                // Mât sur le trottoir, 60 cm derrière la bordure (largeurs de
                // chaussée d'osm_vers_glb.py), lanterne au-dessus de la voie.
                let mat = v.largeur / 2.0 + 0.6;
                let q = p + n * k * (mat - CROSSE);
                // Jamais de mât sur une chaussée (rue qui débouche, carrefour,
                // rond-point) : les voitures le traversaient.
                let pied = p + n * k * mat;
                if crate::aerodrome::airfield_distance(q.y, q.x) > 30.0 && !reseau.sur_chaussee(pied, 0.5) {
                    out.push((q, -n * k));
                }
            }
            s += pas;
        }
    }
    out
}

/// Lampadaires et projecteurs déjà calculés.
struct Prepare {
    pts: Vec<(Vec2, Vec2)>,
    lampes: Vec<Mesh>,
    projecteurs: Mesh,
}

static PREPARES: std::sync::Mutex<Vec<(String, Prepare)>> = std::sync::Mutex::new(Vec::new());

fn calculer(reseau: &Reseau) -> Prepare {
    // Lampadaires, regroupés par tuile.
    let mut tuiles: HashMap<(i32, i32), (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>)> = HashMap::new();
    let pts = lampadaires(reseau);
    for (p, _) in &pts {
        let k = ((p.x / TUILE).floor() as i32, (p.y / TUILE).floor() as i32);
        let t = tuiles.entry(k).or_default();
        let h = sol_trottoir(*p) + 9.0;
        cube(&mut t.0, &mut t.1, &mut t.2, Vec3::new(p.x, h, -p.y), 1.2);
    }
    let lampes = tuiles.into_values().map(|(pos, nor, idx)| maillage(pos, nor, idx)).collect();
    // Projecteurs de l'aire de trafic (mâts de 25 m sur le pourtour des aires OSM).
    let (mut pos, mut nor, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let geo = crate::aerodrome::geometrie();
    for a in &geo.aires {
        let c: Vec2 = a.contour.iter().map(|p| Vec2::new(p[0], p[1])).sum::<Vec2>() / a.contour.len() as f32;
        for (k, p) in a.contour.iter().enumerate() {
            if k % 3 != 0 {
                continue;
            }
            let q = Vec2::new(p[0], p[1]);
            let q = q + (c - q).normalize_or_zero() * 8.0;
            let h = terrain_mesh_height(q.y, q.x) + 25.0;
            cube(&mut pos, &mut nor, &mut idx, Vec3::new(q.x, h, -q.y), 2.0);
        }
    }
    Prepare { pts, lampes, projecteurs: maillage(pos, nor, idx) }
}

/// Prépare l'éclairage de `region` (fil à part), d'après son réseau routier.
pub(crate) fn precharger(region: &'static crate::region::Region, reseau: &Reseau) {
    let p = crate::region::avec_region(region, || calculer(reseau));
    PREPARES.lock().unwrap_or_else(|e| e.into_inner()).push((region.id.clone(), p));
}

pub(crate) fn setup_eclairage(
    mut commands: Commands,
    reseau: Res<Reseau>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let lampe = |m: &mut Assets<StandardMaterial>, c: Color| {
        m.add(StandardMaterial { base_color: c, emissive: LinearRgba::BLACK, unlit: false, ..default() })
    };
    let sodium = lampe(&mut materials, Color::srgb(0.35, 0.25, 0.12));
    let projecteurs = lampe(&mut materials, Color::srgb(0.40, 0.40, 0.38));

    let id = &crate::region::r().id;
    let pret = {
        let mut l = PREPARES.lock().unwrap_or_else(|e| e.into_inner());
        let x = l.iter().position(|(i, _)| i == id).map(|k| l.swap_remove(k).1);
        l.clear();
        x
    };
    let Prepare { pts, lampes, projecteurs: mats_proj } = pret.unwrap_or_else(|| calculer(&reseau));
    commands.insert_resource(PiedsLampadaires(pts.iter().map(|(p, d)| *p - *d * CROSSE).collect()));
    for m in lampes {
        commands.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(sodium.clone()),
            Lampes,
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(mats_proj)),
        MeshMaterial3d(projecteurs.clone()),
        Lampes,
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    info!("éclairage public : {} lampadaires", pts.len());
    commands.insert_resource(MatsAPoser(pts));
    commands.insert_resource(Eclairage { sodium, projecteurs });
}

/// Pied des lampadaires : sur le trottoir (au-dessus de la chaussée OSM).
fn sol_trottoir(p: Vec2) -> f32 {
    crate::rues::hauteur_chaussee(p.y, p.x) + crate::rues::TROTTOIR_HAUT
}

/// Lampadaires dont le mât (modèle Blender) reste à poser.
#[derive(Resource)]
pub(crate) struct MatsAPoser(Vec<(Vec2, Vec2)>);

/// Distance (m) entre le mât et la lanterne dans `props/ville.glb`.
const CROSSE: f32 = 1.75;

/// Copie le maillage `src` dans `dst`, tourné de `rot` puis translaté en `t`.
fn ajouter_instance(dst: &mut (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>), src: &Mesh, rot: Quat, t: Vec3) {
    use bevy::render::mesh::VertexAttributeValues as V;
    let (Some(V::Float32x3(p)), Some(V::Float32x3(n))) = (src.attribute(Mesh::ATTRIBUTE_POSITION), src.attribute(Mesh::ATTRIBUTE_NORMAL)) else {
        return;
    };
    let i0 = dst.0.len() as u32;
    dst.0.extend(p.iter().map(|v| (rot * Vec3::from(*v) + t).to_array()));
    dst.1.extend(n.iter().map(|v| (rot * Vec3::from(*v)).to_array()));
    match src.indices() {
        Some(ix) => dst.2.extend(ix.iter().map(|i| i0 + i as u32)),
        None => dst.2.extend(i0..i0 + p.len() as u32),
    }
}

/// Pose les mâts et lanternes modélisés (un maillage par tuile de 3 km) dès
/// que `props/ville.glb` est chargé. Visibles de jour comme de nuit.
pub(crate) fn poser_mats(
    mut commands: Commands,
    a_poser: Option<ResMut<MatsAPoser>>,
    generation: Res<crate::monde::Generation>,
    mut memo_galva: Local<Option<Handle<StandardMaterial>>>,
    props: Option<Res<crate::props::PropsVille>>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    gltf_meshes: Res<Assets<bevy::gltf::GltfMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    ecl: Option<Res<Eclairage>>,
) {
    let (Some(mut a_poser), Some(props), Some(ecl)) = (a_poser, props, ecl) else { return };
    if !crate::props::pret(&props, &gltfs) {
        return;
    }
    // En vol, les mâts sont posés par petits lots (pas d'image longue à la bascule).
    let n_lot = if generation.0 > 0 { a_poser.0.len().min(200) } else { a_poser.0.len() };
    let lot: Vec<(Vec2, Vec2)> = a_poser.0.drain(..n_lot).collect();
    if a_poser.0.is_empty() {
        commands.remove_resource::<MatsAPoser>();
    }
    let piece = |nom| crate::props::maillage(&props, &gltfs, &gltf_meshes, nom).and_then(|h| meshes.get(&h).cloned());
    let (Some(mat), Some(lampe)) = (piece("lampadaire.mat"), piece("lampadaire.lampe")) else {
        warn!("lampadaire absent de props/ville.glb");
        return;
    };
    let galva = memo_galva
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.55, 0.57, 0.58),
                metallic: 0.8,
                perceptual_roughness: 0.45,
                ..default()
            })
        })
        .clone();
    let mut tuiles: HashMap<(i32, i32), [(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>); 2]> = HashMap::new();
    for (p, d) in &lot {
        let pied = *p - *d * CROSSE;
        let k = ((pied.x / TUILE).floor() as i32, (pied.y / TUILE).floor() as i32);
        let t = tuiles.entry(k).or_default();
        // +X du modèle (crosse) vers la chaussée ; repère Bevy : nord = −Z.
        let rot = Quat::from_rotation_arc(Vec3::X, Vec3::new(d.x, 0.0, -d.y));
        let pos = Vec3::new(pied.x, sol_trottoir(pied), -pied.y);
        ajouter_instance(&mut t[0], &mat, rot, pos);
        ajouter_instance(&mut t[1], &lampe, rot, pos);
    }
    let n = tuiles.len();
    for (_, [m, l]) in tuiles {
        // Une tuile de 3 km = un maillage ; on la dessine si son centre est
        // proche (les mâts fins sont invisibles de loin, les lanternes
        // allumées se voient plus loin la nuit).
        let portee = |d: f32| bevy::render::view::VisibilityRange { start_margin: 0.0..0.0, end_margin: d..d + 200.0, use_aabb: true };
        commands.spawn((crate::monde::Regional, Mesh3d(meshes.add(maillage(m.0, m.1, m.2))), MeshMaterial3d(galva.clone()), Name::new("Mâts"), portee(2_200.0)));
        commands.spawn((crate::monde::Regional, Mesh3d(meshes.add(maillage(l.0, l.1, l.2))), MeshMaterial3d(ecl.sodium.clone()), NotShadowCaster, Name::new("Lanternes"), portee(4_000.0)));
    }
    debug!("éclairage public : {} mâts modélisés posés ({n} tuiles)", lot.len());
}

/// Allume / éteint l'éclairage public selon l'heure.
pub(crate) fn maj_eclairage(
    clock: Res<GameClock>,
    ecl: Option<Res<Eclairage>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<&mut Visibility, With<Lampes>>,
    mut avant: Local<Option<f32>>,
) {
    let Some(ecl) = ecl else { return };
    let n = nuit(clock.hours);
    if avant.is_some_and(|a| (a - n).abs() < 0.02) {
        return;
    }
    *avant = Some(n);
    for mut v in &mut q {
        v.set_if_neq(if n > 0.05 { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Some(m) = materials.get_mut(&ecl.sodium) {
        m.emissive = LinearRgba::rgb(9.0 * n, 3.2 * n, 0.6 * n); // orange sodium (au-delà, le tonemapping blanchit)
    }
    if let Some(m) = materials.get_mut(&ecl.projecteurs) {
        m.emissive = LinearRgba::rgb(40.0 * n, 38.0 * n, 32.0 * n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lampadaires_sur_les_grands_axes() {
        let r = Reseau::default();
        let l = lampadaires(&r);
        assert!(l.len() > 1000, "{}", l.len());
        assert!(l.iter().all(|(p, _)| crate::aerodrome::airfield_distance(p.y, p.x) > 30.0));
        // La crosse pointe vers l'axe de la route (lanterne au-dessus de la voie).
        assert!(l.iter().all(|(_, d)| (d.length() - 1.0).abs() < 1e-3));
    }

    #[test]
    fn nuit_selon_l_heure() {
        assert_eq!(nuit(12.0), 0.0);
        assert_eq!(nuit(22.0), 1.0);
        assert_eq!(nuit(3.0), 1.0);
        // Les lampes s'allument au crépuscule, selon le vrai coucher du jour.
        let coucher = (0..400).map(|k| 16.0 + k as f32 * 0.01).find(|&h| crate::atmosphere::soleil_vrai(h).y < 0.0).unwrap();
        let n = nuit(coucher + 0.2);
        assert!(n > 0.2 && n < 0.8, "coucher {coucher} : {n}");
    }
}
