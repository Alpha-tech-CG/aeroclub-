//! Rendu (renderer) : ciel, brume, sol lointain, HDR, ombres et préréglages
//! graphiques. Étape « ciel et rendu » de `docs/etude-msfs2020.md` §6, en
//! version légère (sans nuages volumétriques).
//!
//! - **Portée de vue** : la caméra voit jusqu'à 60 km (Bevy coupait à 1 000 m,
//!   d'où le bord net du terrain à l'horizon).
//! - **Ciel** : dôme en dégradé horizon → zénith qui suit l'heure du jeu.
//! - **Brume** : brume atmosphérique dont la couleur suit le ciel ; elle fond le
//!   lointain dans l'horizon comme l'air réel.
//! - **Sol lointain** : grand plan sous le relief, pour qu'au loin on voie du sol
//!   (fondu dans la brume) et non le vide.
//! - **HDR + tonemapping + bloom** : lumières et feux plus crédibles.
//! - **Préréglages** Bas / Moyen / Haut (ombres, anticrénelage, bloom, distance).
//! - **F3** : compteur d'images par seconde (débogage, voir l'étude §6 étape 0).

use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::pbr::{CascadeShadowConfigBuilder, DistanceFog, FogFalloff, NotShadowCaster};
use bevy::prelude::*;

use crate::camera::ChaseCam;
use crate::instruments::InstrumentCam;
use crate::pages::AppState;
use crate::world::{GameClock, Sun};

/// Distance de vue maximale (m).
const FAR: f32 = 60_000.0;
/// Rayon du dôme de ciel (m), sous la distance de vue.
const SKY_R: f32 = 40_000.0;

/// Préréglage graphique (du plus léger au plus beau).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Preset {
    Bas,
    Moyen,
    Haut,
    /// Carte graphique dédiée : anticrénelage temporel, occlusion haute
    /// qualité, ombres 4K sur 3 km, détail plus loin.
    Ultra,
}

impl Preset {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Preset::Bas => "Bas",
            Preset::Moyen => "Moyen",
            Preset::Haut => "Haut",
            Preset::Ultra => "Ultra",
        }
    }
    /// Facteur de portée du détail (quartiers 3D, arbres) : sur un GPU intégré,
    /// le coût vient du NOMBRE d'objets dessinés, pas de la résolution (mesuré :
    /// même cadence en 640 et 1280 px de large). En Bas, le détail s'arrête plus
    /// près ; au-delà, la brume et le sol satellite prennent le relais.
    pub(crate) fn portee(self) -> f32 {
        match self {
            Preset::Bas => 0.5,
            Preset::Moyen => 0.75,
            Preset::Haut => 1.0,
            Preset::Ultra => 1.4,
        }
    }

    pub(crate) fn next(self) -> Self {
        match self {
            Preset::Bas => Preset::Moyen,
            Preset::Moyen => Preset::Haut,
            Preset::Haut => Preset::Ultra,
            Preset::Ultra => Preset::Bas,
        }
    }
}

/// Réglages graphiques courants (modifiables dans Options).
#[derive(Resource)]
pub(crate) struct Graphics {
    pub(crate) preset: Preset,
    /// Visibilité météo (m) : distance à laquelle la brume masque presque tout.
    pub(crate) visibility_m: f32,
    /// Voile nuageux (0 = ciel clair, 1 = couvert sombre) : grise le ciel.
    /// Réglé par `meteo.rs`.
    pub(crate) voile: f32,
}

impl Default for Graphics {
    fn default() -> Self {
        Self { preset: Preset::Haut, visibility_m: 18_000.0, voile: 0.0 }
    }
}

#[derive(Component)]
struct SkyDome;

/// Couleurs courantes du ciel (calculées selon l'heure).
#[derive(Resource, Clone, Copy)]
pub(crate) struct SkyColors {
    pub(crate) zenith: Color,
    pub(crate) horizon: Color,
    pub(crate) ground_haze: Color,
    /// Horizon selon la direction (brume), déjà exposé et grisé.
    pub(crate) brume: crate::atmosphere::Horizon,
    /// Part de blanc laiteux de la brume (brume, brouillard, orage), posée
    /// par `meteo::brume` : le bas du ciel prend la même teinte que le relief.
    pub(crate) blanc: f32,
}

impl Default for SkyColors {
    fn default() -> Self {
        Self {
            zenith: Color::srgb(0.20, 0.42, 0.80),
            horizon: Color::srgb(0.70, 0.80, 0.92),
            ground_haze: Color::srgb(0.62, 0.70, 0.78),
            brume: crate::atmosphere::Horizon::default(),
            blanc: 0.0,
        }
    }
}

#[derive(Component)]
struct FpsText;

pub(crate) struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((FrameTimeDiagnosticsPlugin, bevy::core_pipeline::experimental::taa::TemporalAntiAliasPlugin))
            .init_resource::<Graphics>()
            .init_resource::<SkyColors>()
            .add_systems(PostStartup, (preset_selon_gpu, setup_render).chain())
            .add_systems(Update, (update_sky, follow_sky, crate::ciel_env::ambiance, ombres_selon_vue, apply_graphics, fps_toggle, fps_update, mesure_perf))
            .add_systems(Update, qualite_auto.run_if(in_state(AppState::Flight)))
            .add_systems(Update, adaptation_oeil)
            .add_systems(OnEnter(AppState::Flight), spawn_fps);
    }
}

fn lerp(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (a.to_linear(), b.to_linear());
    Color::LinearRgba(LinearRgba::new(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        1.0,
    ))
}

/// Caméra HDR + portée longue + brume ; dôme de ciel ; sol lointain ; ombres.
#[allow(clippy::too_many_arguments)]
pub(crate) fn setup_render(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cams: Query<(Entity, &mut Camera), With<ChaseCam>>,
    suns: Query<Entity, With<Sun>>,
    sky: Res<SkyColors>,
    gfx: Res<Graphics>,
    tex: Option<Res<crate::decor::Textures>>,
    mut images: ResMut<Assets<Image>>,
    mut ciel_mats: ResMut<Assets<crate::atmosphere::CielMat>>,
) {
    use crate::region::{region_e, region_n};
    // Couleur moyenne de l'image satellite si elle existe (raccord sans couture).
    let lointain = tex.as_ref().and_then(|t| t.sol.as_ref().map(|(_, c)| *c)).unwrap_or(Color::srgb(0.30, 0.43, 0.25));
    // Éclairage d'ambiance par le ciel (remplace l'ambiance uniforme).
    let env = crate::ciel_env::creer(&mut images, &sky, lointain);

    // (La caméra des instruments rend dans sa propre texture : elle ne partage
    // plus le réglage HDR de la vue 3D.)
    for (entity, mut cam) in &mut cams {
        cam.hdr = true;
        commands.entity(entity).insert((
            Projection::Perspective(PerspectiveProjection { far: FAR, ..default() }),
            Tonemapping::TonyMcMapface,
            // Brume de la couleur EXACTE du ciel à l'horizon : le lointain se
            // fond dans le ciel sans démarcation.
            DistanceFog {
                color: sky.horizon,
                directional_light_color: Color::srgba(1.0, 0.92, 0.75, 0.5),
                directional_light_exponent: 24.0,
                falloff: FogFalloff::from_visibility_squared(gfx.visibility_m),
            },
            EnvironmentMapLight {
                diffuse_map: env.diffus.clone(),
                specular_map: env.speculaire.clone(),
                intensity: crate::ciel_env::INTENSITE,
                ..default()
            },
            // Étalonnage : un peu plus de contraste et de couleur (l'image
            // tonemappée paraissait délavée), ombres légèrement refroidies.
            bevy::render::view::ColorGrading {
                global: bevy::render::view::ColorGradingGlobal { post_saturation: 1.12, ..default() },
                shadows: bevy::render::view::ColorGradingSection { contrast: 1.0, saturation: 1.05, ..default() },
                midtones: bevy::render::view::ColorGradingSection { contrast: 1.06, ..default() },
                highlights: bevy::render::view::ColorGradingSection { contrast: 1.04, ..default() },
            },
        ));
    }
    commands.insert_resource(env);

    // Ombres en cascades : nettes près de l'avion, encore présentes au loin.
    for sun in &suns {
        commands.entity(sun).insert(
            CascadeShadowConfigBuilder {
                // 3 cascades jusqu'à 1,5 km : au-delà, les ombres ne se voient plus
                // depuis l'avion et coûtent cher (bâti des chunks).
                num_cascades: 3,
                first_cascade_far_bound: 60.0,
                maximum_distance: 1_500.0,
                ..default()
            }
            .build(),
        );
    }

    // Dôme de ciel (sphère vue de l'intérieur, sans éclairage ni brume).
    // Le ciel est calculé pixel par pixel (`ciel.wgsl`) : la sphère ne sert
    // que de support (vue de l'intérieur).
    let dome = Sphere::new(1.0).mesh().uv(48, 24);
    commands.spawn((
        Mesh3d(meshes.add(dome)),
        MeshMaterial3d(ciel_mats.add(crate::atmosphere::CielMat::default())),
        Transform::from_scale(Vec3::splat(SKY_R)),
        NotShadowCaster,
        SkyDome,
    ));

    // Sol lointain : grand plan juste sous le relief (le relief retombe à l'élévation du terrain au
    // bord de la zone jouable), couleur de savane, fondu dans la brume.
    // Cadre de 4 bandes AUTOUR de la région détaillée (sinon il masquerait le
    // fleuve, plus bas que le plateau).
    let ground_mat = materials.add(StandardMaterial {
        base_color: lointain,
        perceptual_roughness: 1.0,
        ..default()
    });
    let (w, s, e, n) = (region_e()[0], region_n()[0], region_e()[1], region_n()[1]);
    // Avec le relief national (vol de ville en ville), `relief_lointain.rs` le remplace.
    let bandes = if crate::relief_lointain::actif() { Vec::new() } else { vec![(-FAR, w, -FAR, FAR), (e, FAR, -FAR, FAR), (w, e, -FAR, s), (w, e, n, FAR)] };
    for (x0, x1, n0, n1) in bandes {
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(x1 - x0, n1 - n0))),
            MeshMaterial3d(ground_mat.clone()),
            Transform::from_xyz((x0 + x1) / 2.0, crate::world::field_elev() - 0.6, -(n0 + n1) / 2.0),
            NotShadowCaster,
        ));
    }
}

/// Couleurs de sommet du dôme : dégradé horizon → zénith (sous l'horizon : brume).
/// Écart d'exposition (EV) en cabine : l'œil s'ouvre pour voir le tableau de
/// bord, à l'ombre du toit (le dehors paraît alors plus lumineux par les vitres).
pub(crate) const EV_CABINE: f32 = 0.6;

/// Exposition cible de la caméra (EV100 ; plus bas = image plus claire).
pub(crate) fn ev_cible(cockpit: bool, nuit: f32) -> f32 {
    let base = bevy::render::camera::Exposure::EV100_BLENDER;
    // La nuit, l'œil s'adapte aussi un peu (ville, balisage, instruments éclairés).
    base - if cockpit { EV_CABINE } else { 0.0 } - 0.8 * nuit.clamp(0.0, 1.0)
}

/// Adaptation de l'œil : l'exposition suit la vue (cabine ou dehors) et la
/// nuit, en douceur (≈ 1,5 s), comme un œil qui s'habitue.
fn adaptation_oeil(
    time: Res<Time>,
    input: Res<crate::flight::FlightInput>,
    clock: Res<GameClock>,
    mut cams: Query<(Entity, Option<&mut bevy::render::camera::Exposure>), With<ChaseCam>>,
    mut commands: Commands,
) {
    let nuit = crate::atmosphere::nuit(crate::atmosphere::soleil_vrai(clock.hours));
    let cible = ev_cible(input.cockpit_view && !input.satellite_view, nuit);
    let k = 1.0 - (-time.delta_secs() * 2.0).exp();
    for (e, expo) in &mut cams {
        match expo {
            Some(mut x) => {
                let ev = x.ev100 + (cible - x.ev100) * k;
                if (ev - x.ev100).abs() > 1e-4 {
                    x.ev100 = ev;
                }
            }
            None => {
                commands.entity(e).insert(bevy::render::camera::Exposure { ev100: cible });
            }
        }
    }
}

/// Luminance visée de l'horizon (radiance relative) : au-delà, l'exposition baisse.
const EXPO_CIBLE: f32 = 0.6;
/// Éclat du disque solaire en HDR (avant transmission de l'air et exposition) :
/// des centaines de fois le ciel voisin, sans dépasser les flottants 16 bits ;
/// le flou lumineux (bloom) fait l'éblouissement.
const DISQUE_SOLEIL: f32 = 80.0;

/// Couleurs du ciel selon l'heure du jeu : le dôme (shader) reçoit le soleil
/// et le voile ; la brume, le fond et l'ambiance reçoivent les couleurs du
/// même modèle physique (`atmosphere.rs`), calculées en Rust.
#[allow(clippy::too_many_arguments)]
fn update_sky(
    clock: Res<GameClock>,
    time: Res<Time>,
    mut sky: ResMut<SkyColors>,
    mut clear: ResMut<ClearColor>,
    gfx: Res<Graphics>,
    domes: Query<&MeshMaterial3d<crate::atmosphere::CielMat>, With<SkyDome>>,
    mut ciel_mats: ResMut<Assets<crate::atmosphere::CielMat>>,
    mut fogs: Query<&mut DistanceFog>,
    mut dernier: Local<Option<(i32, i32, i32)>>,
    mut expo: Local<Option<f32>>,
    mut hors_soleil: Local<f32>,
    env: Option<Res<crate::ciel_env::CielEnv>>,
    mut images: ResMut<Assets<Image>>,
    cams: Query<&GlobalTransform, With<ChaseCam>>,
) {
    use crate::atmosphere as atmo;
    let soleil = atmo::soleil_vrai(clock.hours);
    let nuit = atmo::nuit(soleil);
    let alt = cams.get_single().map(|c| c.translation().y).unwrap_or(crate::world::field_elev()).max(1.0);
    let voile = gfx.voile.clamp(0.0, 1.0);
    let lum3 = |v: Vec3| v.dot(Vec3::new(0.2126, 0.7152, 0.0722));

    // Brume et ambiance : seulement quand le soleil, le voile ou l'altitude
    // (tranches de 250 m) ont changé.
    let cle = ((soleil.y * 400.0) as i32, (voile * 50.0) as i32, (alt / 250.0) as i32);
    let recalcul = *dernier != Some(cle);
    let resume = recalcul.then(|| (atmo::resume(soleil, alt), atmo::horizon(soleil, alt)));
    if let Some((_, brume)) = &resume {
        // Exposition : comme l'œil, on se règle sur la lumière du ciel LOIN du
        // soleil (le halo du soleil couchant, des dizaines de fois plus
        // lumineux, ne doit pas noircir tout le reste du ciel). L'œil ne
        // compense qu'en partie (racine carrée) : le couchant reste plus sombre
        // que midi, et au crépuscule le ciel reste bleu au lieu de tomber d'un
        // coup dans le noir.
        *expo = Some((EXPO_CIBLE / lum3(brume.base).max(1e-6)).sqrt().clamp(0.25, 30.0));
    }
    let k = expo.unwrap_or(1.0);

    // Dôme : chaque image (quelques nombres), pour les étoiles qui scintillent.
    let b = sky.brume;
    let blanc = sky.blanc.clamp(0.0, 1.0);
    let base = b.base.lerp(crate::meteo::LAITEUX, blanc);
    let lat = crate::region::r().lat0 as f32;
    for m in &domes {
        if let Some(mat) = ciel_mats.get_mut(&m.0) {
            mat.u = atmo::CielUniforme {
                soleil: soleil.extend(atmo::temps_sideral(clock.hours)),
                params: Vec4::new(voile, nuit, time.elapsed_secs(), atmo::ECLAT * k),
                divers: Vec4::new(*hors_soleil, lat.to_radians(), DISQUE_SOLEIL, 0.0),
                brume_base: base.extend(b.exposant),
                brume_lobe: (b.lobe * (1.0 - blanc)).extend(0.0),
            };
        }
    }
    let Some(((z, h, cote), mut brume)) = resume else { return };
    *dernier = Some(cle);
    let (z, h, cote) = (z * k, h * k, cote * k);
    let lin = |v: Vec3| Color::LinearRgba(LinearRgba::new(v.x, v.y, v.z, 1.0));
    // Plancher de nuit (lune, ville) : jamais tout noir.
    let plancher_z = Vec3::new(0.006, 0.009, 0.022);
    let plancher_h = Vec3::new(0.012, 0.014, 0.022);
    let (z, h) = (z.max(plancher_z), h.max(plancher_h));
    brume.base = (brume.base * k).max(plancher_h);
    brume.lobe *= k;
    // Luminance de l'horizon loin du soleil (pour le ciel couvert du shader).
    *hors_soleil = lum3(brume.base);
    *sky = SkyColors { zenith: lin(z), horizon: lin(h), ground_haze: lin(h * 0.85), brume, blanc: sky.blanc };
    // Ciel couvert : le bleu tourne au gris ; sous les nuages le zénith est
    // plus clair que l'horizon (loi de la CIE), le tout plus sombre si la
    // couche est épaisse. Même formule que `ciel.wgsl`.
    if voile > 0.0 {
        let gris = |y: f32| {
            let l = atmo::gris_couvert(*hors_soleil, y, voile);
            Color::LinearRgba(LinearRgba::new(l * 0.95, l * 0.97, l, 1.0))
        };
        sky.zenith = lerp(sky.zenith, gris(1.0), voile);
        sky.horizon = lerp(sky.horizon, gris(0.0), voile);
        sky.ground_haze = lerp(sky.ground_haze, gris(0.0), voile);
        let g = atmo::gris_couvert(*hors_soleil, 0.0, voile);
        sky.brume.base = sky.brume.base.lerp(Vec3::new(0.95, 0.97, 1.0) * g, voile);
        sky.brume.lobe *= 1.0 - voile;
    }

    clear.0 = sky.horizon;
    if let Some(env) = env {
        crate::ciel_env::mettre_a_jour(&mut images, &env, &sky);
    }
    // (Couleur de la brume : `meteo::brume`, qui connaît la lumière du soleil.)
    let _ = (cote, &mut fogs);
}

/// Le dôme suit la caméra (on n'atteint jamais le « bord » du ciel).
fn follow_sky(cams: Query<&Transform, (With<ChaseCam>, Without<SkyDome>)>, mut domes: Query<&mut Transform, With<SkyDome>>) {
    let Ok(cam) = cams.get_single() else { return };
    for mut t in &mut domes {
        t.translation = cam.translation;
    }
}

/// Préréglage d'après son nom (`bas`, `moyen`, `haut`, `ultra`).
pub(crate) fn preset_nomme(nom: &str) -> Preset {
    match nom {
        "bas" => Preset::Bas,
        "moyen" => Preset::Moyen,
        "ultra" => Preset::Ultra,
        _ => Preset::Haut,
    }
}

/// Cadence minimale visée (images/s) : en dessous, le jeu baisse d'un cran.
const CADENCE_MINI: f32 = 25.0;
/// Durée de mesure (s) avant de décider, après une chauffe de 8 s (chargements).
const FENETRE_QUALITE_S: f32 = 10.0;

/// Préréglage à adopter si la cadence moyenne mesurée est trop basse.
pub(crate) fn baisse_qualite(moyenne: f32, preset: Preset) -> Option<Preset> {
    match preset {
        _ if moyenne >= CADENCE_MINI => None,
        Preset::Ultra => Some(Preset::Haut),
        Preset::Haut => Some(Preset::Moyen),
        Preset::Moyen => Some(Preset::Bas),
        Preset::Bas => None,
    }
}

/// Qualité automatique : en vol, si la cadence reste sous 25 i/s pendant 10 s,
/// on baisse d'un cran (Haut → Moyen → Bas) et on le dit au joueur. Un
/// changement fait par le joueur (Options) relance la mesure.
fn qualite_auto(
    time: Res<Time<Real>>,
    mut gfx: ResMut<Graphics>,
    mut annonce: ResMut<crate::carburant::Annonce>,
    mut etat: Local<(f32, f32, u32, Option<Preset>, f32)>,
) {
    if std::env::var("ACADEMIE_PERF").is_ok() || std::env::var("ACADEMIE_QUALITE_FIXE").is_ok() {
        return;
    }
    let (depuis, fenetre, images, vu, pire) = &mut *etat;
    if *vu != Some(gfx.preset) {
        // Nouveau vol ou réglage changé : on repart de zéro (avec chauffe).
        (*depuis, *fenetre, *images, *vu, *pire) = (0.0, 0.0, 0, Some(gfx.preset), 0.0);
    }
    let dt = time.delta_secs();
    *depuis += dt;
    if *depuis < 8.0 {
        return;
    }
    *fenetre += dt;
    *images += 1;
    *pire = pire.max(dt);
    if *fenetre < FENETRE_QUALITE_S {
        return;
    }
    let moyenne = *images as f32 / *fenetre;
    let gel = *pire > 0.5;
    (*fenetre, *images, *pire) = (0.0, 0, 0.0);
    // Une image de plus d'une demi-seconde = chargement (chunks, textures) :
    // la fenêtre ne dit rien de la cadence normale, on l'ignore.
    if gel {
        return;
    }
    if let Some(p) = baisse_qualite(moyenne, gfx.preset) {
        info!("qualité auto : {moyenne:.1} i/s → préréglage {}", p.label());
        gfx.preset = p;
        *vu = Some(p);
        *depuis = 0.0;
        annonce.dire(format!("Graphismes réglés sur {} pour rester fluide (Options pour changer)", p.label()));
    }
}

/// Préréglage par défaut selon la carte graphique : GPU intégré → Bas (mesure
/// sur Radeon intégrée, ville de Brazzaville : Bas ≈ 33 i/s, Moyen ≈ 20,
/// Haut ≈ 18) ; GPU dédié → Haut. Modifiable ensuite dans Options.
fn preset_selon_gpu(info: Option<Res<bevy::render::renderer::RenderAdapterInfo>>, mut gfx: ResMut<Graphics>) {
    // `ACADEMIE_GRAPHISMES=bas|moyen|haut|ultra` : préréglage de départ imposé (essais).
    if let Ok(p) = std::env::var("ACADEMIE_GRAPHISMES") {
        gfx.preset = preset_nomme(&p);
        return;
    }
    let Some(info) = info else { return };
    // Carte dédiée : Ultra d'emblée (la qualité automatique redescend d'un
    // cran si la carte ne suit pas).
    if format!("{:?}", info.device_type) == "DiscreteGpu" {
        gfx.preset = Preset::Ultra;
        info!("GPU dédié ({}) : préréglage graphique Ultra par défaut", info.name);
    }
    if format!("{:?}", info.device_type) == "IntegratedGpu" {
        gfx.preset = Preset::Bas;
        info!("GPU intégré ({}) : préréglage graphique Bas par défaut", info.name);
    }
}

/// Ombres selon le préréglage ET la vue :
/// - **vue cockpit** : une cascade très fine près des yeux (montants, toit,
///   manches projettent leur ombre sur le tableau). En Bas, c'est la SEULE
///   cascade (6 m) : le décor n'y entre pas, le coût reste faible.
/// - **vue extérieure** : ombres du décor en Moyen/Haut, aucune en Bas.
fn ombres_selon_vue(
    gfx: Res<Graphics>,
    cockpit: Query<&Visibility, With<crate::cockpit::CockpitRoot>>,
    mut suns: Query<(&mut DirectionalLight, &mut bevy::pbr::CascadeShadowConfig), With<Sun>>,
    mut carte_ombres: ResMut<bevy::pbr::DirectionalLightShadowMap>,
    mut dernier: Local<Option<(Preset, bool)>>,
) {
    let interieur = cockpit.iter().any(|v| *v != Visibility::Hidden);
    let etat = (gfx.preset, interieur);
    if *dernier == Some(etat) {
        return;
    }
    *dernier = Some(etat);
    let (actives, config) = match (gfx.preset, interieur) {
        (Preset::Bas, false) => (false, None),
        (Preset::Bas, true) => (true, Some((1, 6.0, 6.0))),
        // Ultra, dehors : ombres du décor jusqu'à 3 km (bâti, arbres, relief lointain).
        (Preset::Ultra, false) => (true, Some((4, 40.0, 3_000.0))),
        (_, true) => (true, Some((4, 3.0, 1_500.0))),
        (_, false) => (true, Some((3, 60.0, 1_500.0))),
    };
    // Ultra : carte d'ombres 4096 px (bords nets), sinon 2048.
    let taille = if gfx.preset == Preset::Ultra { 4096 } else { 2048 };
    if carte_ombres.size != taille {
        carte_ombres.size = taille;
    }
    for (mut light, mut cascades) in &mut suns {
        light.shadows_enabled = actives;
        if let Some((n, premier, max)) = config {
            *cascades = CascadeShadowConfigBuilder {
                num_cascades: n,
                minimum_distance: 0.05,
                first_cascade_far_bound: premier,
                maximum_distance: max,
                ..default()
            }
            .build();
        }
    }
}

/// Applique le préréglage graphique (quand il change).
fn apply_graphics(
    gfx: Res<Graphics>,
    mut commands: Commands,
    cams: Query<Entity, With<ChaseCam>>,
    overlays: Query<Entity, With<InstrumentCam>>,
) {
    if !gfx.is_changed() {
        return;
    }
    // Haut : occlusion ambiante (ombres de contact entre bâtiments) + SMAA
    // (le SSAO exige l'anticrénelage hors MSAA).
    let (shadows, msaa, bloom, ssao) = match gfx.preset {
        Preset::Bas => (false, Msaa::Off, false, false),
        Preset::Moyen => (true, Msaa::Sample2, false, false),
        Preset::Haut | Preset::Ultra => (true, Msaa::Off, true, true),
    };
    let ultra = gfx.preset == Preset::Ultra;
    let _ = shadows; // ombres : voir `ombres_selon_vue`
    for cam in &overlays {
        commands.entity(cam).insert(msaa);
    }
    for cam in &cams {
        let mut e = commands.entity(cam);
        e.insert(msaa);
        use bevy::core_pipeline::experimental::taa::TemporalAntiAliasing;
        use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
        if ultra {
            // Anticrénelage temporel : le plus propre en mouvement (lignes
            // fines, câbles, bords de toits), et occlusion de haute qualité.
            e.remove::<bevy::core_pipeline::smaa::Smaa>();
            e.insert((
                TemporalAntiAliasing::default(),
                DepthPrepass,
                MotionVectorPrepass,
                bevy::pbr::ScreenSpaceAmbientOcclusion {
                    quality_level: bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::High,
                    ..default()
                },
            ));
        } else {
            e.remove::<(TemporalAntiAliasing, MotionVectorPrepass)>();
            if ssao {
                e.insert((bevy::pbr::ScreenSpaceAmbientOcclusion::default(), bevy::core_pipeline::smaa::Smaa::default()));
            } else {
                e.remove::<(bevy::pbr::ScreenSpaceAmbientOcclusion, bevy::core_pipeline::smaa::Smaa)>();
            }
        }
        if bloom {
            e.insert(Bloom::NATURAL);
        } else {
            e.remove::<Bloom>();
        }
    }
}

// ---------------------------------------------------------------------------
// Compteur d'images par seconde (F3), en vol.
// ---------------------------------------------------------------------------
fn spawn_fps(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 14.0, ..default() },
        TextColor(Color::srgb(0.6, 1.0, 0.6)),
        Node { position_type: PositionType::Absolute, bottom: Val::Px(8.0), right: Val::Px(12.0), ..default() },
        Visibility::Hidden,
        StateScoped(AppState::Flight),
        FpsText,
    ));
}

fn fps_toggle(keys: Res<ButtonInput<KeyCode>>, mut q: Query<&mut Visibility, With<FpsText>>) {
    if keys.just_pressed(KeyCode::F3) {
        for mut v in &mut q {
            *v = if *v == Visibility::Hidden { Visibility::Visible } else { Visibility::Hidden };
        }
    }
}

fn fps_update(diag: Res<DiagnosticsStore>, gfx: Res<Graphics>, mut q: Query<(&mut Text, &Visibility), With<FpsText>>) {
    for (mut t, v) in &mut q {
        if *v == Visibility::Hidden {
            continue;
        }
        let fps = diag
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())
            .unwrap_or(0.0);
        let ms = diag
            .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
            .and_then(|d| d.smoothed())
            .unwrap_or(0.0);
        t.0 = format!("{fps:.0} i/s · {ms:.1} ms · graphismes {}", gfx.preset.label());
    }
}

/// Outil de mesure : `ACADEMIE_PERF=n` écrit dans la console, toutes les
/// 2 s, les images/seconde moyennes et le pire temps d'image, puis quitte
/// après `n` secondes. Préréglage graphique : `ACADEMIE_GRAPHISMES=bas|moyen|haut`.
#[cfg(test)]
mod tests_qualite {
    use super::*;

    #[test]
    fn oeil_plus_ouvert_en_cabine_et_la_nuit() {
        assert!(ev_cible(true, 0.0) < ev_cible(false, 0.0));
        assert!(ev_cible(false, 1.0) < ev_cible(false, 0.0));
    }

    #[test]
    fn baisse_d_un_cran_sous_25_images() {
        assert_eq!(baisse_qualite(18.0, Preset::Ultra), Some(Preset::Haut));
        assert_eq!(baisse_qualite(18.0, Preset::Haut), Some(Preset::Moyen));
        assert_eq!(Preset::Haut.next(), Preset::Ultra);
        assert_eq!(Preset::Ultra.next(), Preset::Bas);
        assert!(Preset::Ultra.portee() > Preset::Haut.portee());
        assert_eq!(preset_nomme("ultra"), Preset::Ultra);
        assert_eq!(baisse_qualite(22.0, Preset::Moyen), Some(Preset::Bas));
        assert_eq!(baisse_qualite(12.0, Preset::Bas), None);
        assert_eq!(baisse_qualite(40.0, Preset::Haut), None);
    }
}

#[allow(clippy::too_many_arguments)]
fn mesure_perf(
    time: Res<Time<Real>>,
    mut gfx: ResMut<Graphics>,
    mut etat: Local<(f32, u32, f32, f32, bool)>,
    mut exit: EventWriter<AppExit>,
    maillages: Query<(&ViewVisibility, &Mesh3d)>,
    entites: Query<Entity>,
    meshes: Res<Assets<Mesh>>,
    detail: Query<(Entity, &ViewVisibility, &Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>)>,
    noms: Query<&Name>,
    parents: Query<&Parent>,
) {
    let Ok(duree) = std::env::var("ACADEMIE_PERF").map(|v| v.parse::<f32>().unwrap_or(30.0)) else { return };
    let (t_fen, n, pire, total, init) = &mut *etat;
    if !*init {
        *init = true;
        if let Ok(p) = std::env::var("ACADEMIE_GRAPHISMES") {
            gfx.preset = preset_nomme(&p);
        }
    }
    let dt = time.delta_secs();
    *total += dt;
    if *total < 3.0 {
        return; // chauffe : chargements initiaux
    }
    *t_fen += dt;
    *n += 1;
    *pire = pire.max(dt);
    if *t_fen >= 2.0 {
        // Objets dessinés (appels de dessin) et triangles visibles : le GPU
        // intégré sature sur leur nombre, pas sur la résolution.
        let (mut vus, mut tri) = (0usize, 0usize);
        for (v, m) in &maillages {
            if v.get() {
                vus += 1;
                tri += meshes.get(&m.0).map(|m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3).unwrap_or(0);
            }
        }
        if std::env::var("ACADEMIE_PERF_DETAIL").is_ok() {
            // Familles d'objets : nom de l'entité ou de son parent le plus proche.
            let mut par: std::collections::HashMap<String, (usize, usize)> = std::collections::HashMap::new();
            let mut paires = std::collections::HashSet::new();
            for (e, v, m, mat) in &detail {
                if !v.get() {
                    continue;
                }
                paires.insert((m.0.id(), mat.map(|x| x.0.id())));
                let mut nom = None;
                let mut cur = Some(e);
                for _ in 0..6 {
                    let Some(c) = cur else { break };
                    if let Ok(n) = noms.get(c) {
                        nom = Some(n.as_str().chars().take_while(|c| !c.is_ascii_digit()).collect::<String>());
                        break;
                    }
                    cur = parents.get(c).ok().map(|p| p.get());
                }
                let t = meshes.get(&m.0).map(|m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3).unwrap_or(0);
                let k = par.entry(nom.unwrap_or_else(|| "(sans nom)".into())).or_default();
                k.0 += 1;
                k.1 += t;
            }
            let mut v: Vec<_> = par.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1 .1));
            info!("PERF paires maillage+matériau distinctes (≈ appels de dessin) : {}", paires.len());
            for (n, (c, t)) in v.iter().take(15) {
                info!("PERF   {c:5} objets  {:.2} M tri  {n}", *t as f32 / 1e6);
            }
        }
        info!(
            "PERF t={:.0}s  {:.1} i/s  pire {:.1} ms  entités {}  maillages vus {vus}  triangles {:.2} M",
            *total,
            *n as f32 / *t_fen,
            *pire * 1000.0,
            entites.iter().len(),
            tri as f32 / 1e6
        );
        (*t_fen, *n, *pire) = (0.0, 0, 0.0);
    }
    if *total >= duree {
        exit.send(AppExit::Success);
    }
}
