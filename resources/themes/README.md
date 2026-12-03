# Bundled theme sources

The eight imported Windows Terminal palettes are from
[iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes),
revision `b84cd1e68c9033d967fccd9febbac3072d127b7b`, directory
`windowsterminal/`. Their original MIT license notices are retained here:

- Catppuccin Mocha and Latte: `catppuccin-LICENSE` (catppuccin/palette).
- GitHub Dark Default and Light Default: `github-LICENSE` (primer/github-vscode-theme).
- Nord: `nord-LICENSE` (nordtheme/iterm2).
- Rose Pine, Dawn and Moon: `rose-pine-LICENSE` (rose-pine/build).

Run `python3 scripts/generate-themes.py` after changing fixtures. The application
uses generated Rust constants and does not load these JSON files at runtime.

## Gentle: a Gentleman-Cute adaptation

`Gentle.json` is Ivy's explicit semantic-to-ANSI adaptation of **Gentleman-Cute**
from `gentle-shell`, not an official upstream terminal palette. It is the dark
`gentle` catalog entry and needs no enabled Gentle integration.

### Pinned source and license

The unmodified source is `Gentleman-Cute.source.json` (upstream path
`themes/Gentleman-Cute.json`). Both it and `gentle-shell-LICENSE` come from commit
`31e6202291c755472c5ce37c80128d85d3cddbf9`. The MIT notice is retained verbatim.
`Gentle.provenance.json` records upstream paths, bundled names, commit, Git blobs
and SHA-256 digests; source-fidelity tests pin the digests independently.

| Upstream path | Git blob | SHA-256 |
|---|---|---|
| `themes/Gentleman-Cute.json` | `b1bf705e210e813dc8a7973ff2df0aeff3611421` | `2f5da2b8fa21abf99dd0774e35c8369af4e57cca7bb2a3016870f756322d97a2` |
| `LICENSE` | `b0a8e9b81083294360c69b4ec45d3d39a2b28197` | `0457f5bcec3b3b211605dfb5d1a49042fd638f3686a410fe099c24a25af13c48` |

### Mapping

All nineteen supplied values reuse source `vars` exactly; no RGB colors are
invented or brightened. The source defines semantic roles, not sixteen ANSI
slots. Repeated bright colors deliberately preserve the source where it has no
brighter counterpart. The tests tie these slots to the unmodified source.

| Ivy slot or surface | Source variable | RGB | Reason |
|---|---|---|---|
| 0 black | `bgPanel` | `#100A0F` | Near-black supporting surface, distinct from the console background |
| 1 / 9 red / bright red | `error` | `#FF718F` | Source error and removed-diff ink |
| 2 / 10 green / bright green | `mint` | `#B4E7C7` | Source success and added-diff ink |
| 3 / 11 yellow / bright yellow | `warning` | `#F2B86D` | Source warning ink, also its peach numeric highlight |
| 4 blue | `powderBlue` | `#A9C7EE` | Cool function/information ink; Ivy's unread-done blue stays separate from green focus |
| 5 purple (ANSI magenta) | `accent` | `#F095C8` | The source's defining pink accent |
| 6 / 14 cyan / bright cyan | `sky` | `#C4DAF6` | Closest source cool highlight; it is pale blue, not a claimed upstream cyan |
| 7 white | `pearl` | `#D2CBD0` | Softer neutral below the main text |
| 8 bright black | `dim` | `#76616B` | Muted neutral rather than a second black surface |
| 12 bright blue | `sky` | `#C4DAF6` | Lighter cool highlight than powder blue |
| 13 bright purple (ANSI magenta) | `activePink` | `#FFB1DD` | Source active-border and maximum-thinking highlight |
| 15 bright white / foreground | `text` | `#F6EFF3` | Source primary text |
| background | `bg` | `#060407` | Source page background |
| cursor | `activePink` | `#FFB1DD` | Active highlight reused for the cursor; upstream defines no cursor role |

The source background `#060407` is near black: even absolute black reaches only
1.02818:1 against it, below Ivy's 1.03:1 surface-separation threshold. The existing
D94 fallback therefore leaves inactive tabs on chrome (`#050305`), rather than
lightening tabs above the active console or changing the source palette. This is
a surface-separation limit, not a relaxation of any text-readability floor.

The remaining three application surfaces use the existing catalog rules (D65,
D94), not the source's pink border: divider is a 25% foreground mix over the
background, panel a 5% mix, and focus uses ANSI green at the existing 3:1 mark
floor. UI text keeps the existing 4.5:1 readability rules. Explicit per-slot
configuration overrides still win in either line order (D59). Source panel and
border roles are not presented as exact Ivy surface colors.
