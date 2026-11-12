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

/// Positions (est, nord) des lampadaires le long des voies de classe ≤ 2,
/// des deux côtés pour les grands axes, d'un côté sinon ; hors aérodrome.
pub(crate) fn lampadaires(reseau: &Reseau) -> Vec<Vec2> {
    let mut out = Vec::new();
    for v in &reseau.voies {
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
                let q = p + n * k * if v.classe == 0 { 9.0 } else { 6.0 };
                if crate::aerodrome::airfield_distance(q.y, q.x) > 30.0 {
                    out.push(q);
                }
            }
            s += pas;
        }
    }
    out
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

    // Lampadaires, regroupés par tuile.
    let mut tuiles: HashMap<(i32, i32), (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>)> = HashMap::new();
    let pts = lampadaires(&reseau);
    for p in &pts {
        let k = ((p.x / TUILE).floor() as i32, (p.y / TUILE).floor() as i32);
        let t = tuiles.entry(k).or_default();
        let h = terrain_mesh_height(p.y, p.x) + 9.0;
        cube(&mut t.0, &mut t.1, &mut t.2, Vec3::new(p.x, h, -p.y), 1.2);
    }
    for (_, (pos, nor, idx)) in tuiles {
        commands.spawn((
            Mesh3d(meshes.add(maillage(pos, nor, idx))),
            MeshMaterial3d(sodium.clone()),
            Lampes,
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }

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
    commands.spawn((
        Mesh3d(meshes.add(maillage(pos, nor, idx))),
        MeshMaterial3d(projecteurs.clone()),
        Lampes,
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    info!("éclairage public : {} lampadaires", pts.len());
    commands.insert_resource(Eclairage { sodium, projecteurs });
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
        assert!(l.iter().all(|p| crate::aerodrome::airfield_distance(p.y, p.x) > 30.0));
    }

    #[test]
    fn nuit_selon_l_heure() {
        assert_eq!(nuit(12.0), 0.0);
        assert_eq!(nuit(22.0), 1.0);
        assert_eq!(nuit(3.0), 1.0);
        assert!(nuit(18.2) > 0.2 && nuit(18.2) < 0.8);
    }
}
