//! Caméra (renderer) : vue poursuite extérieure ou cockpit.


use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;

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

pub(crate) fn update_camera(
    sim: Res<Sim>,
    pose: Res<FlightPose>,
    fixed: Res<Time<Fixed>>,
    input: Res<FlightInput>,
    mut q: Query<&mut Transform, With<ChaseCam>>,
) {
    // Même pose interpolée que l'avion : pas de tremblement caméra/avion.
    let (pos, rot) = pose.render(&sim, fixed.overstep_fraction());
    let fwd = rot * Vec3::NEG_Z;
    let up = rot * Vec3::Y;
    for mut t in &mut q {
        if input.cockpit_view {
            t.translation = pos + fwd * 1.2 + up * 1.0;
            t.look_to(fwd, up);
        } else {
            t.translation = pos - fwd * 22.0 + up * 7.0;
            t.look_at(pos + fwd * 6.0, up);
        }
    }
}
