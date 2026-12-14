# Changesets

Write one English file per user-visible change.

```md
---
default: minor
---

Tabs can be reordered by dragging

```

A change that only Linux users see starts with `Linux: `, so
Windows users can pass over it in What's new.

`default` is `patch` (fix), `minor` (feature) or `major` (breaking). Create one with
`cargo xtask change minor "..."`. Check pending changes with `cargo xtask status`. Run `cargo xtask version` to update `CHANGELOG.md` and consume the pending changesets.

## Highlights

Up to four changes of a feature release are its highlights: cards at the top of What's new, the
first one large and the others under it. `highlight` is the card's place (1 to 4), `media` the
name of its picture, and each language starts with the card's title as a `# Title` line (the
changelog lists the text alone, as usual). Keep the text to a sentence or two, as it is drawn on
the picture; details go in a changeset of their own:

```md
---
default: minor
highlight: 1
media: top-layout
---

# Top layouts
Choose how the top of the window looks: Arke's own, like File Explorer, or compact (#388)

```

The picture is two files in `.changeset/media/`, `top-layout.webp` for the light theme and
`top-layout-dark.webp` for the dark, each at most 500 KB. It is the whole card's background, drawn
at 1.5x: 1426 x 630 for the first card, 702 x 668 for the second, 700 x 322 for the third and
fourth. The card's text goes on the left 34% of the first and 41% of the third and fourth, so leave
that calm, and on a plate along the bottom of the second. In a small window the left side is cut
off and the text goes under the picture. `media` is optional. `cargo xtask change minor "..." --highlight 1 --media top-layout` writes the front
matter; `cargo xtask status` checks the titles, the pictures and that there are at most four,
and `cargo xtask version` adds a `### Highlights` section to the version in the changelogs and
moves the pictures into `crates/app/assets/whats_new/` in place of the last ones. A version
without highlights keeps them: someone who updates past the feature release to a fix release
still gets its cards.
