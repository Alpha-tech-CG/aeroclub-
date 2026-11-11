//! Avion à l'écran (renderer) : modèle 3D, feux de navigation et balise.
//! Ne fait qu'afficher l'état calculé par `fdm`.


use bevy::prelude::*;

use crate::flight::*;

#[derive(Component)]
pub(crate) struct AircraftRoot;

/// Feu de navigation (fixe) : couleur émissive quand le bus électrique est sous
/// tension, éteint sinon.
#[derive(Component)]
pub(crate) struct NavLight(pub(crate) LinearRgba);

/// Balise anticollision (flash) sur le dos : clignote quand l'élec est active.
#[derive(Component)]
pub(crate) struct Beacon(pub(crate) LinearRgba);

// ---------------------------------------------------------------------------
// Avion (rendu) : un petit modèle 3D en primitives, nez vers -Z (avant Bevy).
// ---------------------------------------------------------------------------
pub(crate) fn setup_aircraft(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let body = materials.add(Color::srgb(0.92, 0.86, 0.20));
    let wing = materials.add(Color::srgb(0.30, 0.55, 0.85));
    let tail = materials.add(Color::srgb(0.85, 0.45, 0.20));

    commands
        .spawn((Transform::from_xyz(0.0, 1.5, 0.0), Visibility::default(), AircraftRoot))
        .with_children(|p| {
            // Fuselage (longueur le long de Z, nez vers -Z).
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(1.1, 1.1, 6.0))),
                MeshMaterial3d(body.clone()),
                Transform::default(),
                PrimitiveBody,
            ));
            // Nez.
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.8, 0.8, 1.2))),
                MeshMaterial3d(body.clone()),
                Transform::from_xyz(0.0, 0.0, -3.2),
                PrimitiveBody,
            ));
            // Ailes.
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(11.0, 0.18, 1.6))),
                MeshMaterial3d(wing.clone()),
                Transform::from_xyz(0.0, 0.3, -0.3),
                PrimitiveBody,
            ));
            // Stabilisateur horizontal (vers l'arrière = +Z).
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(4.0, 0.15, 1.0))),
                MeshMaterial3d(tail.clone()),
                Transform::from_xyz(0.0, 0.2, 2.7),
                PrimitiveBody,
            ));
            // Dérive.
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.15, 1.8, 1.0))),
                MeshMaterial3d(tail.clone()),
                Transform::from_xyz(0.0, 1.0, 2.7),
                PrimitiveBody,
            ));

            // --- Feux de navigation (allumés par le système électrique). ---
            // Nez vers -Z : aile gauche = -X (rouge), aile droite = +X (vert),
            // arrière = +Z (blanc), balise sur le dos (rouge clignotant).
            let red = LinearRgba::rgb(6.0, 0.1, 0.1);
            let green = LinearRgba::rgb(0.1, 6.0, 0.1);
            let white = LinearRgba::rgb(5.0, 5.0, 5.0);
            let beacon = LinearRgba::rgb(9.0, 0.3, 0.3);
            let bulb = meshes.add(Cuboid::new(0.3, 0.3, 0.3));

            let mut light = |emissive: LinearRgba| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.05, 0.05, 0.05),
                    emissive,
                    ..default()
                })
            };

            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(red)),
                Transform::from_xyz(-5.5, 0.4, -0.3),
                NavLight(red),
                Feu::Gauche,
            ));
            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(green)),
                Transform::from_xyz(5.5, 0.4, -0.3),
                NavLight(green),
                Feu::Droite,
            ));
            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(white)),
                Transform::from_xyz(0.0, 0.3, 2.9),
                NavLight(white),
                Feu::Queue,
            ));
            p.spawn((
                Mesh3d(bulb.clone()),
                MeshMaterial3d(light(beacon)),
                Transform::from_xyz(0.0, 0.8, 0.0),
                Beacon(beacon),
                Feu::Balise,
            ));
        });
}

/// Place l'avion à l'écran : pose interpolée entre les deux derniers pas fixes
/// (le nez, axe -Z du modèle, suit l'axe avant de l'avion).
pub(crate) fn update_aircraft(
    sim: Res<Sim>,
    pose: Res<FlightPose>,
    fixed: Res<Time<Fixed>>,
    mut q: Query<&mut Transform, With<AircraftRoot>>,
) {
    let (pos, rot) = pose.render(&sim, fixed.overstep_fraction());
    for mut t in &mut q {
        t.translation = pos;
        t.rotation = rot;
    }
}

/// Allume les feux de navigation si le bus électrique est sous tension ; la
/// balise anticollision clignote (~1 Hz).
pub(crate) fn update_nav_lights(
    sim: Res<Sim>,
    time: Res<Time>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    nav_q: Query<(&NavLight, &MeshMaterial3d<StandardMaterial>)>,
    beacon_q: Query<(&Beacon, &MeshMaterial3d<StandardMaterial>)>,
) {
    let off = LinearRgba::rgb(0.0, 0.0, 0.0);
    let powered = sim.0.telemetry.electrical_on;

    for (nav, mat) in &nav_q {
        if let Some(m) = materials.get_mut(&mat.0) {
            m.emissive = if powered { nav.0 } else { off };
        }
    }

    // Flash bref ~1 fois par seconde.
    let flash = powered && (time.elapsed_secs() % 1.0) < 0.12;
    for (beacon, mat) in &beacon_q {
        if let Some(m) = materials.get_mut(&mat.0) {
            m.emissive = if flash { beacon.0 } else { off };
        }
    }
}

// ---------------------------------------------------------------------------
// Modèle 3D glTF (voir `fleet::ModelSpec` et `assets/aircraft/<CODE>/modele.toml`).
// ---------------------------------------------------------------------------
/// Pièce du modèle en formes simples (masquée quand un modèle 3D est chargé).
#[derive(Component)]
pub(crate) struct PrimitiveBody;

/// Rôle d'un feu de navigation (pour le replacer sur le modèle 3D).
#[derive(Component, Clone, Copy)]
pub(crate) enum Feu {
    Gauche,
    Droite,
    Queue,
    Balise,
}

impl Feu {
    /// Position sur l'avion en formes simples.
    fn defaut(self) -> Vec3 {
        match self {
            Feu::Gauche => Vec3::new(-5.5, 0.4, -0.3),
            Feu::Droite => Vec3::new(5.5, 0.4, -0.3),
            Feu::Queue => Vec3::new(0.0, 0.3, 2.9),
            Feu::Balise => Vec3::new(0.0, 0.8, 0.0),
        }
    }

    fn sur(self, f: &crate::fleet::Feux) -> Vec3 {
        Vec3::from_array(match self {
            Feu::Gauche => f.gauche,
            Feu::Droite => f.droite,
            Feu::Queue => f.queue,
            Feu::Balise => f.balise,
        })
    }
}

/// Racine de la scène glTF chargée sous `AircraftRoot`.
#[derive(Component)]
pub(crate) struct GltfAvion;

#[derive(Clone, Copy, PartialEq)]
enum Partie {
    AileronGauche,
    AileronDroit,
    Profondeur,
    Direction,
    Helice,
    HeliceLente,
    HeliceRapide,
}

/// Pièce animée : entité, rotation de repos, axe de charnière dans son repère.
struct Piece {
    entity: Entity,
    repos: Quat,
    axe: Vec3,
    partie: Partie,
}

/// Modèle affiché et ses pièces animées.
#[derive(Resource, Default)]
pub(crate) struct ModeleCourant {
    code: String,
    a_lier: Option<crate::fleet::Animation>,
    pieces: Vec<Piece>,
    angle_helice: f32,
}

/// Charge le modèle 3D de l'avion choisi (ou revient aux formes simples).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_aircraft_model(
    mut commands: Commands,
    sel: Res<crate::pages::Selection>,
    assets: Res<AssetServer>,
    mut courant: ResMut<ModeleCourant>,
    roots: Query<Entity, With<AircraftRoot>>,
    gltf: Query<Entity, With<GltfAvion>>,
    mut corps: Query<&mut Visibility, With<PrimitiveBody>>,
    mut feux: Query<(&Feu, &mut Transform)>,
) {
    let code = if sel.chosen_aircraft_code.is_empty() {
        "C172".to_string()
    } else {
        sel.chosen_aircraft_code.to_ascii_uppercase()
    };
    if code == courant.code {
        return;
    }
    let Ok(root) = roots.get_single() else { return };
    for e in &gltf {
        commands.entity(e).despawn_recursive();
    }
    courant.code = code.clone();
    courant.pieces.clear();
    courant.a_lier = None;

    let spec = crate::fleet::modele(&code);
    let vis = if spec.is_some() { Visibility::Hidden } else { Visibility::Inherited };
    for mut v in &mut corps {
        *v = vis;
    }
    for (feu, mut t) in &mut feux {
        t.translation = spec.as_ref().and_then(|s| s.feux.as_ref()).map(|f| feu.sur(f)).unwrap_or_else(|| feu.defaut());
    }
    let Some(spec) = spec else { return };

    let [rx, ry, rz] = spec.rotation_deg.map(f32::to_radians);
    let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(spec.fichier.clone()));
    let child = commands
        .spawn((
            SceneRoot(scene),
            Transform {
                translation: Vec3::from_array(spec.decalage_m),
                rotation: Quat::from_euler(EulerRot::YXZ, ry, rx, rz),
                scale: Vec3::splat(spec.echelle),
            },
            GltfAvion,
        ))
        .id();
    commands.entity(root).add_child(child);
    courant.a_lier = spec.animation.clone();
    info!("modèle 3D chargé pour {code} : {}", spec.fichier);
}

/// Une fois la scène glTF apparue, retrouve les pièces animées par leur nom.
pub(crate) fn bind_animated_parts(
    mut courant: ResMut<ModeleCourant>,
    gltf: Query<(Entity, &GlobalTransform), With<GltfAvion>>,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform, &GlobalTransform)>,
) {
    let Some(anim) = courant.a_lier.clone() else { return };
    let Ok((root, root_g)) = gltf.get_single() else { return };
    let inv = root_g.affine().inverse();
    // Axes de charnière dans le repère du modèle (glTF : Y haut, nez vers −Z).
    let mut wanted: Vec<(String, Partie, Vec3)> = Vec::new();
    for (n, p, axe) in [
        (&anim.aileron_gauche, Partie::AileronGauche, Vec3::X),
        (&anim.aileron_droit, Partie::AileronDroit, Vec3::X),
        (&anim.direction, Partie::Direction, Vec3::Y),
        (&anim.helice, Partie::Helice, Vec3::Z),
        (&anim.helice_lente, Partie::HeliceLente, Vec3::Z),
        (&anim.helice_rapide, Partie::HeliceRapide, Vec3::Z),
    ] {
        if let Some(n) = n {
            wanted.push((n.clone(), p, axe));
        }
    }
    for n in &anim.profondeur {
        wanted.push((n.clone(), Partie::Profondeur, Vec3::X));
    }

    let mut pieces = Vec::new();
    for e in children.iter_descendants(root) {
        let Ok((name, t, g)) = nodes.get(e) else { continue };
        if let Some((_, partie, axe)) = wanted.iter().find(|(n, _, _)| n.as_str() == name.as_str()) {
            // Orientation du nœud dans le repère du modèle → axe exprimé localement.
            let (_, rot, _) = (inv * g.affine()).to_scale_rotation_translation();
            pieces.push(Piece { entity: e, repos: t.rotation, axe: (rot.inverse() * *axe).normalize(), partie: *partie });
        }
    }
    // Scène pas encore chargée (ou transformations pas encore propagées) : on réessaie.
    if pieces.is_empty() || root_g.translation() == Vec3::ZERO && pieces.len() < wanted.len() {
        return;
    }
    info!("{} pièces animées liées sur {}", pieces.len(), wanted.len());
    courant.pieces = pieces;
    courant.a_lier = None;
}

/// Anime gouvernes et hélice selon les commandes et le régime moteur.
pub(crate) fn animate_aircraft(
    time: Res<Time>,
    sim: Res<Sim>,
    input: Res<FlightInput>,
    mut courant: ResMut<ModeleCourant>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
) {
    if courant.pieces.is_empty() {
        return;
    }
    let t = &sim.0.telemetry;
    let power = if t.out_of_fuel { 0.0 } else { sim.0.engine_power() };
    let rpm = power * (0.25 + 0.75 * input.throttle); // 0 = arrêté, 1 = plein régime
    courant.angle_helice = (courant.angle_helice + rpm * 140.0 * time.delta_secs()) % std::f32::consts::TAU;
    let spin = courant.angle_helice;
    let deg = f32::to_radians;
    for p in &courant.pieces {
        let Ok((mut tr, mut vis)) = q.get_mut(p.entity) else { continue };
        let angle = match p.partie {
            // Bord de fuite vers le bas = angle positif autour de +X.
            Partie::AileronGauche => input.aileron * deg(20.0),
            Partie::AileronDroit => -input.aileron * deg(20.0),
            Partie::Profondeur => -input.elevator * deg(25.0),
            Partie::Direction => input.rudder * deg(25.0),
            Partie::Helice | Partie::HeliceLente | Partie::HeliceRapide => spin,
        };
        tr.rotation = p.repos * Quat::from_axis_angle(p.axe, angle);
        // Hélice : pale nette à l'arrêt, disque flou quand elle tourne.
        let shown = match p.partie {
            Partie::Helice => rpm < 0.12,
            Partie::HeliceLente => (0.12..0.45).contains(&rpm),
            Partie::HeliceRapide => rpm >= 0.45,
            _ => true,
        };
        let v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != v {
            *vis = v;
        }
    }
}
