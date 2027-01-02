# Themes

`appearance.theme` in `prybar.json` picks how the task buttons look:

- `glossy`: lit from above with a bevel, the default
- `flat`: no depth, a little further apart, as the first versions looked
- `win7`: clear Windows 7 glass tiles, spaced like `flat`, made for `appearance.aero`
- any other name: the file `themes/<name>.css` next to `prybar.json`

```json
{ "appearance": { "theme": "win7" } }
```

In the settings window, `appearance.theme` opens a menu of these. Without `theme`, `appearance.buttons` (`raised` or `flat`) picks between glossy and flat.

## Theme files

A theme file is a small subset of CSS. [themes/win7.css](../themes/win7.css) is the source of the
built-in `win7` theme and a file to start from. A file is read again when it changes. One with an
error is not applied, and `prybar.log` names the line. What a file leaves out looks as
`appearance.buttons` says.

## Selectors

- `bar`: the bar itself
- `button`: every task button and widget face
- `button.active`: the focused window
- `button:hover` and `button.active:hover`: under the pointer (widgets take `button:hover`)
- `button.flashing`: a window that asks for attention, hovered or not; also takes `animation`
- `button.group`: a group title; takes `animation` (fallback for attention effects) and `inner-border`, drawn over the face. Without this
  rule the line is yellow, and `none` removes it

Several can share a rule, separated by commas. A later selector in this list overrides an earlier
one, property by property.

## Properties

`bar` takes only the first of these, `button.group` only `inner-border` and `animation`, the other button selectors all but the first:

| Property | Value | Sets |
| --- | --- | --- |
| `background` | color | the bar, instead of `appearance.bar_color` |
| `background` | color or linear-gradient | the face of the button |
| `color` | color | the title |
| `border-radius` | length in px | the corners |
| `border` | Npx solid color, or none | the line around the button |
| `inner-border` | Npx solid color, or none | the line just inside it |
| `glow` | icon-color, color, or none | the light under the pointer |
| `animation` | an effect's name, or none | the effect on items requiring attention |

`inner-border` and `glow` are not CSS. Setting `background`, `border` or `inner-border` replaces
the built-in bevel, so set all three for a complete look.

## Values

- Colors: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `transparent`. No color names.
- `linear-gradient()`: top to bottom only, 2 to 8 stops, positions in percent.
- Lengths: `px` at 100% display scale, up to 100.

Widgets keep their own text colors. Not supported: other selectors, menus, the calendar, layout properties such as
`margin` or `padding`.
