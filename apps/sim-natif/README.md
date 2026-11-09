# sim-natif — moteur de vol natif (prototype)

Version « inspirée de X-Plane / MSFS » du simulateur de l'Académie de Pilotage,
écrite en **Rust**. Le but n'est pas de cloner ces logiciels mais de construire
notre propre moteur, et surtout de **comprendre comment un simulateur fonctionne
réellement**.

> ⚠️ Prototype. Ce n'est pas (encore) un jeu fini : c'est la fondation — un vrai
> modèle de vol 6 degrés de liberté et une fenêtre 3D pour le piloter.

## Structure

```
apps/sim-natif/
├── crates/
│   ├── fdm/        ← LE CŒUR : modèle de vol (physique), zéro rendu, testé
│   └── sim-app/    ← fenêtre 3D + instruments (macroquad), par-dessus fdm
└── Cargo.toml      ← workspace
```

La séparation est volontaire et reproduit celle d'un vrai simulateur : d'un côté
le **moteur de vol** (forces, moments, intégration), de l'autre le **rendu**. On
peut faire évoluer la physique sans toucher au graphisme, et tester la physique
toute seule (`cargo test -p fdm`, instantané, sans ouvrir de fenêtre).

## Ce que fait déjà le modèle (`fdm`)

- Corps rigide **6 degrés de liberté** (3 translations + 3 rotations).
- Aérodynamique par **dérivées de stabilité** (portance, traînée, force latérale,
  moments de roulis/tangage/lacet) — les mêmes grandeurs qu'un vrai FDM.
- **Décrochage** modélisé (la portance s'effondre au-delà de l'incidence critique).
- **Atmosphère ISA** (la densité de l'air baisse avec l'altitude).
- Hélice : poussée qui chute avec la vitesse.
- Avion par défaut : **Cessna 172** (valeurs approchées).

## Lancer

```bash
cd apps/sim-natif
cargo test -p fdm     # vérifie la physique (rapide)
cargo run -p sim-app  # ouvre la fenêtre 3D (1re compilation plus longue)
```

## Commandes (clavier)

| Action | Touches |
| --- | --- |
| Tangage (piquer / cabrer) | ↑ / ↓ |
| Roulis (gauche / droite) | ← / → |
| Lacet (palonnier) | A / D |
| Gaz (plus / moins) | W / S |
| Pause | Espace |
| Réinitialiser | R |
| Quitter | Échap |

*(Positions type QWERTY ; le mappage est trivial à changer dans `sim-app/src/main.rs`.)*

## Feuille de route (prochaines étapes)

1. **Fidélité physique** : train d'atterrissage + effet de sol + roulage, volets,
   vent/turbulence, compte-tours moteur réaliste, meilleure courbe d'hélice.
2. **Rendu** : vrai modèle 3D d'avion, cockpit, terrain avec relief (tuiles),
   horizon artificiel et instruments dessinés.
3. **Moteur « sérieux »** : migrer `sim-app` vers **Bevy** (ECS, wgpu) pour viser
   un vrai moteur de jeu, en gardant `fdm` intact.
4. **Pont avec la plateforme** : rejouer la télémétrie `fdm` dans l'Académie
   (débriefing IA), ou utiliser `fdm` comme modèle de repli du navigateur.

## Pourquoi Rust + ce découpage ?

- `fdm` ne dépend que de l'algèbre vectorielle (`glam`) : rapide à compiler,
  facile à tester, réutilisable (y compris compilable en WebAssembly plus tard).
- Rust donne les performances d'un moteur natif sans les pièges mémoire du C++.
- macroquad d'abord (léger, compile vite) pour avoir une image qui vole
  rapidement ; Bevy ensuite pour l'ambition « vrai jeu ».
