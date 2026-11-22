//! Camion-citerne de l'aéroclub : quand un avion du trafic se gare sur le
//! parking, le camion quitte son dépôt, roule jusqu'à lui, fait le plein (un
//! pompiste en gilet à côté du flexible), puis rentre. L'aéroport vit au
//! rythme des vols.
//!
//! Positions dans le repère piste (along, lat), comme `circulation_aerienne`.

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::aerodrome::{rwy_to_ned, REVETEMENT};
use crate::circulation_aerienne::{AvionIA, Phase};
use crate::world::field_elev;

/// Dépôt carburant (along, lat), derrière la rangée de places de l'aéroclub.
const DEPOT: (f32, f32) = (-730.0, 645.0);
/// Voie de service parallèle au parking (lat).
const VOIE: f32 = 645.0;
/// Écart (lat) entre la place de l'avion et l'arrêt du camion.
const ARRET: f32 = 14.0;
/// Vitesse de roulage (m/s) et durée du plein (s).
const VITESSE: f32 = 4.5;
const DUREE_PLEIN: f32 = 90.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Etat {
    AuDepot,
    Aller,
    Plein(f32),
    Retour,
}

#[derive(Component)]
struct Citerne {
    etat: Etat,
    route: Vec<Vec2>,
    /// Indicatif de l'avion servi, et avions arrivés qui attendent le plein.
    servi: Option<&'static str>,
    a_servir: Vec<&'static str>,
    /// Phase vue à l'image précédente (pour repérer les arrivées).
    vues: Vec<(&'static str, Phase)>,
    pos: Vec2,
    cap: f32,
}

#[derive(Component)]
struct Pompiste;

pub(crate) struct CiternePlugin;

impl Plugin for CiternePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(crate::monde::ConstruireMonde, creer).add_systems(Update, conduire);
    }
}

fn monde(p: Vec2, h: f32) -> Vec3 {
    let (n, e) = rwy_to_ned(p.x, p.y);
    Vec3::new(e, field_elev() + REVETEMENT + h, -n)
}

fn creer(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let m = |materials: &mut Assets<StandardMaterial>, c: Color, r: f32, metal: f32| {
        materials.add(StandardMaterial { base_color: c, perceptual_roughness: r, metallic: metal, ..default() })
    };
    let blanc = m(&mut materials, Color::srgb(0.92, 0.92, 0.90), 0.35, 0.0);
    let rouge = m(&mut materials, Color::srgb(0.75, 0.08, 0.06), 0.4, 0.0);
    let alu = m(&mut materials, Color::srgb(0.78, 0.79, 0.80), 0.3, 0.8);
    let pneu = m(&mut materials, Color::srgb(0.03, 0.03, 0.03), 0.9, 0.0);
    let vitre = m(&mut materials, Color::srgb(0.08, 0.10, 0.12), 0.08, 0.0);
    let gilet = m(&mut materials, Color::srgb(1.0, 0.45, 0.05), 0.6, 0.0);
    let bleu = m(&mut materials, Color::srgb(0.12, 0.16, 0.30), 0.8, 0.0);
    let peau = m(&mut materials, Color::srgb(0.30, 0.19, 0.12), 0.7, 0.0);
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let cyl = meshes.add(Cylinder::new(0.5, 1.0));
    let sphere = meshes.add(Sphere::new(0.5));
    let b = |p: Vec3, s: Vec3| Transform::from_translation(p).with_scale(s);
    let pos = Vec2::new(DEPOT.0, DEPOT.1);
    commands
        .spawn((
            Citerne { etat: Etat::AuDepot, route: Vec::new(), servi: None, a_servir: Vec::new(), vues: Vec::new(), pos, cap: 0.0 },
            Transform::from_translation(monde(pos, 0.0)),
            Visibility::Inherited,
            Name::new("Camion-citerne"),
        ))
        .with_children(|p| {
            // Châssis, cabine (avant = −Z), citerne cylindrique couchée, roues.
            p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(pneu.clone()), b(Vec3::new(0.0, 0.55, 0.0), Vec3::new(2.2, 0.25, 7.0)), NotShadowCaster));
            p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(blanc.clone()), b(Vec3::new(0.0, 1.45, -2.6), Vec3::new(2.3, 1.6, 1.8))));
            p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(vitre.clone()), b(Vec3::new(0.0, 1.8, -3.52), Vec3::new(2.0, 0.7, 0.05)), NotShadowCaster));
            p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(rouge.clone()), b(Vec3::new(0.0, 0.95, -3.5), Vec3::new(2.32, 0.25, 0.08)), NotShadowCaster));
            p.spawn((
                Mesh3d(cyl.clone()),
                MeshMaterial3d(blanc.clone()),
                Transform::from_xyz(0.0, 1.75, 0.9).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(2.1, 4.6, 2.1)),
            ));
            // Bande rouge « AVGAS 100LL » autour de la citerne.
            p.spawn((
                Mesh3d(cyl.clone()),
                MeshMaterial3d(rouge.clone()),
                Transform::from_xyz(0.0, 1.75, 0.9).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(2.13, 0.5, 2.13)),
                NotShadowCaster,
            ));
            p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(alu.clone()), b(Vec3::new(0.0, 1.05, 3.3), Vec3::new(1.6, 0.6, 0.4)), NotShadowCaster));
            for (x, z) in [(-1.05, -2.5), (1.05, -2.5), (-1.05, 1.6), (1.05, 1.6), (-1.05, 2.6), (1.05, 2.6)] {
                p.spawn((
                    Mesh3d(cyl.clone()),
                    MeshMaterial3d(pneu.clone()),
                    Transform::from_xyz(x, 0.45, z).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.9, 0.35, 0.9)),
                    NotShadowCaster,
                ));
            }
            // Pompiste : à côté de la citerne, visible seulement pendant le plein.
            p.spawn((Transform::from_xyz(-1.9, 0.0, 1.0), Visibility::Hidden, Pompiste)).with_children(|h| {
                h.spawn((Mesh3d(cube.clone()), MeshMaterial3d(bleu.clone()), b(Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.34, 0.9, 0.22))));
                h.spawn((Mesh3d(cube.clone()), MeshMaterial3d(gilet.clone()), b(Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.44, 0.6, 0.26))));
                h.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(peau.clone()), b(Vec3::new(0.0, 1.66, 0.0), Vec3::splat(0.24))));
            });
        });
}

/// Route à angles droits (voie de service, puis place) entre deux points.
fn route(depuis: Vec2, vers: Vec2) -> Vec<Vec2> {
    vec![Vec2::new(depuis.x, VOIE), Vec2::new(vers.x, VOIE), vers]
}

#[allow(clippy::type_complexity)]
fn conduire(
    time: Res<Time>,
    avions: Query<&AvionIA>,
    mut camions: Query<(&mut Citerne, &mut Transform, &Children)>,
    mut pompistes: Query<&mut Visibility, With<Pompiste>>,
) {
    let dt = time.delta_secs();
    for (mut c, mut t, enfants) in &mut camions {
        // Arrivées : un avion qui passe au parking attend le plein. Au premier
        // passage, les avions déjà garés sont pleins (sauf essai).
        let premier = c.vues.is_empty();
        let essai = std::env::var("ACADEMIE_CITERNE_ESSAI").is_ok();
        for a in &avions {
            let avant = c.vues.iter().find(|(i, _)| *i == a.indicatif).map(|(_, p)| *p);
            let arrive = a.phase == Phase::Parking && match avant {
                Some(p) => p != Phase::Parking,
                None => premier && essai,
            };
            if arrive && !c.a_servir.contains(&a.indicatif) {
                c.a_servir.push(a.indicatif);
            }
        }
        c.vues = avions.iter().map(|a| (a.indicatif, a.phase)).collect();
        // Un avion reparti n'attend plus.
        let gares: Vec<&'static str> = avions.iter().filter(|a| a.phase == Phase::Parking).map(|a| a.indicatif).collect();
        c.a_servir.retain(|i| gares.contains(i));
        // Plein interrompu si l'avion servi repart (il roule déjà).
        if matches!(c.etat, Etat::Aller | Etat::Plein(_)) && c.servi.is_some_and(|i| !gares.contains(&i)) {
            c.route = route(c.pos, Vec2::new(DEPOT.0, DEPOT.1));
            c.servi = None;
            c.etat = Etat::Retour;
            info!("camion-citerne : l'avion repart, retour au dépôt");
        }
        match c.etat {
            Etat::AuDepot => {
                let suivant = c.a_servir.first().copied();
                if let Some(a) = suivant.and_then(|i| avions.iter().find(|a| a.indicatif == i)) {
                    let place = a.place();
                    let cible = Vec2::new(place.0, place.1 + ARRET);
                    c.route = route(c.pos, cible);
                    c.servi = Some(a.indicatif);
                    c.etat = Etat::Aller;
                    info!("camion-citerne : plein de {} (place {:.0}, {:.0})", a.indicatif, place.0, place.1);
                }
            }
            Etat::Aller | Etat::Retour => {
                let Some(&but) = c.route.first() else { continue };
                let d = but - c.pos;
                let l = d.length();
                if l < 0.3 {
                    c.route.remove(0);
                    if c.route.is_empty() {
                        c.etat = match c.etat {
                            Etat::Aller => {
                                if let Some(i) = c.servi {
                                    c.a_servir.retain(|x| *x != i);
                                }
                                info!("camion-citerne : arrivé, plein en cours");
                                Etat::Plein(DUREE_PLEIN)
                            }
                            _ => Etat::AuDepot,
                        };
                    }
                } else {
                    let pas = (VITESSE * dt).min(l);
                    c.pos += d / l * pas;
                    // Cap lissé (le camion tourne, il ne pivote pas sur place).
                    let (dn, de) = crate::aerodrome::rwy_dir_to_ned(d.x, d.y);
                    let cible = de.atan2(dn);
                    let mut ecart = cible - c.cap;
                    ecart = (ecart + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    c.cap += ecart.clamp(-1.2 * dt, 1.2 * dt);
                }
            }
            Etat::Plein(reste) => {
                let r = reste - dt;
                c.etat = if r <= 0.0 {
                    c.route = route(c.pos, Vec2::new(DEPOT.0, DEPOT.1));
                    Etat::Retour
                } else {
                    Etat::Plein(r)
                };
            }
        }
        t.translation = monde(c.pos, 0.0);
        t.rotation = Quat::from_rotation_y(-c.cap);
        let pendant_plein = matches!(c.etat, Etat::Plein(_));
        for e in enfants.iter() {
            if let Ok(mut v) = pompistes.get_mut(*e) {
                v.set_if_neq(if pendant_plein { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_par_la_voie_de_service() {
        let r = route(Vec2::new(DEPOT.0, DEPOT.1), Vec2::new(-470.0, 604.0));
        assert_eq!(r.len(), 3);
        assert!((r[0].y - VOIE).abs() < 1e-3 && (r[1].y - VOIE).abs() < 1e-3);
        assert_eq!(*r.last().unwrap(), Vec2::new(-470.0, 604.0));
    }
}
