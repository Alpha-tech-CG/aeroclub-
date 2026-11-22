//! Noms des voies de circulation de Maya-Maya : panneaux OACI (position jaune
//! sur noir, point d'arrêt blanc sur rouge « 05-23 ») plantés à gauche du
//! taxiway face à l'avion qui arrive, et désignations peintes au sol.
//!
//! Désignation (maison, à remplacer par celle de la carte VAC officielle si on
//! l'obtient) : A = parallèle à la piste ; A1, A2, A3 = bretelles vers la piste
//! (seuil 05, milieu, +691 m) ; B = taxiway de l'aire de trafic ; B1, B2, B3 =
//! entre A et B ; C = taxiway nord ; C1, C2 = bretelles nord.
//! Images : `tools/panneaux_fcbb.py`.

use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::aerodrome::{rwy_dir_to_ned, rwy_to_ned, REVETEMENT};
use crate::world::field_elev;

/// Un panneau : image, position (repère piste : along, lat), sens de
/// circulation de l'avion qui le lit (repère piste), et largeur relative.
struct Implantation {
    image: &'static str,
    along: f32,
    lat: f32,
    sens: (f32, f32),
    /// Largeur / hauteur de l'image.
    rapport: f32,
    /// Peint au sol (sur l'axe) en plus du panneau.
    au_sol: bool,
}

const fn imp(image: &'static str, along: f32, lat: f32, sens: (f32, f32), rapport: f32, au_sol: bool) -> Implantation {
    Implantation { image, along, lat, sens, rapport, au_sol }
}

/// Rapports largeur/hauteur des images (formats fixes de `panneaux_fcbb.py`).
const R_ARRET: f32 = 986.0 / 256.0;
const R_DEUX: f32 = 360.0 / 256.0;
const R_UNE: f32 = 260.0 / 256.0;

const IMPLANTATIONS: &[Implantation] = &[
    // Points d'arrêt (90 m de l'axe), vers la piste.
    imp("A1_arret", -1637.0, 92.0, (0.0, -1.0), R_ARRET, false),
    imp("A2_arret", -226.0, 92.0, (0.0, -1.0), R_ARRET, false),
    imp("A3_arret", 691.0, 92.0, (0.0, -1.0), R_ARRET, false),
    imp("C1_arret", -232.0, -92.0, (0.0, 1.0), R_ARRET, false),
    imp("C2_arret", 692.0, -92.0, (0.0, 1.0), R_ARRET, false),
    // Entrées des bretelles depuis le parallèle A, vers la piste.
    imp("A1", -1637.0, 140.0, (0.0, -1.0), R_DEUX, true),
    imp("A2", -226.0, 180.0, (0.0, -1.0), R_DEUX, true),
    imp("A3", 691.0, 180.0, (0.0, -1.0), R_DEUX, true),
    // Bretelles A → B, vers l'aire de trafic.
    imp("B1", -852.0, 245.0, (0.0, 1.0), R_DEUX, true),
    imp("B2", -226.0, 245.0, (0.0, 1.0), R_DEUX, true),
    imp("B3", 691.0, 245.0, (0.0, 1.0), R_DEUX, true),
    // Bretelles nord vers la piste.
    imp("C1", -232.0, -150.0, (0.0, 1.0), R_DEUX, true),
    imp("C2", 692.0, -150.0, (0.0, 1.0), R_DEUX, true),
    // Noms des grands taxiways, dans les deux sens.
    imp("A", -600.0, 212.0, (-1.0, 0.0), R_UNE, true),
    imp("A", -1100.0, 212.0, (1.0, 0.0), R_UNE, true),
    imp("A", 300.0, 212.0, (1.0, 0.0), R_UNE, true),
    imp("A", 1100.0, 212.0, (-1.0, 0.0), R_UNE, true),
    imp("B", -600.0, 435.0, (-1.0, 0.0), R_UNE, true),
    imp("B", -300.0, 435.0, (1.0, 0.0), R_UNE, true),
    imp("C", 0.0, -244.0, (1.0, 0.0), R_UNE, true),
    imp("C", 500.0, -244.0, (-1.0, 0.0), R_UNE, true),
];

/// Hauteur d'un panneau (m) et de son pied.
const H_PANNEAU: f32 = 0.9;
const H_PIED: f32 = 0.55;
/// Distance du panneau à l'axe du taxiway (m), côté gauche.
const ECART: f32 = 17.0;
/// Longueur (dans le sens de roulement) de la désignation peinte (m).
const L_SOL: f32 = 3.2;

pub(crate) struct PanneauxPlugin;

impl Plugin for PanneauxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(crate::monde::ConstruireMonde, poser_panneaux);
    }
}

/// Angle de lacet (Bevy) qui tourne +Z vers la direction (est, nord) `d`.
fn lacet_vers(d_est: f32, d_nord: f32) -> f32 {
    // +Z tourné de φ autour de Y = (sin φ, 0, cos φ) ; on veut (est, 0, −nord).
    d_est.atan2(-d_nord)
}

fn poser_panneaux(mut commands: Commands, assets: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let cadre = materials.add(StandardMaterial { base_color: Color::srgb(0.12, 0.12, 0.13), perceptual_roughness: 0.7, ..default() });
    let pied = meshes.add(Cylinder::new(0.04, H_PIED));
    for imp in IMPLANTATIONS {
        let tex: Handle<Image> = assets.load(format!("aerodrome/panneau_{}.png", imp.image));
        // Panneaux éclairés de l'intérieur : visibles de nuit.
        let face = materials.add(StandardMaterial {
            base_color_texture: Some(tex.clone()),
            emissive: LinearRgba::rgb(0.55, 0.55, 0.55),
            emissive_texture: Some(tex.clone()),
            perceptual_roughness: 0.6,
            ..default()
        });
        let largeur = H_PANNEAU * imp.rapport;
        // Gauche du sens de roulement (repère piste : along = avant, lat = droite).
        let gauche = (imp.sens.1, -imp.sens.0);
        let (n, e) = rwy_to_ned(imp.along + gauche.0 * ECART, imp.lat + gauche.1 * ECART);
        // La face regarde l'avion qui arrive : vers −sens.
        let (fn_, fe) = rwy_dir_to_ned(-imp.sens.0, -imp.sens.1);
        let rot = Quat::from_rotation_y(lacet_vers(fe, fn_));
        let base = Vec3::new(e, field_elev() + REVETEMENT, -n);
        let centre = base + Vec3::Y * (H_PIED + H_PANNEAU / 2.0);
        commands
            .spawn((Transform::from_translation(centre).with_rotation(rot), Visibility::default(), Name::new(format!("panneau {}", imp.image))))
            .with_children(|p| {
                // Caisson, deux faces (le dos montre aussi l'inscription).
                p.spawn((Mesh3d(meshes.add(Cuboid::new(largeur + 0.08, H_PANNEAU + 0.08, 0.18))), MeshMaterial3d(cadre.clone())));
                let quad = meshes.add(Rectangle::new(largeur, H_PANNEAU));
                p.spawn((Mesh3d(quad.clone()), MeshMaterial3d(face.clone()), Transform::from_xyz(0.0, 0.0, 0.092), NotShadowCaster));
                p.spawn((Mesh3d(quad), MeshMaterial3d(face.clone()), Transform::from_xyz(0.0, 0.0, -0.092).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)), NotShadowCaster));
                for x in [-largeur * 0.35, largeur * 0.35] {
                    p.spawn((Mesh3d(pied.clone()), MeshMaterial3d(cadre.clone()), Transform::from_xyz(x, -(H_PANNEAU / 2.0 + H_PIED / 2.0), 0.0)));
                }
            });
        // Désignation peinte au sol, lisible par l'avion qui roule dans ce sens.
        if imp.au_sol {
            let peinture = materials.add(StandardMaterial { base_color_texture: Some(tex), perceptual_roughness: 0.85, depth_bias: 20.0, ..default() });
            let (n, e) = rwy_to_ned(imp.along, imp.lat);
            let (sn, se) = rwy_dir_to_ned(imp.sens.0, imp.sens.1);
            // Rectangle couché (face vers +Y), le haut de l'image vers l'avant.
            let rot = Quat::from_rotation_y(lacet_vers(-se, -sn)) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            commands.spawn((
                Mesh3d(meshes.add(Rectangle::new(L_SOL * imp.rapport, L_SOL))),
                MeshMaterial3d(peinture),
                Transform::from_xyz(e, field_elev() + REVETEMENT + 0.045, -n).with_rotation(rot),
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
    info!("aérodrome : {} panneaux de taxiway", IMPLANTATIONS.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panneau_face_a_l_avion() {
        // Un avion qui roule vers le nord lit un panneau tourné vers le sud.
        let r = Quat::from_rotation_y(lacet_vers(0.0, -1.0));
        let normale = r * Vec3::Z; // repère Bevy : z = −nord
        assert!((normale - Vec3::Z).length() < 1e-5, "face vers le sud (+Z)");
        let r = Quat::from_rotation_y(lacet_vers(1.0, 0.0));
        assert!((r * Vec3::Z - Vec3::X).length() < 1e-5, "face vers l'est");
    }

    #[test]
    fn peinture_lisible_dans_le_sens_de_roulement() {
        // Roulage vers le nord : le haut de l'image (Y local) pointe vers le nord (−Z).
        let rot = Quat::from_rotation_y(lacet_vers(0.0, -1.0)) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        assert!((rot * Vec3::Y - Vec3::NEG_Z).length() < 1e-5);
        assert!((rot * Vec3::Z - Vec3::Y).length() < 1e-5, "face vers le ciel");
    }

    #[test]
    fn points_d_arret_signales() {
        for &(a, l) in crate::aerodrome::points_arret() {
            assert!(IMPLANTATIONS.iter().any(|i| i.image.ends_with("_arret") && (i.along - a).abs() < 1.0 && (i.lat - l).abs() < 3.0));
        }
    }
}
