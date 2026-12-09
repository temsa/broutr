# broutr brand guide

![The broutr wordmark and cow icon at 16, 24, 32, and 48 px on light and dark backgrounds](brand-preview.png)

**broutr** blends *browser* and *router*, with a nod to the French word
*brouteur* ("grazer"). The cow is the grazer; the browser frame shows what
broutr routes. The name is playful, but the product is a desktop utility:
**Your links, the right profile.**

## Artwork

| Asset | Use |
| --- | --- |
| [Icon SVG](../assets/broutr.svg) | Source artwork for the cow in a browser tab. Use it for the launcher, favicon, or avatar. |
| [512 px PNG](../assets/broutr-512.png) | Transparent export for services that require a raster icon. |
| [Horizontal lockup](../assets/broutr-lockup.svg) | Cow icon and custom wordmark for the README, website, and announcements. No installed font is needed. |

- Write **broutr** in lowercase. Use the icon alone at **16–48 px** and the
  horizontal lockup at **240 px** wide or more.
- Keep at least one eighth of the icon's width clear when placing other
  elements nearby. Keep the muzzle and horns visible; do not stretch the tile.
- Give an interactive icon an accessible label such as "broutr — choose a
  browser profile". Do not rely on color alone to convey an important state.

## Palette

| Color | Hex | Use |
| --- | --- | --- |
| Pine | `#10241C` | Icon tile and primary text on light backgrounds. |
| Paper | `#F5F8EA` | Light backgrounds, the cow's face, and text on Pine. |
| Sprout | `#C7FA68` | Muzzle, horns, and accents against Pine. |
| Sage | `#6F907F` | Browser divider and decorative details. |
| Mist | `#CCD8C2` | Decorative borders on Paper. |

Pine on Paper has **15.1:1** contrast; Pine on Sprout has **13.4:1**. The Linux
chooser respects the system theme rather than enforcing the brand colors.
Use system typefaces and plain verbs such as "Open" and "Cancel".

## Regenerate exports

Edit `assets/broutr.svg`, then run `python3 scripts/render-brand.py` from the
checkout (requires `rsvg-convert`). This updates the lockup, PNG, and preview
from the same source artwork. These tools are not needed to install broutr.
The artwork is covered by the [MIT License](../LICENSE).
