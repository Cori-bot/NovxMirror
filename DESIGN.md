---
name: NOVX Mirror
description: Récepteur AirPlay de bureau. Outil calme, rangées et un seul accent.
colors:
  bg: "#14161b"
  fg: "#e7e9ee"
  muted: "#a7b0be"
  surface: "#1b1e25"
  surface-2: "#242830"
  border: "rgba(231, 233, 238, 0.1)"
  border-strong: "rgba(231, 233, 238, 0.18)"
  accent: "#1e40af"
  accent-text: "#b9cff5"
  accent-fg: "#ffffff"
  success: "#3d9a6a"
  warning: "#c48a2a"
  danger: "#d15b5b"
typography:
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, SF Pro Text, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.45
  title:
    fontFamily: "Segoe UI Variable Text, Segoe UI, SF Pro Text, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.02em"
  label:
    fontFamily: "Segoe UI Variable Text, Segoe UI, SF Pro Text, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
  hint:
    fontFamily: "Segoe UI Variable Text, Segoe UI, SF Pro Text, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.4
rounded:
  sm: "4px"
  md: "6px"
  lg: "8px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "28px"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.accent-fg}"
    rounded: "{rounded.md}"
    padding: "6px 10px"
  button-quiet:
    backgroundColor: "transparent"
    textColor: "{colors.fg}"
    rounded: "{rounded.md}"
    padding: "6px 10px"
  select-trigger:
    backgroundColor: "{colors.bg}"
    textColor: "{colors.fg}"
    rounded: "{rounded.md}"
    padding: "4px 8px 4px 10px"
    height: "32px"
  menu:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.fg}"
    rounded: "{rounded.md}"
    padding: "4px"
---

## Overview

NOVX Mirror est un outil de bureau pour recevoir la recopie AirPlay. L’interface est une liste à parcourir, pas une page marketing. Le thème sombre est le défaut. Clair et Minuit reprennent la même structure avec d’autres neutres. L’accent est le bleu profond du logo (`#1e40af`), utilisé pour l’action principale, la sélection et le focus.

## Colors

Neutres froids, une seule teinte d’accent. Le succès, l’avertissement et le danger ne servent qu’aux états.

| Rôle | Sombre | Minuit | Clair |
| --- | --- | --- | --- |
| Fond | `#14161b` | `#0e1014` | `#f4f5f7` |
| Surface | `#1b1e25` | `#16181d` | `#ffffff` |
| Surface 2 | `#242830` | `#1e2128` | `#e8eaee` |
| Texte | `#e7e9ee` | `#e4e7ee` | `#1a1d24` |
| Secondaire | `#a7b0be` | `#9aa3b2` | `#5c6573` |
| Accent (remplissage) | `#1e40af` | `#1e40af` | `#1e40af` |
| Accent (texte) | `#b9cff5` | `#c5d7f6` | `#1e40af` |

## Typography

Une seule famille système : Segoe UI Variable, puis Segoe UI, SF Pro Text. Trois tailles utiles : 20px pour le statut, 13px pour le texte et les contrôles, 12px pour les précisions. Deux graisses : 400 et 600. La chasse monospace est réservée aux journaux, aux durées et aux décalages en millisecondes.

## Layout

Fenêtre de contrôle avec barre de titre, contenu, pied de page. Le contenu tient dans une colonne de 680px (880px pour les journaux), alignée au centre. Les réglages sont des sections titrées, puis des rangées : libellé et précision à gauche, contrôle à droite. Sous 640px de large, la rangée passe sur une colonne. Pas de grille de cartes.

## Elevation & Depth

Presque plat. Le menu et le dialogue ont une ombre portée douce, décalée vers le bas. Le fond du dialogue est un voile sombre opaque, sans flou. Le focus est un contour de 2px dans la couleur d’accent texte.

## Shapes

Rayons courts : 4px pour les onglets, 6px pour les champs et les boutons, 8px pour le dialogue. Les interrupteurs sont des pilules. Pas de pastilles décoratives, pas de dégradé, pas de verre.

## Components

- **Onglets** : texte, l’onglet actif a un fond `surface` et une graisse 600. Les flèches changent d’onglet.
- **Bouton principal** : fond accent, texte blanc. Réservé à l’action qui démarre le récepteur.
- **Bouton calme** : bordure fine, fond transparent. Les actions de session et les commandes secondaires.
- **Press** : `transform` et `opacity` seulement, 160ms, `cubic-bezier(0.23, 1, 0.32, 1)`, échelle 0.97. Le survol coloré n’existe qu’avec une souris fine.
- **Menu** : liste portée sous le déclencheur, origine sur ce déclencheur. Ouverture 250ms depuis l’échelle 0.97, fermeture 150ms vers 0.99. Un seul menu ouvert. Échap, flèches, Entrée, clic à l’extérieur.
- **Interrupteur** : le curseur se déplace en 160ms. Le mouvement disparaît si l’utilisateur demande moins d’animation.
- **Journal** : une ligne par événement, heure, niveau, texte. Le filtre et la recherche restent au-dessus de la liste.

## Do's and Don'ts

- Garder les libellés factuels déjà traduits. Raccourcir le chrome, ne pas ajouter de promesse.
- Mettre le contrôle à côté de son libellé. Ne pas recommencer une carte avec une icône par bloc.
- N’utiliser l’accent que pour l’action principale, la valeur choisie et le focus.
- Ne pas utiliser de `<select>` natif : le menu doit rester dans la fenêtre.
- Ne pas animer le déplacement au clavier dans une liste. Ne pas utiliser `transition: all`.
- Ne pas poser de dégradé, de flou décoratif, ni d’ombre dure décalée sans flou.
