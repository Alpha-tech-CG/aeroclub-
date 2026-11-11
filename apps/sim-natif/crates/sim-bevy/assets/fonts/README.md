# Polices embarquées

| Fichier | Usage | Licence | Source |
| --- | --- | --- | --- |
| `Inter-Regular.ttf` | pages de l'interface (menus, formation, carnet…) | SIL Open Font License 1.1 — voir `Inter-LICENSE.txt` | The Inter Project Authors (github.com/rsms/inter), copie fournie par la crate `cosmic-text` 0.12.1 |
| `FiraMono-Medium.ttf` | police par défaut : HUD de vol (chiffres alignés), étiquettes des instruments | SIL Open Font License 1.1 — voir `FiraMono-LICENSE.txt` | Mozilla Foundation / Telefonica, copie fournie par la crate `cosmic-text` 0.12.1 |

Pourquoi : la police par défaut de Bevy (`FiraMono-subset`) ne contient que
l'ASCII (95 glyphes) — les accents français, `°`, `« »`… s'affichaient en carrés.

La licence OFL 1.1 autorise l'inclusion et la redistribution de ces polices dans
un logiciel, y compris commercial, à condition de joindre la licence et de ne pas
vendre la police seule. Les polices sont intégrées au binaire (`include_bytes!`).
