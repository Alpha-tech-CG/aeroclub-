//! Bascule de région sans à-coup : l'image du sol de la ville suivante (~60 Mo
//! avec ses mipmaps) part vers la carte graphique par petits morceaux PENDANT
//! l'approche ; la bascule n'a plus qu'à l'utiliser. Le reste (maillages,
//! textures) est limité à un débit par image.

use std::collections::HashMap;
use std::sync::Mutex;

use bevy::prelude::*;
use bevy::render::render_asset::{RenderAssetBytesPerFrame, RenderAssetUsages, RenderAssets};
use bevy::render::render_resource::{
    Extent3d, ImageCopyTexture, ImageDataLayout, Origin3d, Texture, TextureAspect, TextureDimension, TextureFormat, TextureViewDescriptor,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSet};
use bevy::image::ImageSampler;

/// Octets envoyés par image pour le sol en préparation.
const PAR_IMAGE: usize = 6 * 1024 * 1024;
/// Débit maximal des autres envois (maillages, textures) par image.
const DEBIT_ASSETS: usize = 14 * 1024 * 1024;

struct Envoi {
    id: AssetId<Image>,
    image: Image,
}

static A_ENVOYER: Mutex<Vec<Envoi>> = Mutex::new(Vec::new());
static TERMINES: Mutex<Vec<AssetId<Image>>> = Mutex::new(Vec::new());

/// Sols de région préparés sur la carte graphique, ou en cours.
#[derive(Resource, Default)]
pub(crate) struct SolsGpu(HashMap<String, Option<(Handle<Image>, Color, bool)>>);

impl SolsGpu {
    /// Le sol de `id` est-il prêt (ou la région n'en a-t-elle pas) ?
    pub(crate) fn pret(&self, id: &str) -> bool {
        matches!(self.0.get(id), Some(None) | Some(Some((_, _, true))))
    }

    /// Sol prêt de `id`, sans le prendre (villes voisines).
    pub(crate) fn voir(&self, id: &str) -> Option<(Handle<Image>, Color)> {
        match self.0.get(id) {
            Some(Some((h, c, true))) => Some((h.clone(), *c)),
            _ => None,
        }
    }

    /// Prend le sol prêt de `id` ; None s'il n'est pas prêt.
    pub(crate) fn prendre(&mut self, id: &str) -> Option<Option<(Handle<Image>, Color)>> {
        if !self.pret(id) {
            return None;
        }
        self.0.remove(id).map(|s| s.map(|(h, c, _)| (h, c)))
    }

    /// Après une bascule : oublie les sols des villes lointaines (mémoire), garde
    /// ceux des villes voisines, déjà prêts pour la suite du vol.
    pub(crate) fn vider(&mut self) {
        let a = crate::region::r();
        self.0.retain(|id, _| {
            crate::region::entetes()
                .iter()
                .find(|h| h.id == *id)
                .is_some_and(|h| crate::transition::distance_km((h.lat0, h.lon0), (a.lat0, a.lon0)) < 130.0)
        });
    }
}

pub(crate) struct SolEnvoiPlugin;

impl Plugin for SolEnvoiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SolsGpu>()
            .init_resource::<FileScenes>()
            .add_systems(Update, (lancer, limiter_debit))
            .add_systems(SpawnScene, (etaler_scenes, apply_deferred).chain().before(bevy::scene::scene_spawner));
        if let Some(rendu) = app.get_sub_app_mut(RenderApp) {
            rendu.add_systems(Render, envoyer.in_set(RenderSet::PrepareResources));
        }
    }
}

/// Débit limité à partir de la première bascule seulement : au lancement, le
/// moteur exige que ses propres maillages (brouillard volumétrique) soient prêts
/// dès la première image.
fn limiter_debit(generation: Res<crate::monde::Generation>, mut debit: ResMut<RenderAssetBytesPerFrame>, mut fait: Local<bool>, mut images: Local<u32>) {
    *images += 1;
    if !*fait && (generation.0 > 0 || *images > 120) {
        *fait = true;
        *debit = RenderAssetBytesPerFrame::new(DEBIT_ASSETS);
    }
}

/// Scènes du décor en attente d'instanciation.
#[derive(Resource, Default)]
struct FileScenes(std::collections::VecDeque<(Entity, Handle<Scene>)>);

/// Scène déjà passée par la file.
#[derive(Component)]
struct SceneLibre;

/// Scènes du décor instanciées par image (les créer toutes d'un coup gelait
/// l'image ~330 ms à chaque bascule).
const SCENES_PAR_IMAGE: usize = 2;

fn etaler_scenes(
    mut commands: Commands,
    generation: Res<crate::monde::Generation>,
    mut file: ResMut<FileScenes>,
    nouvelles: Query<(Entity, &SceneRoot), (Added<SceneRoot>, Without<SceneLibre>)>,
    parents: Query<&Parent>,
    regionales: Query<(), With<crate::monde::Regional>>,
    mut vue: Local<crate::monde::Generation>,
    mut images: Local<u32>,
) {
    *images += 1;
    if *vue != *generation {
        *vue = *generation;
        file.0.clear();
    }
    // (au lancement, le décor de départ arrive d'un bloc, écran de chargement)
    if generation.0 == 0 && *images < 120 {
        return;
    }
    for (e, s) in &nouvelles {
        // Seulement le décor : jamais l'avion ni le cockpit.
        if regionales.contains(e) || parents.iter_ancestors(e).any(|a| regionales.contains(a)) {
            file.0.push_back((e, s.0.clone()));
            commands.entity(e).remove::<SceneRoot>();
        }
    }
    let mut poses = 0;
    while poses < SCENES_PAR_IMAGE {
        let Some((e, h)) = file.0.pop_front() else { break };
        if let Some(mut ec) = commands.get_entity(e) {
            ec.insert((SceneRoot(h), SceneLibre));
            poses += 1;
        }
    }
}

/// Image minuscule : réserve l'identifiant, remplacé côté rendu une fois l'envoi fini.
fn provisoire() -> Image {
    Image::new(
        Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![90, 110, 60, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn lancer(mut images: ResMut<Assets<Image>>, mut sols: ResMut<SolsGpu>) {
    for (id, sol) in crate::decor::prendre_sols_decodes() {
        match sol {
            Some((image, couleur)) => {
                let h = images.add(provisoire());
                A_ENVOYER.lock().unwrap_or_else(|e| e.into_inner()).push(Envoi { id: h.id(), image });
                sols.0.insert(id, Some((h, couleur, false)));
            }
            None => {
                sols.0.insert(id, None);
            }
        }
    }
    let finis: Vec<_> = TERMINES.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
    for f in finis {
        for s in sols.0.values_mut().flatten() {
            if s.0.id() == f {
                s.2 = true;
            }
        }
    }
}

struct EnCours {
    id: AssetId<Image>,
    image: Image,
    texture: Texture,
    niveau: u32,
    decalage: usize,
    ligne: u32,
}

fn envoyer(device: Res<RenderDevice>, queue: Res<RenderQueue>, mut gpu: ResMut<RenderAssets<GpuImage>>, mut cours: Local<Option<EnCours>>) {
    if cours.is_none() {
        let suivant = {
            let mut l = A_ENVOYER.lock().unwrap_or_else(|e| e.into_inner());
            (!l.is_empty()).then(|| l.remove(0))
        };
        if let Some(Envoi { id, image }) = suivant {
            let texture = device.create_texture(&image.texture_descriptor);
            *cours = Some(EnCours { id, image, texture, niveau: 0, decalage: 0, ligne: 0 });
        }
    }
    let Some(c) = cours.as_mut() else { return };
    // Le provisoire doit être en place : sinon il écraserait le résultat.
    if gpu.get(c.id).is_none() {
        return;
    }
    let (w0, h0) = (c.image.width(), c.image.height());
    let niveaux = c.image.texture_descriptor.mip_level_count;
    let mut budget = PAR_IMAGE;
    while c.niveau < niveaux && budget > 0 {
        let (w, h) = ((w0 >> c.niveau).max(1), (h0 >> c.niveau).max(1));
        let par_ligne = w as usize * 4;
        let lignes = ((budget / par_ligne).max(1) as u32).min(h - c.ligne);
        let n = lignes as usize * par_ligne;
        queue.write_texture(
            ImageCopyTexture { texture: &c.texture, mip_level: c.niveau, origin: Origin3d { x: 0, y: c.ligne, z: 0 }, aspect: TextureAspect::All },
            &c.image.data[c.decalage..c.decalage + n],
            ImageDataLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
            Extent3d { width: w, height: lignes, depth_or_array_layers: 1 },
        );
        c.decalage += n;
        c.ligne += lignes;
        budget = budget.saturating_sub(n);
        if c.ligne >= h {
            c.niveau += 1;
            c.ligne = 0;
        }
    }
    if c.niveau < niveaux {
        return;
    }
    let Some(c) = cours.take() else { return };
    let sampler = match &c.image.sampler {
        ImageSampler::Descriptor(d) => device.create_sampler(&d.as_wgpu()),
        ImageSampler::Default => device.create_sampler(&Default::default()),
    };
    let texture_view = c.texture.create_view(&TextureViewDescriptor::default());
    gpu.insert(
        c.id,
        GpuImage {
            texture_view,
            texture_format: c.image.texture_descriptor.format,
            sampler,
            size: c.image.size(),
            mip_level_count: niveaux,
            texture: c.texture,
        },
    );
    TERMINES.lock().unwrap_or_else(|e| e.into_inner()).push(c.id);
}
