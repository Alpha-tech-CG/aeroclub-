//! Avion à l'écran (renderer) : modèle 3D, feux de navigation et balise.
//! Ne fait qu'afficher l'état calculé par `fdm`.


use bevy::prelude::*;

use crate::flight::*;

#[derive(Component)]
pub(crate) struct AircraftRoot;

/// Type de feu de l'avion.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lampe {
    /// Feux de position : fixes (rouge à gauche, vert à droite, blanc arrière).
    Navigation,
    /// Feu anticollision rouge sur la dérive : éclat ~1 fois par seconde.
    Anticollision,
    /// Strobes blancs de bout d'aile : double éclair toutes les 1,2 s.
    Strobe,
    /// Phare d'atterrissage/roulage (bord d'attaque gauche) : touche L.
    Phare,
}

impl Lampe {
    /// Rayon du globe (m).
    fn rayon(self) -> f32 {
        match self {
            Lampe::Phare => 0.045,
            Lampe::Strobe => 0.05,
            _ => 0.06,
        }
    }

    /// Portée de la lumière (m).
    fn portee(self) -> f32 {
        match self {
            Lampe::Strobe => 40.0,
            Lampe::Anticollision => 25.0,
            _ => 6.0,
        }
    }

    /// Allumée à l'instant `t` (s) ? (clignotements réalistes)
    pub(crate) fn allumee(self, t: f32) -> bool {
        match self {
            Lampe::Navigation | Lampe::Phare => true,
            Lampe::Anticollision => (t % 1.1) < 0.12,
            Lampe::Strobe => {
                let c = t % 1.2;
                c < 0.05 || (0.14..0.19).contains(&c)
            }
        }
    }
}

/// Globe lumineux d'un feu (rayon de base) : grossi au loin pour rester visible.
#[derive(Component)]
pub(crate) struct Globe(f32);

/// Lumière réelle portée par un feu.
#[derive(Component)]
pub(crate) struct Eclaire(Lampe);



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

            // --- Feux (allumés par le système électrique) : globes lumineux
            // visibles de loin + vraies lumières qui éclairent l'avion et le sol.
            // Nez vers -Z : aile gauche = -X (rouge), aile droite = +X (vert).
            let globe = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("icosphère"));
            let mut mat = |r: f32, g: f32, b: f32| {
                materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), unlit: true, ..default() })
            };
            let feux = [
                (Feu::Gauche, Lampe::Navigation, mat(1.0, 0.05, 0.03), Color::srgb(1.0, 0.1, 0.05)),
                (Feu::Droite, Lampe::Navigation, mat(0.05, 1.0, 0.2), Color::srgb(0.1, 1.0, 0.3)),
                (Feu::Queue, Lampe::Navigation, mat(1.0, 1.0, 0.95), Color::WHITE),
                (Feu::Balise, Lampe::Anticollision, mat(1.0, 0.05, 0.03), Color::srgb(1.0, 0.1, 0.05)),
                (Feu::StrobeGauche, Lampe::Strobe, mat(1.0, 1.0, 1.0), Color::srgb(0.9, 0.95, 1.0)),
                (Feu::StrobeDroite, Lampe::Strobe, mat(1.0, 1.0, 1.0), Color::srgb(0.9, 0.95, 1.0)),
                (Feu::Phare, Lampe::Phare, mat(1.0, 0.97, 0.88), Color::srgb(1.0, 0.96, 0.88)),
            ];
            for (role, lampe, m, couleur) in feux {
                p.spawn((Transform::from_translation(role.defaut()), Visibility::default(), role, lampe))
                    .with_children(|l| {
                        l.spawn((
                            Mesh3d(globe.clone()),
                            MeshMaterial3d(m),
                            Transform::from_scale(Vec3::splat(lampe.rayon())),
                            Globe(lampe.rayon()),
                            bevy::pbr::NotShadowCaster,
                        ));
                        match lampe {
                            Lampe::Phare => {
                                // Projecteur : vers l'avant, légèrement plongeant.
                                l.spawn((
                                    SpotLight {
                                        color: couleur,
                                        intensity: 0.0,
                                        range: 600.0,
                                        inner_angle: 0.08,
                                        outer_angle: 0.22,
                                        shadows_enabled: false,
                                        ..default()
                                    },
                                    Transform::from_xyz(0.0, 0.0, -0.3).looking_to(Vec3::new(0.0, -0.06, -1.0), Vec3::Y),
                                    Eclaire(lampe),
                                ));
                            }
                            _ => {
                                l.spawn((
                                    PointLight { color: couleur, intensity: 0.0, range: lampe.portee(), shadows_enabled: false, ..default() },
                                    Transform::default(),
                                    Eclaire(lampe),
                                ));
                            }
                        }
                    });
            }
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
    // Pose interpolée + relèvement sur la surface visible (`FlightPose::rehausse`,
    // `collision::maj_rehausse`) : les roues reposent sur la piste, l'herbe ou la chaussée.
    let (pos, rot) = pose.render(&sim, fixed.overstep_fraction());
    for mut t in &mut q {
        t.translation = pos;
        t.rotation = rot;
    }
}

/// Relèvement d'affichage (m) d'un avion au point `pos` (repère Bevy) : la
/// hauteur des revêtements sur l'aérodrome, effacée entre 3 et 15 m de haut.
pub(crate) fn rehausse_aerodrome(pos: Vec3) -> f32 {
    let (n, e) = (-pos.z, pos.x);
    if crate::aerodrome::airfield_distance(n, e) > 0.0 {
        return 0.0;
    }
    let h = pos.y - crate::world::field_elev();
    crate::aerodrome::REVETEMENT * (1.0 - ((h - 3.0) / 12.0).clamp(0.0, 1.0))
}

/// Allume les feux de navigation si le bus électrique est sous tension ; la
/// balise anticollision clignote (~1 Hz).
pub(crate) fn update_nav_lights(
    sim: Res<Sim>,
    time: Res<Time>,
    input: Res<crate::flight::FlightInput>,
    clock: Res<crate::world::GameClock>,
    cam: Query<&GlobalTransform, With<crate::camera::ChaseCam>>,
    lampes: Query<(&Lampe, &Children)>,
    mut globes: Query<(&Globe, &mut Transform, &mut Visibility, &GlobalTransform)>,
    mut spots: Query<(&Eclaire, Option<&mut SpotLight>, Option<&mut PointLight>)>,
) {
    let alim = sim.0.telemetry.electrical_on;
    let t = time.elapsed_secs();
    let c = cam.get_single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
    let interieur = input.cockpit_view;
    // En plein jour, les feux n'éclairent pas le sol (les globes restent visibles).
    let jour = crate::world::nuit(clock.hours);
    for (lampe, enfants) in &lampes {
        let inter = match lampe {
            Lampe::Navigation => input.feux.nav,
            Lampe::Anticollision => input.feux.balise,
            Lampe::Strobe => input.feux.strobe,
            Lampe::Phare => input.phares || input.feux.roulage,
        };
        let on = alim && inter && lampe.allumee(t);
        for e in enfants.iter() {
            if let Ok((g, mut tr, mut vis, gt)) = globes.get_mut(*e) {
                vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
                // Taille apparente minimale (~2 px), éclairs des strobes plus gros.
                let d = gt.translation().distance(c);
                let mut r = g.0.max(d * 0.0012);
                if matches!(*lampe, Lampe::Strobe | Lampe::Anticollision) {
                    r *= 2.0;
                }
                if (tr.scale.x - r).abs() > 0.02 * r {
                    tr.scale = Vec3::splat(r);
                }
            }
            if let Ok((ecl, spot, point)) = spots.get_mut(*e) {
                let i = if !on {
                    0.0
                } else {
                    match ecl.0 {
                        Lampe::Phare => 6.0e7,
                        Lampe::Strobe => 4.0e6,
                        Lampe::Anticollision => 1.5e6,
                        // Feux de position : éclairent un peu le bout d'aile (pas
                        // en vue intérieure, où ils colorent le cockpit).
                        Lampe::Navigation => if interieur { 0.0 } else { 6.0e4 },
                    }
                };
                if let Some(mut s) = spot {
                    s.intensity = i * jour;
                }
                if let Some(mut p) = point {
                    p.intensity = i * jour;
                }
            }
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
    StrobeGauche,
    StrobeDroite,
    Phare,
}

impl Feu {
    /// Position sur l'avion en formes simples.
    fn defaut(self) -> Vec3 {
        match self {
            Feu::Gauche => Vec3::new(-5.5, 0.4, -0.3),
            Feu::Droite => Vec3::new(5.5, 0.4, -0.3),
            Feu::Queue => Vec3::new(0.0, 0.3, 2.9),
            Feu::Balise => Vec3::new(0.0, 0.8, 0.0),
            Feu::StrobeGauche => Vec3::new(-5.5, 0.4, -0.15),
            Feu::StrobeDroite => Vec3::new(5.5, 0.4, -0.15),
            Feu::Phare => Vec3::new(-2.1, 0.4, -0.6),
        }
    }

    fn sur(self, f: &crate::fleet::Feux) -> Vec3 {
        let v = |a: [f32; 3]| Vec3::from_array(a);
        match self {
            Feu::Gauche => v(f.gauche),
            Feu::Droite => v(f.droite),
            Feu::Queue => v(f.queue),
            Feu::Balise => v(f.balise),
            // Strobes juste derrière les feux de position, en bout d'aile.
            Feu::StrobeGauche => v(f.gauche) + Vec3::new(0.0, 0.0, 0.12),
            Feu::StrobeDroite => v(f.droite) + Vec3::new(0.0, 0.0, 0.12),
            // Phares derrière leur verrine au bord d'attaque gauche (≈ 57 % de
            // la demi-envergure sur le PI 01 : b = 3,03 à 3,17 m) ; le globe,
            // petit, reste dans le logement au lieu de flotter devant l'aile.
            Feu::Phare => Vec3::new(f.gauche[0] * 0.565, f.gauche[1] - 0.026, f.gauche[2] - 0.36),
        }
    }
}

/// Racine de la scène glTF chargée sous `AircraftRoot`.
#[derive(Component)]
pub(crate) struct GltfAvion;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Partie {
    AileronGauche,
    AileronDroit,
    Profondeur,
    Direction,
    Helice,
    HeliceLente,
    HeliceRapide,
    VoletGauche,
    VoletDroit,
    /// Compensateur de profondeur (enfant de la gouverne droite).
    Tab,
    /// Roulette avant : orientation (axe de la jambe) et coulisse de l'amortisseur.
    Roulette,
    PorteGauche,
    PorteDroite,
}

/// Débattements du Diam's PI 01, ceux du Cessna 172S (fiche de navigabilité
/// FAA TCDS 3A12, manuel de vol 172S), en degrés autour de la charnière.
/// Convention : positif = bord de fuite vers le bas (direction : vers la
/// droite ; portes : ouverture).
pub(crate) mod debattements {
    /// Ailerons : 20° vers le haut, 15° vers le bas (différentiel : l'aileron
    /// qui monte braque plus, ce qui réduit le lacet inverse).
    pub(crate) const AILERON_HAUT: f32 = 20.0;
    pub(crate) const AILERON_BAS: f32 = 15.0;
    /// Profondeur : 28° vers le haut (manche tiré), 23° vers le bas.
    pub(crate) const PROFONDEUR_HAUT: f32 = 28.0;
    pub(crate) const PROFONDEUR_BAS: f32 = 23.0;
    /// Direction : 16°10' de chaque côté (mesuré perpendiculairement à la charnière).
    pub(crate) const DIRECTION: f32 = 16.0 + 10.0 / 60.0;
    /// Compensateur de profondeur : 22° vers le haut (trim piqueur), 19° vers le bas (trim cabreur).
    pub(crate) const TAB_HAUT: f32 = 22.0;
    pub(crate) const TAB_BAS: f32 = 19.0;
    /// Volets à fente : 0° à 30°, crans 10/20/30 ; moteur électrique ≈ 9 s pour 0 → 30°.
    pub(crate) const VOLETS_MAX: f32 = 30.0;
    pub(crate) const VOLETS_VITESSE: f32 = 30.0 / 9.0;
    /// Roulette avant conjuguée aux palonniers : ±10° (jusqu'à ±30° en
    /// libre, au freinage différentiel ou au tracteur). Recentrée en vol.
    pub(crate) const ROULETTE: f32 = 10.0;
    /// Détente de l'amortisseur avant en vol (m), roues quittant le sol.
    pub(crate) const DETENTE_AVANT_M: f32 = 0.06;
    /// Ouverture des portes jusqu'à la butée (≈ 60° ; valeur relevée sur photos).
    pub(crate) const PORTE: f32 = 60.0;
}

/// Braquage (degrés) pour une commande −1..1 : `bas` si positive, `haut` si négative.
pub(crate) fn braquage(cmd: f32, haut: f32, bas: f32) -> f32 {
    let c = cmd.clamp(-1.0, 1.0);
    if c >= 0.0 { c * bas } else { c * haut }
}

/// Pièces animées sous un nom fixe (modèle maison du PI 01, voir
/// tools/blender/c172/) : nom du nœud, rôle, axe dans le repère LOCAL du nœud
/// (Blender a aligné cet axe sur la charnière).
const PIECES_FIXES: &[(&str, Partie, Vec3)] = &[
    ("volet_g", Partie::VoletGauche, Vec3::X),
    ("volet_d", Partie::VoletDroit, Vec3::X),
    ("tab_trim", Partie::Tab, Vec3::X),
    ("roulette_avant", Partie::Roulette, Vec3::Y),
    ("porte_g", Partie::PorteGauche, Vec3::Y),
    ("porte_d", Partie::PorteDroite, Vec3::Y),
];

/// Pièce animée : entité, pose de repos, axe de charnière dans son repère.
struct Piece {
    entity: Entity,
    repos: Quat,
    repos_t: Vec3,
    axe: Vec3,
    partie: Partie,
}

/// Modèle affiché et ses pièces animées.
#[derive(Resource, Default)]
pub(crate) struct ModeleCourant {
    pub(crate) code: String,
    a_lier: Option<crate::fleet::Animation>,
    pieces: Vec<Piece>,
    angle_helice: f32,
    /// Angle réel des volets (°), qui suit la commande au rythme du moteur.
    volets_deg: f32,
    /// Roulette avant : orientation (°) et détente de l'amortisseur (0 au sol, 1 en vol).
    roulette_deg: f32,
    detente: f32,
    /// Ouverture des portes (0 fermées … 1 en butée) et consigne.
    portes: f32,
    /// Consigne d'ouverture des portes (0..1), à poser par l'embarquement,
    /// la visite prévol… (`ACADEMIE_POSE=portes:1` en essai).
    pub(crate) portes_cible: f32,
}

/// Outil de capture : `ACADEMIE_POSE=volets:30,trim:-1,portes:1,roulette:10,detente:1`
/// impose la pose visuelle de ces pièces (degrés, ou −1..1 pour le trim, 0..1
/// pour portes et détente), sans toucher au modèle de vol.
#[derive(Default, Clone, Copy)]
struct PoseDev {
    volets: Option<f32>,
    trim: Option<f32>,
    portes: Option<f32>,
    roulette: Option<f32>,
    detente: Option<f32>,
}

fn pose_dev() -> PoseDev {
    static P: std::sync::OnceLock<PoseDev> = std::sync::OnceLock::new();
    *P.get_or_init(|| {
        let mut p = PoseDev::default();
        let Ok(v) = std::env::var("ACADEMIE_POSE") else { return p };
        for kv in v.split(',') {
            let Some((k, x)) = kv.split_once(':') else { continue };
            let Ok(x) = x.trim().parse::<f32>() else { continue };
            match k.trim() {
                "volets" => p.volets = Some(x),
                "trim" => p.trim = Some(x),
                "portes" => p.portes = Some(x),
                "roulette" => p.roulette = Some(x),
                "detente" => p.detente = Some(x),
                _ => {}
            }
        }
        p
    })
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
    let mut optionnelles = 0;
    for (n, p, _) in PIECES_FIXES {
        // Axe local : marqué par un axe « modèle » nul (voir plus bas).
        wanted.push((n.to_string(), *p, Vec3::ZERO));
        optionnelles += 1;
    }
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
            let axe = if *axe == Vec3::ZERO {
                // Pièce à nom fixe : axe déjà aligné sur la charnière dans son repère.
                PIECES_FIXES.iter().find(|(_, p, _)| p == partie).map(|(_, _, a)| *a).unwrap_or(Vec3::X)
            } else {
                // Orientation du nœud dans le repère du modèle → axe exprimé
                // localement. Si l'axe local de même nom est presque le même
                // (charnière inclinée, comme la direction du PI 01), on prend
                // l'axe local exact : la gouverne tourne sur SA charnière.
                let (_, rot, _) = (inv * g.affine()).to_scale_rotation_translation();
                let approx = (rot.inverse() * *axe).normalize();
                let local = if axe.x.abs() > 0.5 { Vec3::X } else if axe.y.abs() > 0.5 { Vec3::Y } else { Vec3::Z };
                if approx.dot(local) > 0.8 { local } else { approx }
            };
            pieces.push(Piece { entity: e, repos: t.rotation, repos_t: t.translation, axe, partie: *partie });
        }
    }
    // Scène pas encore chargée (ou transformations pas encore propagées) : on réessaie.
    let obligatoires = pieces.iter().filter(|p| !PIECES_FIXES.iter().any(|(_, f, _)| *f == p.partie)).count();
    if pieces.is_empty() || root_g.translation() == Vec3::ZERO && obligatoires < wanted.len() - optionnelles {
        return;
    }
    info!("{} pièces animées liées sur {}", pieces.len(), wanted.len());
    courant.pieces = pieces;
    courant.a_lier = None;
}

/// Pièces du modèle extérieur masquées en vue cockpit : vues de l'intérieur,
/// le haut du capot et du fuselage ne dépassaient de l'auvent qu'en une
/// mince bande blanche (« ligne qui déborde »). L'auvent et le tableau du
/// cockpit les remplacent.
const MASQUEES_EN_COCKPIT: &[&str] = &[
    "fuselage", "joints", "rivets_fuselage", "nez_capot", "attaches_capot", "cone_helice", "echappement",
    "conduit_entree_0", "conduit_entree_1", "levre_entree_0", "levre_entree_1", "prise_filtre",
];

/// Débuts de noms masqués aussi (pièces du PI 02 posées sur le fuselage,
/// qui flotteraient dans la cabine sans lui).
const PREFIXES_MASQUES_EN_COCKPIT: &[&str] = &["capot_", "echappement", "filet_", "joint_porte", "interieur_"];

#[derive(Component)]
pub(crate) struct MasqueeEnCockpit;

/// Marque les pièces de `MASQUEES_EN_COCKPIT` à leur apparition.
pub(crate) fn marquer_pieces_cockpit(mut commands: Commands, q: Query<(Entity, &Name), Added<Name>>) {
    for (e, n) in &q {
        if MASQUEES_EN_COCKPIT.contains(&n.as_str()) || PREFIXES_MASQUES_EN_COCKPIT.iter().any(|p| n.as_str().starts_with(p)) {
            commands.entity(e).try_insert(MasqueeEnCockpit);
        }
    }
}

/// Cache ces pièces en vue cockpit, les montre en vue extérieure.
pub(crate) fn masquer_en_cockpit(input: Res<FlightInput>, mut q: Query<&mut Visibility, With<MasqueeEnCockpit>>) {
    let v = if input.cockpit_view { Visibility::Hidden } else { Visibility::Inherited };
    for mut vis in &mut q {
        vis.set_if_neq(v);
    }
}

/// Outil de dev : `ACADEMIE_MASQUER=nom1,nom2` masque des pièces du modèle
/// (repérer une pièce sur une capture).
pub(crate) fn masquer_pieces_dev(mut q: Query<(&Name, &mut Visibility), Added<Name>>) {
    let Ok(liste) = std::env::var("ACADEMIE_MASQUER") else { return };
    for (n, mut v) in &mut q {
        if liste.split(',').any(|x| x == n.as_str()) {
            *v = Visibility::Hidden;
        }
    }
}

/// Anime gouvernes et hélice selon les commandes et le régime moteur.
pub(crate) fn animate_aircraft(
    time: Res<Time>,
    sim: Res<Sim>,
    input: Res<FlightInput>,
    state: Res<State<crate::pages::AppState>>,
    cine: Res<crate::cinematique::Cinematique>,
    mut courant: ResMut<ModeleCourant>,
    mut q: Query<(&mut Transform, &mut Visibility)>,
) {
    if courant.pieces.is_empty() {
        return;
    }
    // 0 = arrêté, 1 = plein régime. En fond de générique / tableau de bord,
    // l'avion est scripté : le régime vient de la cinématique.
    let rpm = if crate::cinematique::fond_video(*state.get()) {
        cine.regime()
    } else {
        crate::flight::puissance_moteur(&sim.0) * (0.25 + 0.75 * input.throttle)
    };
    let dt = time.delta_secs();
    courant.angle_helice = (courant.angle_helice + rpm * 140.0 * dt) % std::f32::consts::TAU;
    let spin = courant.angle_helice;
    let deg = f32::to_radians;
    use debattements as d;
    let dev = pose_dev();
    // Volets : le moteur électrique les amène vers la position du levier.
    let cible = dev.volets.unwrap_or(input.flaps.clamp(0.0, 1.0) * d::VOLETS_MAX);
    let pas = d::VOLETS_VITESSE * dt;
    courant.volets_deg += (cible - courant.volets_deg).clamp(-pas, pas);
    if dev.volets.is_some() {
        courant.volets_deg = cible;
    }
    // Roulette avant : suit les palonniers au sol ; en vol, la jambe détendue
    // la recentre (came de centrage), elle ne braque plus.
    let au_sol = sim.0.telemetry.on_ground;
    let k = 1.0 - (-dt / 0.25).exp();
    let detente = dev.detente.unwrap_or(if au_sol { 0.0 } else { 1.0 });
    courant.detente += (detente - courant.detente) * k;
    let roulette = dev.roulette.unwrap_or(if au_sol { -input.rudder.clamp(-1.0, 1.0) * d::ROULETTE } else { 0.0 });
    courant.roulette_deg += (roulette - courant.roulette_deg) * k;
    // Portes : ~1,5 s pour s'ouvrir en grand.
    let portes = dev.portes.unwrap_or(courant.portes_cible).clamp(0.0, 1.0);
    courant.portes += (portes - courant.portes).clamp(-dt / 1.5, dt / 1.5);
    if dev.portes.is_some() {
        courant.portes = portes;
    }
    let trim = dev.trim.unwrap_or(sim.0.trim());
    let (volets, roul, det, porte) = (courant.volets_deg, courant.roulette_deg, courant.detente, courant.portes);
    for p in &courant.pieces {
        let Ok((mut tr, mut vis)) = q.get_mut(p.entity) else { continue };
        let angle = match p.partie {
            // Bord de fuite vers le bas = angle positif autour de +X.
            // Manche à droite (aileron > 0) : aileron gauche en bas, droit en haut.
            Partie::AileronGauche => deg(braquage(input.aileron, d::AILERON_HAUT, d::AILERON_BAS)),
            Partie::AileronDroit => deg(braquage(-input.aileron, d::AILERON_HAUT, d::AILERON_BAS)),
            // Manche tiré (elevator > 0) : bord de fuite en haut.
            Partie::Profondeur => deg(braquage(-input.elevator, d::PROFONDEUR_HAUT, d::PROFONDEUR_BAS)),
            Partie::Direction => input.rudder.clamp(-1.0, 1.0) * deg(d::DIRECTION),
            Partie::Helice | Partie::HeliceLente | Partie::HeliceRapide => spin,
            Partie::VoletGauche | Partie::VoletDroit => deg(volets),
            // Trim cabreur (> 0) : le compensateur descend et pousse la gouverne vers le haut.
            Partie::Tab => deg(braquage(trim, d::TAB_HAUT, d::TAB_BAS)),
            Partie::Roulette => deg(roul),
            Partie::PorteGauche => -deg(porte * d::PORTE),
            Partie::PorteDroite => deg(porte * d::PORTE),
        };
        tr.rotation = p.repos * Quat::from_axis_angle(p.axe, angle);
        if p.partie == Partie::Roulette {
            // La jambe se détend en vol : tige, fourche et roue descendent.
            tr.translation = p.repos_t - p.repos * Vec3::Y * (det * d::DETENTE_AVANT_M);
        }
        // Hélice : pale nette à l'arrêt, disque flou quand elle tourne. Vu du
        // cockpit, le disque faisait un grand voile rond au milieu du ciel :
        // l'œil ne voit presque rien d'une hélice qui tourne, on le cache.
        let cockpit = input.cockpit_view;
        let shown = match p.partie {
            Partie::Helice => rpm < 0.12,
            Partie::HeliceLente => !cockpit && (0.12..0.45).contains(&rpm),
            Partie::HeliceRapide => !cockpit && rpm >= 0.45,
            _ => true,
        };
        let v = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != v {
            *vis = v;
        }
    }
}

#[cfg(test)]
mod tests_feux {
    use super::*;

    #[test]
    fn clignotements() {
        // Strobe : double éclair (0–50 ms et 140–190 ms) toutes les 1,2 s.
        assert!(Lampe::Strobe.allumee(0.02) && !Lampe::Strobe.allumee(0.1) && Lampe::Strobe.allumee(0.16));
        assert!(!Lampe::Strobe.allumee(0.6) && Lampe::Strobe.allumee(1.21));
        // Anticollision : un éclat par 1,1 s ; navigation : fixe.
        assert!(Lampe::Anticollision.allumee(0.05) && !Lampe::Anticollision.allumee(0.5));
        assert!(Lampe::Navigation.allumee(0.5));
    }

    /// Débattements du C172S (TCDS 3A12) : différentiel des ailerons,
    /// profondeur 28/23, direction 16°10', compensateur 22/19, volets 30°.
    #[test]
    fn debattements_c172s() {
        use debattements as d;
        // Manche à fond à droite : aileron gauche 15° en bas, droit 20° en haut.
        assert_eq!(braquage(1.0, d::AILERON_HAUT, d::AILERON_BAS), 15.0);
        assert_eq!(braquage(-1.0, d::AILERON_HAUT, d::AILERON_BAS), -20.0);
        // Manche tiré à fond (elevator = 1) : bord de fuite 28° en haut ; poussé : 23° en bas.
        assert_eq!(braquage(-1.0, d::PROFONDEUR_HAUT, d::PROFONDEUR_BAS), -28.0);
        assert_eq!(braquage(1.0, d::PROFONDEUR_HAUT, d::PROFONDEUR_BAS), 23.0);
        assert!((d::DIRECTION - 16.1667).abs() < 1e-3);
        // Trim cabreur à fond : compensateur 19° en bas ; piqueur : 22° en haut.
        assert_eq!(braquage(1.0, d::TAB_HAUT, d::TAB_BAS), 19.0);
        assert_eq!(braquage(-1.0, d::TAB_HAUT, d::TAB_BAS), -22.0);
        // Commande hors bornes : écrêtée.
        assert_eq!(braquage(3.0, d::AILERON_HAUT, d::AILERON_BAS), 15.0);
        // Volets 0 → 30° en ~9 s ; roulette ±10°.
        assert_eq!(d::VOLETS_MAX, 30.0);
        assert!((d::VOLETS_MAX / d::VOLETS_VITESSE - 9.0).abs() < 1e-4);
        assert_eq!(d::ROULETTE, 10.0);
    }

    /// Le modèle du PI 01 porte bien les nœuds animés attendus, avec la
    /// hiérarchie voulue (compensateur sous la gouverne droite, roue sous la
    /// roulette orientable, vitre sous la porte).
    #[test]
    fn modele_pi01_pieces_mobiles() {
        let chemin = crate::fleet::asset_root().join("aircraft/C172/exterieur.glb");
        let Ok(octets) = std::fs::read(&chemin) else { return };
        let n = u32::from_le_bytes(octets[12..16].try_into().unwrap()) as usize;
        let v: serde_json::Value = serde_json::from_slice(&octets[20..20 + n]).expect("JSON glTF");
        let noeuds = v["nodes"].as_array().unwrap();
        for nom in ["aileron_g", "aileron_d", "profondeur_d", "direction", "volet_g", "volet_d", "tab_trim", "roulette_avant", "porte_g", "porte_d"] {
            assert!(noeuds.iter().any(|x| x["name"] == nom), "nœud {nom} absent de {}", chemin.display());
        }
        let enfants = |parent: &str| -> Vec<String> {
            let p = noeuds.iter().find(|x| x["name"] == parent).unwrap();
            p["children"].as_array().map(|c| c.iter().map(|i| noeuds[i.as_u64().unwrap() as usize]["name"].as_str().unwrap().to_string()).collect()).unwrap_or_default()
        };
        assert!(enfants("profondeur_d").contains(&"tab_trim".to_string()));
        assert!(enfants("roulette_avant").contains(&"roue_avant".to_string()));
        assert!(enfants("roulette_avant").contains(&"carenage_avant".to_string()));
        assert!(enfants("porte_g").contains(&"vitre_porte_g".to_string()));
        assert!(enfants("direction").contains(&"feu_queue".to_string()));
    }
}
