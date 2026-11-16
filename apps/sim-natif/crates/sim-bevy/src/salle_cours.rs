//! Salle de classe 3D (coquille) : on y « assiste » à une leçon de théorie.
//! Des élèves sont assis à leurs pupitres, l'instructeur est au tableau et
//! présente la leçon diapo par diapo, avec la voix de synthèse française (SAPI,
//! réutilisée de `instructeur.rs`) et des sous-titres.
//!
//! Le contenu vient de la leçon choisie (`pages::CoursOuvert`) : son texte est
//! découpé en diapos. Quand tu fourniras le contenu PPL/LAPL, il remplacera
//! simplement ce texte — la mécanique d'affichage ne change pas.
//!
//! Commandes : Espace lecture/pause · ← / → diapo précédente / suivante ·
//! Échap pour revenir à la leçon.

use std::io::Write as _;
use std::sync::Mutex;

use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;

use crate::camera::ChaseCam;
use crate::net;
use crate::pages::{self, AppState, CoursOuvert, UiFonts};

/// Emplacement de la salle dans le monde (loin de l'aérodrome, close sur
/// elle-même : rien du décor extérieur n'y entre).
const SALLE: Vec3 = Vec3::new(5000.0, 500.0, 5000.0);

pub(crate) struct SalleCoursPlugin;

impl Plugin for SalleCoursPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cours>()
            .add_systems(OnEnter(AppState::Cours), entrer)
            .add_systems(OnExit(AppState::Cours), sortir)
            .add_systems(Update, (cadrer, maj_cours, maj_ui, animer).run_if(in_state(AppState::Cours)));
    }
}

// ---------------------------------------------------------------------------
// Diapos et état du cours.
// ---------------------------------------------------------------------------
struct Slide {
    titre: String,
    puces: Vec<String>,
    narration: String,
}

#[derive(Resource, Default)]
struct Cours {
    slides: Vec<Slide>,
    idx: usize,
    lecture: bool,
    /// Temps écoulé sur la diapo courante (s).
    t: f32,
    /// Diapo déjà annoncée (pour ne parler qu'au changement).
    parle: Option<usize>,
    voix: Option<Mutex<std::process::ChildStdin>>,
    voix_essayee: bool,
}

impl Cours {
    /// Parle une phrase (une seule ligne ; la nouvelle coupe l'ancienne).
    fn parler(&mut self, texte: &str) {
        if std::env::var("ACADEMIE_VOIX").as_deref() == Ok("0") {
            return;
        }
        if !self.voix_essayee {
            self.voix_essayee = true;
            self.voix = crate::instructeur::lancer_voix().map(Mutex::new);
        }
        let ligne: String = texte.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut perdu = false;
        if let Some(v) = &self.voix {
            if let Ok(mut w) = v.lock() {
                perdu = writeln!(w, "{ligne}").and_then(|_| w.flush()).is_err();
            }
        }
        if perdu {
            self.voix = None;
        }
    }

    fn taire(&mut self) {
        if self.voix.is_some() {
            self.parler(" ");
        }
    }

    fn slide(&self) -> Option<&Slide> {
        self.slides.get(self.idx)
    }
}

/// Durée d'une diapo (s), estimée sur la longueur de la narration (~2,7 mots/s).
fn duree(s: &Slide) -> f32 {
    (s.narration.split_whitespace().count() as f32 * 0.37).max(4.0)
}

fn court(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end())
    }
}

/// Découpe une leçon en diapos (titre + puces + narration).
fn construire_slides(titre: &str, module: &str, contenu: &str) -> Vec<Slide> {
    let mut slides = vec![Slide {
        titre: titre.to_string(),
        puces: vec!["Cours théorique".into(), format!("Module : {module}")],
        narration: format!("Bonjour à toutes et à tous. Aujourd'hui, nous étudions : {titre}."),
    }];
    let phrases: Vec<String> = contenu.split('.').map(|s| s.trim().to_string()).filter(|s| s.chars().count() > 4).collect();
    for ch in phrases.chunks(2) {
        let puces: Vec<String> = ch.iter().map(|p| court(p, 110)).collect();
        let narration = format!("{}.", ch.join(". "));
        slides.push(Slide { titre: titre.to_string(), puces, narration });
    }
    slides.push(Slide {
        titre: "Et maintenant ?".into(),
        puces: vec!["Passe le quiz pour valider la leçon.".into(), "Mets le cours en pratique en vol.".into()],
        narration: "Voilà pour ce cours. Passez le quiz pour valider la leçon, puis mettez-la en pratique en vol. Bon vol !".into(),
    });
    slides
}

// ---------------------------------------------------------------------------
// Composants de la scène et de l'interface.
// ---------------------------------------------------------------------------
#[derive(Component)]
struct RacineSalle;
#[derive(Component)]
struct Pointeur;
#[derive(Component)]
struct UiTitre;
#[derive(Component)]
struct UiPuces;
#[derive(Component)]
struct UiCompteur;
#[derive(Component)]
struct UiSousTitre;

// ---------------------------------------------------------------------------
// Construction de la salle.
// ---------------------------------------------------------------------------
struct Pal {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    mur: Handle<StandardMaterial>,
    sol: Handle<StandardMaterial>,
    plafond: Handle<StandardMaterial>,
    ecran: Handle<StandardMaterial>,
    cadre: Handle<StandardMaterial>,
    fenetre: Handle<StandardMaterial>,
    bois: Handle<StandardMaterial>,
    chaise: Handle<StandardMaterial>,
    pantalon: Handle<StandardMaterial>,
    cheveux: Handle<StandardMaterial>,
    pointeur: Handle<StandardMaterial>,
    instr_haut: Handle<StandardMaterial>,
    chemises: Vec<Handle<StandardMaterial>>,
    peaux: Vec<Handle<StandardMaterial>>,
}

fn boite(p: &mut ChildBuilder, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, c: Vec3, s: Vec3) {
    p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(c).with_scale(s), NotShadowCaster));
}

fn sph(p: &mut ChildBuilder, pal: &Pal, mat: &Handle<StandardMaterial>, c: Vec3, r: f32) {
    p.spawn((Mesh3d(pal.sphere.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(c).with_scale(Vec3::splat(r)), NotShadowCaster));
}

/// Élève assis à son pupitre (local, l'élève regarde vers −Z = le tableau).
fn eleve(p: &mut ChildBuilder, pal: &Pal, x: f32, z: f32, n: usize) {
    let chemise = pal.chemises[n % pal.chemises.len()].clone();
    let peau = pal.peaux[n % pal.peaux.len()].clone();
    // Chaise.
    boite(p, &pal.cube, &pal.chaise, Vec3::new(x, 0.42, z), Vec3::new(0.46, 0.05, 0.46));
    boite(p, &pal.cube, &pal.chaise, Vec3::new(x, 0.72, z + 0.21), Vec3::new(0.46, 0.6, 0.05));
    boite(p, &pal.cube, &pal.chaise, Vec3::new(x, 0.21, z), Vec3::new(0.1, 0.42, 0.1));
    // Pupitre devant (vers −Z).
    boite(p, &pal.cube, &pal.bois, Vec3::new(x, 0.72, z - 0.55), Vec3::new(1.0, 0.05, 0.5));
    boite(p, &pal.cube, &pal.bois, Vec3::new(x, 0.5, z - 0.78), Vec3::new(1.0, 0.4, 0.04));
    for sx in [-0.4, 0.4] {
        boite(p, &pal.cube, &pal.bois, Vec3::new(x + sx, 0.36, z - 0.33), Vec3::new(0.06, 0.72, 0.06));
    }
    // Personne assise : bassin, buste, tête, cheveux, bras, cuisses, tibias.
    boite(p, &pal.cube, &pal.pantalon, Vec3::new(x, 0.46, z), Vec3::new(0.42, 0.22, 0.3));
    boite(p, &pal.cube, &chemise, Vec3::new(x, 0.8, z - 0.02), Vec3::new(0.4, 0.5, 0.26));
    sph(p, pal, &peau, Vec3::new(x, 1.14, z - 0.02), 0.13);
    sph(p, pal, &pal.cheveux, Vec3::new(x, 1.19, z + 0.0), 0.14);
    for sx in [-0.26, 0.26] {
        boite(p, &pal.cube, &chemise, Vec3::new(x + sx, 0.72, z - 0.14), Vec3::new(0.1, 0.12, 0.42));
        boite(p, &pal.cube, &pal.pantalon, Vec3::new(x + sx * 0.46, 0.45, z - 0.24), Vec3::new(0.16, 0.14, 0.44));
        boite(p, &pal.cube, &pal.pantalon, Vec3::new(x + sx * 0.46, 0.23, z - 0.44), Vec3::new(0.14, 0.44, 0.14));
    }
}

/// Instructeur debout près du tableau (regarde vers +Z = les élèves).
fn instructeur(p: &mut ChildBuilder, pal: &Pal, x: f32, z: f32) {
    for sx in [-0.12, 0.12] {
        boite(p, &pal.cube, &pal.pantalon, Vec3::new(x + sx, 0.45, z), Vec3::new(0.16, 0.9, 0.18));
    }
    boite(p, &pal.cube, &pal.instr_haut, Vec3::new(x, 1.18, z), Vec3::new(0.46, 0.72, 0.26));
    sph(p, pal, &pal.peaux[0], Vec3::new(x, 1.74, z), 0.14);
    sph(p, pal, &pal.cheveux, Vec3::new(x, 1.8, z - 0.02), 0.15);
    // Bras gauche le long du corps.
    boite(p, &pal.cube, &pal.instr_haut, Vec3::new(x - 0.3, 1.2, z), Vec3::new(0.1, 0.62, 0.14));
    // Bras droit levé vers le tableau (−Z) + baguette (pivote autour de l'épaule).
    p.spawn((Transform::from_translation(Vec3::new(x + 0.28, 1.45, z - 0.1)), Visibility::default(), Pointeur))
        .with_children(|b| {
            boite(b, &pal.cube, &pal.instr_haut, Vec3::new(0.0, 0.0, -0.22), Vec3::new(0.1, 0.12, 0.5));
            boite(b, &pal.cube, &pal.pointeur, Vec3::new(0.0, 0.05, -0.85), Vec3::new(0.03, 0.03, 1.1));
        });
}

#[allow(clippy::too_many_arguments)]
fn entrer(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    backend: Res<net::Backend>,
    choisi: Res<CoursOuvert>,
    fonts: Res<UiFonts>,
    mut cours: ResMut<Cours>,
) {
    // --- Diapos à partir de la leçon choisie. ---
    let lessons = pages::formation_lessons(&backend);
    // Leçon choisie dans la formation ; sinon la première (entrée directe / dev).
    let lecon = choisi.0.as_deref().and_then(|code| lessons.iter().find(|l| l.code == code)).or_else(|| lessons.first());
    let slides = match lecon {
        Some(l) => {
            let contenu = l.content.as_deref().or(l.summary.as_deref()).unwrap_or("");
            construire_slides(&l.title, pages::module_label(&l.module), contenu)
        }
        None => construire_slides("Cours", "THÉORIE", "Choisis une leçon dans la formation pour la suivre en salle."),
    };
    cours.slides = slides;
    cours.idx = 0;
    cours.t = 0.0;
    cours.lecture = true;
    cours.parle = None;

    // --- Palette. ---
    let mat = |m: &mut Assets<StandardMaterial>, c: [f32; 3], r: f32| {
        m.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: r, ..default() })
    };
    let ecran = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.96, 0.98),
        emissive: LinearRgba::rgb(0.25, 0.25, 0.28),
        perceptual_roughness: 0.9,
        ..default()
    });
    let fenetre = materials.add(StandardMaterial {
        base_color: Color::srgb(0.66, 0.82, 0.95),
        emissive: LinearRgba::rgb(0.6, 0.78, 0.95),
        ..default()
    });
    let pal = Pal {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("icosphère")),
        mur: mat(&mut materials, [0.86, 0.84, 0.78], 0.9),
        sol: mat(&mut materials, [0.46, 0.33, 0.21], 0.8),
        plafond: mat(&mut materials, [0.92, 0.92, 0.94], 0.9),
        ecran,
        cadre: mat(&mut materials, [0.10, 0.10, 0.12], 0.6),
        fenetre,
        bois: mat(&mut materials, [0.55, 0.40, 0.26], 0.7),
        chaise: mat(&mut materials, [0.16, 0.18, 0.24], 0.6),
        pantalon: mat(&mut materials, [0.18, 0.20, 0.28], 0.8),
        cheveux: mat(&mut materials, [0.07, 0.05, 0.04], 0.8),
        pointeur: mat(&mut materials, [0.70, 0.55, 0.30], 0.6),
        instr_haut: mat(&mut materials, [0.20, 0.35, 0.55], 0.7),
        chemises: [[0.85, 0.30, 0.15], [0.90, 0.72, 0.15], [0.20, 0.55, 0.70], [0.25, 0.60, 0.35], [0.70, 0.25, 0.45], [0.92, 0.92, 0.92], [0.45, 0.30, 0.65]]
            .into_iter()
            .map(|c| mat(&mut materials, c, 0.8))
            .collect(),
        peaux: [[0.74, 0.56, 0.42], [0.55, 0.40, 0.28], [0.36, 0.25, 0.17]].into_iter().map(|c| mat(&mut materials, c, 0.7)).collect(),
    };

    // --- Salle (racine : despawn automatique en quittant l'état). ---
    let root = commands.spawn((Transform::from_translation(SALLE), Visibility::default(), StateScoped(AppState::Cours), RacineSalle, Name::new("Salle de cours"))).id();
    commands.entity(root).with_children(|p| {
        // Sol, plafond, murs.
        boite(p, &pal.cube, &pal.sol, Vec3::new(0.0, -0.05, 0.0), Vec3::new(10.0, 0.1, 13.0));
        boite(p, &pal.cube, &pal.plafond, Vec3::new(0.0, 3.0, 0.0), Vec3::new(10.0, 0.1, 13.0));
        boite(p, &pal.cube, &pal.mur, Vec3::new(0.0, 1.5, 6.5), Vec3::new(10.0, 3.0, 0.1)); // arrière
        boite(p, &pal.cube, &pal.mur, Vec3::new(0.0, 1.5, -6.0), Vec3::new(10.0, 3.0, 0.1)); // avant (tableau)
        boite(p, &pal.cube, &pal.mur, Vec3::new(5.0, 1.5, 0.0), Vec3::new(0.1, 3.0, 13.0)); // droite
        boite(p, &pal.cube, &pal.mur, Vec3::new(-5.0, 1.5, 0.0), Vec3::new(0.1, 3.0, 13.0)); // gauche
        // Fenêtres sur le mur gauche.
        for z in [-2.5, 0.5, 3.5] {
            boite(p, &pal.cube, &pal.cadre, Vec3::new(-4.93, 1.7, z), Vec3::new(0.06, 1.4, 1.9));
            boite(p, &pal.cube, &pal.fenetre, Vec3::new(-4.9, 1.7, z), Vec3::new(0.04, 1.2, 1.7));
        }
        // Tableau / écran de projection sur le mur avant.
        boite(p, &pal.cube, &pal.cadre, Vec3::new(0.0, 1.78, -5.97), Vec3::new(4.9, 2.4, 0.05));
        boite(p, &pal.cube, &pal.ecran, Vec3::new(0.0, 1.78, -5.93), Vec3::new(4.5, 2.1, 0.04));
        // Estrade.
        boite(p, &pal.cube, &pal.bois, Vec3::new(0.0, 0.08, -5.1), Vec3::new(4.0, 0.16, 1.4));
        // Instructeur.
        instructeur(p, &pal, -1.6, -4.9);
        // Élèves : 4 rangées × 4 colonnes.
        let mut n = 0;
        for z in [3.6, 2.0, 0.4, -1.2] {
            for x in [-3.0, -1.0, 1.0, 3.0] {
                eleve(p, &pal, x, z, n);
                n += 1;
            }
        }
        // Éclairage intérieur.
        for x in [-2.2, 2.2] {
            p.spawn((PointLight { intensity: 120_000.0, range: 16.0, shadows_enabled: false, color: Color::srgb(1.0, 0.98, 0.92), ..default() }, Transform::from_xyz(x, 2.8, 0.0)));
        }
    });

    // --- Interface : « diapo » sur le tableau, sous-titres, aide. ---
    let police = |t: f32| TextFont { font: fonts.ui.clone(), font_size: t, ..default() };
    // Panneau diapo, placé sur la zone du tableau (caméra fixe).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(70.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-330.0)),
                width: Val::Px(660.0),
                padding: UiRect::all(Val::Px(18.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.98, 0.98, 0.96, 0.96)),
            BorderColor(Color::srgb(0.10, 0.10, 0.12)),
            StateScoped(AppState::Cours),
        ))
        .with_children(|r| {
            r.spawn((Text::new(""), police(13.0), TextColor(Color::srgb(0.30, 0.45, 0.70)), UiCompteur));
            r.spawn((Text::new(""), police(27.0), TextColor(Color::srgb(0.08, 0.10, 0.14)), UiTitre));
            r.spawn((Text::new(""), police(18.0), TextColor(Color::srgb(0.16, 0.18, 0.22)), UiPuces));
        });
    // Sous-titres.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(70.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-440.0)),
                width: Val::Px(880.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.06, 0.72)),
            StateScoped(AppState::Cours),
        ))
        .with_children(|r| {
            r.spawn((Text::new(""), police(19.0), TextColor(Color::srgb(0.96, 0.97, 0.85)), UiSousTitre));
        });
    // Aide.
    commands.spawn((
        Node { position_type: PositionType::Absolute, bottom: Val::Px(24.0), left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-300.0)), width: Val::Px(600.0), justify_content: JustifyContent::Center, ..default() },
        Text::new("Espace : lecture / pause     ←  → : diapo     Échap : revenir à la leçon"),
        police(14.0),
        TextColor(Color::srgb(0.70, 0.76, 0.84)),
        StateScoped(AppState::Cours),
    ));
}

fn sortir(mut cours: ResMut<Cours>) {
    cours.taire();
}

// ---------------------------------------------------------------------------
// Logique : lecture, navigation, narration.
// ---------------------------------------------------------------------------
fn maj_cours(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut cours: ResMut<Cours>, mut next: ResMut<NextState<AppState>>) {
    if keys.just_pressed(KeyCode::Escape) {
        cours.taire();
        next.set(AppState::Formation);
        return;
    }
    let n = cours.slides.len();
    if n == 0 {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        cours.lecture = !cours.lecture;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyN) {
        cours.idx = (cours.idx + 1).min(n - 1);
        cours.t = 0.0;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyP) {
        cours.idx = cours.idx.saturating_sub(1);
        cours.t = 0.0;
    }
    // Avance automatique au fil de la narration.
    if cours.lecture && cours.idx + 1 < n {
        cours.t += time.delta_secs();
        let fin = cours.slide().map(duree).unwrap_or(5.0);
        if cours.t >= fin {
            cours.idx += 1;
            cours.t = 0.0;
        }
    }
    // Annonce la diapo si elle vient de changer.
    if cours.parle != Some(cours.idx) {
        let narration = cours.slide().map(|s| s.narration.clone());
        if let Some(nar) = narration {
            cours.parler(&nar);
        }
        cours.parle = Some(cours.idx);
    }
}

#[allow(clippy::type_complexity)]
fn maj_ui(
    cours: Res<Cours>,
    mut q: ParamSet<(
        Query<&mut Text, With<UiTitre>>,
        Query<&mut Text, With<UiPuces>>,
        Query<&mut Text, With<UiCompteur>>,
        Query<&mut Text, With<UiSousTitre>>,
    )>,
) {
    let Some(s) = cours.slide() else { return };
    let n = cours.slides.len();
    let compteur = format!("DIAPO {}/{}   ·   {}", cours.idx + 1, n, if cours.lecture { "▶ lecture" } else { "⏸ pause" });
    let puces = s.puces.iter().map(|p| format!("•  {p}")).collect::<Vec<_>>().join("\n");
    for mut t in q.p0().iter_mut() {
        if t.0 != s.titre {
            t.0 = s.titre.clone();
        }
    }
    for mut t in q.p1().iter_mut() {
        if t.0 != puces {
            t.0 = puces.clone();
        }
    }
    for mut t in q.p2().iter_mut() {
        if t.0 != compteur {
            t.0 = compteur.clone();
        }
    }
    for mut t in q.p3().iter_mut() {
        if t.0 != s.narration {
            t.0 = s.narration.clone();
        }
    }
}

/// Place la caméra au fond de la salle, en léger surplomb, vers le tableau.
/// Fait chaque image (robuste à l'ordre de création de la caméra au démarrage).
fn cadrer(mut cam: Query<(&mut Transform, Option<&mut Projection>), With<ChaseCam>>) {
    let Ok((mut t, proj)) = cam.get_single_mut() else { return };
    let pos = SALLE + Vec3::new(0.0, 2.1, 6.0);
    let cible = SALLE + Vec3::new(0.0, 1.4, -5.6);
    let voulu = Transform::from_translation(pos).looking_at(cible, Vec3::Y);
    if *t != voulu {
        *t = voulu;
    }
    if let Some(mut p) = proj {
        let fov = 60f32.to_radians();
        if !matches!(&*p, Projection::Perspective(pp) if (pp.fov - fov).abs() < 1e-3) {
            *p = Projection::Perspective(PerspectiveProjection { fov, ..default() });
        }
    }
}

/// Léger mouvement de la baguette de l'instructeur.
fn animer(time: Res<Time>, mut q: Query<&mut Transform, With<Pointeur>>) {
    let a = (time.elapsed_secs() * 0.8).sin() * 0.12;
    for mut t in &mut q {
        t.rotation = Quat::from_rotation_x(-0.5 + a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_construites() {
        let s = construire_slides("Portance", "AERODYNAMIQUE", "La portance dépend de la vitesse. Au-delà de l'incidence critique, l'aile décroche.");
        // Intro + contenu + conclusion.
        assert!(s.len() >= 3);
        assert_eq!(s[0].titre, "Portance");
        assert!(duree(&s[0]) >= 4.0);
    }

    #[test]
    fn court_tronque_sur_les_caracteres() {
        assert_eq!(court("abcdef", 10), "abcdef");
        assert!(court("abcdefghijklmnop", 6).chars().count() <= 6);
    }
}
