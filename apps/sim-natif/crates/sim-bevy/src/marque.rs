//! Marque Diam's sur l'avion : logo (diamant ailé + « DIAM'S ») sur le moyeu
//! des deux volants et sur les deux faces de la dérive.
//!
//! Les images viennent de `tools/logo_diams.py` (dessin original, police
//! Inter libre). Ce sont des décalcomanies : de fins rectangles texturés posés
//! juste devant la surface, enfants du volant et de la scène du modèle
//! extérieur (ils suivent donc leurs mouvements).

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::aircraft_view::GltfAvion;
use crate::cockpit::Yoke;

/// La plaque du moyeu est blanche : on y pose la version marine (la version
/// claire `logo_diams_manche.png` reste pour un fond sombre).
const LOGO_MANCHE: &str = "aircraft/C172/logo_diams_derive.png";
const LOGO_DERIVE: &str = "aircraft/C172/logo_diams_derive.png";

/// Plaque avant du moyeu du volant (`manche.glb`, nœud « Cube.001 ») : face
/// vers le pilote à z = 0,044 m, 8 × 4,5 cm. Le logo la recouvre.
const MANCHE_CENTRE: Vec3 = Vec3::new(0.0, 0.0045, 0.0485);
const MANCHE_TAILLE: Vec2 = Vec2::new(0.070, 0.0438);

/// Dérive (`exterieur.glb`, repère glTF : nez vers −Z, Y haut, droite +X) :
/// partie fixe entre z ≈ 4,2 et 5,07 m, demi-épaisseur ≈ 4–5 cm vers y = 0,6 m.
const DERIVE_CENTRE: Vec3 = Vec3::new(0.050, 0.58, 4.71);
const DERIVE_TAILLE: Vec2 = Vec2::new(0.51, 0.32);

pub(crate) struct MarquePlugin;

impl Plugin for MarquePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, preparer).add_systems(Update, (logo_volants, logo_derive));
    }
}

#[derive(Resource)]
struct Logos {
    manche: Handle<StandardMaterial>,
    derive: Handle<StandardMaterial>,
    fond: Handle<StandardMaterial>,
}

fn materiau(assets: &AssetServer, chemin: &'static str, rugosite: f32) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(assets.load(chemin)),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: rugosite,
        // Peinture sur la peau : pas de décalage visible, pas de scintillement.
        depth_bias: 50.0,
        ..default()
    }
}

fn preparer(mut commands: Commands, assets: Res<AssetServer>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Logos {
        manche: materials.add(materiau(&assets, LOGO_MANCHE, 0.55)),
        derive: materials.add(materiau(&assets, LOGO_DERIVE, 0.40)),
        fond: materials.add(StandardMaterial { base_color: Color::srgb(0.93, 0.93, 0.91), perceptual_roughness: 0.5, ..default() }),
    });
}

/// Logo sur le moyeu de chaque volant, face au pilote (+Z du volant).
fn logo_volants(
    mut commands: Commands,
    logos: Res<Logos>,
    mut meshes: ResMut<Assets<Mesh>>,
    volants: Query<Entity, Added<Yoke>>,
) {
    for e in &volants {
        let m = meshes.add(Rectangle::new(MANCHE_TAILLE.x, MANCHE_TAILLE.y));
        let fond = meshes.add(Rectangle::new(MANCHE_TAILLE.x + 0.004, MANCHE_TAILLE.y + 0.003));
        commands.entity(e).with_children(|p| {
            // Fond blanc opaque : masque la plaque d'origine (bande rouge) sous le logo.
            p.spawn((Mesh3d(fond), MeshMaterial3d(logos.fond.clone()), Transform::from_translation(MANCHE_CENTRE - Vec3::Z * 0.0006), NotShadowCaster));
            p.spawn((Mesh3d(m), MeshMaterial3d(logos.manche.clone()), Transform::from_translation(MANCHE_CENTRE + Vec3::Z * 0.0004), NotShadowCaster));
        });
    }
}

/// Logo sur les deux faces de la dérive, lisible des deux côtés (non inversé).
fn logo_derive(
    mut commands: Commands,
    logos: Res<Logos>,
    mut meshes: ResMut<Assets<Mesh>>,
    avions: Query<Entity, Or<(Added<GltfAvion>, Added<crate::circulation_aerienne::SceneIA>)>>,
) {
    for e in &avions {
        let m = meshes.add(Rectangle::new(DERIVE_TAILLE.x, DERIVE_TAILLE.y));
        commands.entity(e).with_children(|p| {
            for (cote, angle) in [(1.0_f32, std::f32::consts::FRAC_PI_2), (-1.0, -std::f32::consts::FRAC_PI_2)] {
                // Face droite : normale +X, le haut du texte vers +Y, la lecture
                // de la queue vers le nez (−Z) ; face gauche : l'inverse.
                p.spawn((
                    Mesh3d(m.clone()),
                    MeshMaterial3d(logos.derive.clone()),
                    Transform::from_translation(Vec3::new(DERIVE_CENTRE.x * cote, DERIVE_CENTRE.y, DERIVE_CENTRE.z))
                        .with_rotation(Quat::from_rotation_y(angle)),
                    NotShadowCaster,
                ));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_de_la_derive_lisibles() {
        // Face droite : normale vers +X, sens de lecture (X local) vers le nez (−Z).
        let r = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        assert!((r * Vec3::Z - Vec3::X).length() < 1e-5);
        assert!((r * Vec3::X - Vec3::NEG_Z).length() < 1e-5);
        // Face gauche : normale vers −X, lecture vers la queue (+Z).
        let l = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        assert!((l * Vec3::Z - Vec3::NEG_X).length() < 1e-5);
        assert!((l * Vec3::X - Vec3::Z).length() < 1e-5);
    }

    #[test]
    fn logo_dans_la_derive() {
        // Le logo reste sur la partie fixe (avant la gouverne de direction, z 5,078).
        assert!(DERIVE_CENTRE.z + DERIVE_TAILLE.x / 2.0 < 5.078);
        assert!(DERIVE_CENTRE.y - DERIVE_TAILLE.y / 2.0 > 0.3);
    }
}
