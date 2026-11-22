# Polices embarquées

| Fichier | Usage | Licence | Source |
| --- | --- | --- | --- |
| `Inter-Regular.ttf` | pages de l'interface (menus, formation, carnet…) | SIL Open Font License 1.1 — voir `Inter-LICENSE.txt` | The Inter Project Authors (github.com/rsms/inter), copie fournie par la crate `cosmic-text` 0.12.1 |
| `Inter-SemiBold.ttf` | tableau de bord (titres, valeurs) — sous-ensemble latin | SIL Open Font License 1.1 — voir `Inter-LICENSE.txt` | Fontsource `inter-latin-600` (woff2 converti en TTF par fontTools) |
| `JetBrainsMono-Regular.ttf` | tableau de bord (« niveau », codes de module) — sous-ensemble latin | SIL Open Font License 1.1 — voir `JetBrainsMono-LICENSE.txt` | JetBrains, Fontsource `jetbrains-mono-latin-400` (woff2 converti) |
| `FiraMono-Medium.ttf` | police par défaut : HUD de vol (chiffres alignés), étiquettes des instruments | SIL Open Font License 1.1 — voir `FiraMono-LICENSE.txt` | Mozilla Foundation / Telefonica, copie fournie par la crate `cosmic-text` 0.12.1 |

Pourquoi : la police par défaut de Bevy (`FiraMono-subset`) ne contient que
l'ASCII (95 glyphes) — les accents français, `°`, `« »`… s'affichaient en carrés.

La licence OFL 1.1 autorise l'inclusion et la redistribution de ces polices dans
un logiciel, y compris commercial, à condition de joindre la licence et de ne pas
vendre la police seule. Les polices sont intégrées au binaire (`include_bytes!`).
