//! Caméra (renderer) : vue poursuite extérieure ou cockpit.


use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;

use crate::cockpit::{place_camera, HeadLook, VueSatellite};
use crate::flight::*;

#[derive(Component)]
pub(crate) struct ChaseCam;

// ---------------------------------------------------------------------------
// Caméra (poursuite externe ou cockpit).
// ---------------------------------------------------------------------------
pub(crate) fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 8.0, 25.0).looking_at(Vec3::new(0.0, 1.5, 0.0), Vec3::Y),
        ChaseCam,
        IsDefaultUiCamera, // le HUD (UI) reste sur cette caméra malgré la caméra 2D des instruments
    ));
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_camera(
    sim: Res<Sim>,
    pose: Res<FlightPose>,
    fixed: Res<Time<Fixed>>,
    input: Res<FlightInput>,
    look: Res<HeadLook>,
    sat: Res<VueSatellite>,
    prevol: Res<crate::prevol::Prevol>,
    time: Res<Time>,
    ressenti: Option<Res<crate::ressenti::Ressenti>>,
    mut lisse: Local<Option<(Vec3, Vec3)>>,
    mut q: Query<(&mut Transform, Option<&mut Projection>), With<ChaseCam>>,
) {
    // Même pose interpolée que l'avion : pas de tremblement caméra/avion.
    let (pos, rot) = pose.render(&sim, fixed.overstep_fraction());
    for (mut t, proj) in &mut q {
        place_camera(&input, &look, sat.hauteur, pos, rot, &mut t, proj);
        // Ressenti : la tête du pilote bouge (G, turbulence, roulage, toucher).
        if let Some(r) = ressenti.as_ref() {
            if input.cockpit_view && !input.satellite_view && std::env::var("ACADEMIE_SANS_RESSENTI").is_err() {
                t.translation += rot * r.oeil();
                t.rotation *= Quat::from_euler(EulerRot::XYZ, r.secousse_rot.x, 0.0, r.secousse_rot.y);
            } else if !input.satellite_view && !prevol.actif {
                // Vue extérieure : la caméra de poursuite encaisse un peu la turbulence.
                t.translation += rot * (r.secousse * 2.5);
            }
        }
        // Visite prévol : la caméra se déplace en douceur d'une zone à l'autre.
        if prevol.actif && !input.cockpit_view && !input.satellite_view {
            let (cam, cible) = crate::prevol::vue_camera(&prevol, pos, rot);
            let k = 1.0 - (-3.0 * time.delta_secs()).exp();
            let (c0, v0) = lisse.unwrap_or((cam, cible));
            let (c, v) = (c0.lerp(cam, k), v0.lerp(cible, k));
            *lisse = Some((c, v));
            t.translation = c;
            t.look_at(v, Vec3::Y);
        } else {
            *lisse = None;
        }
    }
}
