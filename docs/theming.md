# Theming

How Platen picks its colours, and how to change them with `theme-override.toml`. Lintel's own guide is `lintel/docs/theming.md`; this page is Platen's side of it (WP-PLT-27, decisions PLT-200 to PLT-206).

## The themes

View ▸ Theme and Preferences list the same choices, in this order:

| Choice | Theme | What it looks like |
|---|---|---|
| Follow the system | Afterglow Dark on a dark desktop, Afterglow Light on a light one | Changes live when the desktop does. Until the desktop has said, it is dark |
| Light (warm paper) | `afterglow-light` | Warm paper surfaces, deeper brand colours, purple accent |
| Charcoal (neutral grey) | `afterglow-charcoal` | Neutral grey ground (`#1f1f1f`) with the orange accent |
| Dark (indigo) | `afterglow-dark` | Indigo-black surfaces with the purple accent. What a dark desktop gets |
| Afterglow (near black) | `afterglow` | The darkest, near black with the orange accent |
| Classic (navy and gold) | `afterglow-classic` | The boot palette, opt-in |

The four in the middle are Lintel's ladder (`ThemeId::LADDER`), lightest to darkest. "Follow the system" is the only choice that follows the desktop; a fixed choice ignores it. The choice is kept in `preferences.toml`; `--theme system|light|charcoal|dark|afterglow|classic` overrides it for one run.

An older `preferences.toml` (version 1) named the themes differently: `dark` was Afterglow and `violet` was Afterglow Dark. Platen reads those as `afterglow` and `dark`, so a saved choice keeps its look.

## The override file

An optional file called `theme-override.toml` in Platen's config folder (`~/.config/platen/`, or `PLATEN_CONFIG_DIR`) changes individual colours on top of whichever theme is showing. It is read once, at start. There is no theme editor: black is an override, not a theme.

```toml
# Everything black, and a different accent.
surface.app = "#000000"
accent.accent = "#ff8800"
```

- Each line is a role and a colour. Roles are `group.field` names: the groups are `surface`, `text`, `border`, `accent`, `status`, `syntax`, `chrome` and `editor` (Lintel lists all 88 in `ThemeOverride::roles()`). Tables work as well as dotted names: `[surface]` with `app = "#000000"` is the same thing.
- A colour is a string: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(…)` or `rgba(…)`.
- A `surface`, `text`, `border`, `accent`, `status` or `syntax` role changes the design token behind it, so what is derived from it follows. A `chrome` or `editor` role changes that one slot.
- The override applies over every theme, including the ones chosen later.

### When it is not applied

Nothing is silently dropped. If the file has an unknown role, a colour that cannot be read, a value that is not a string or is not valid TOML, every problem is listed, the window starts with no override at all, and the problems are written to standard error and shown in Preferences under "Colour override".

The resolved theme is also checked for contrast: body, secondary and muted text, links, the accent and the status colours on the surfaces they sit on, the chrome's text and the focus ring (4.5:1 for text, 3:1 for the ring). A pair that falls below its minimum, and is worse than without the override, rejects the whole override on the theme the window starts with: the app starts without it, standard error gets every failing pair, and Preferences shows the first three and how many more. If the override passes at start and a theme chosen later would break it, that theme is drawn without it and Preferences says so.

### Reset

Preferences shows the active theme, whether an override is applied (with how many colours it sets) and, when there is a file, a Reset override button. Reset turns the override off at once and renames `theme-override.toml` to `theme-override.toml.off` in the same folder. Nothing is deleted: rename it back to use it again, or delete the `.off` file to remove the override for good. If the rename fails, Preferences says why and the override is still off for this run.

To remove the override without the app, delete or rename the file and restart.
