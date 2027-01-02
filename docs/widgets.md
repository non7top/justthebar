# Widgets

Widgets show a piece of system state, with a tooltip on hover and an action on a left click. Pick
them in `prybar.json`, in the order they should appear:

```json
"widgets": ["language", "network", "volume", "battery"]
```

An entry is a name, or `{ "name": "battery", "place": "tray" }`. `place` is `bar` (the default: on
the bar itself, in one row above the notification area on a side bar, between the task buttons and
the tray on a top or bottom bar) or `tray` (a small cell in the notification area of the tray bar,
left of the clock). A change applies while the bar runs. An unknown name is skipped and logged as
`widgets: unknown widget`.

| Name | Shows | Click |
|---|---|---|
| `clock` | the clock, in the format of `clock.format`; once placed, the bars no longer show their own at the end (see below) | opens the [calendar](#calendar); right click: the bar menu |
| `start` | the Start button, with the art and size of `start`; once placed, the bars no longer show their own at the start (see below) | opens the Start menu; right click: the Start menu's folders |
| `tasks` | the task list: it takes the room the other rows of its bar leave, rows above it move to the start of the bar. Once it is placed, only the bars it is on have a list, and one of them also lists the windows of monitors without one | the buttons work as before; right click on empty room: the bar menu |
| `tray` | the notification area in a row of its own, as tall as its icons need; placing it moves the icons to that bar | the icons work as before |
| `battery` | a fat battery lying on its side, drawn by the bar as tall as the ink of the Wi-Fi glyph and filled from the left to the level, with the number on it (the percent sign is in the tooltip): green from 50%, yellow from 25%, orange above 15%, red at 15% or less; blue with a bolt while the power cable is connected (charging, or plugged in and full); hidden on a machine without a battery | opens the Windows quick settings |
| `exit-flag` | the flag and country code of the address the internet sees (the address is in the tooltip), looked up at `https://www.cloudflare.com/cdn-cgi/trace` when the widget starts, when the network or VPN changes and every 15 minutes; blinks for 3 seconds when it changed; `?` while unknown | nothing |
| `hardware` | on an ASUS laptop: CPU temperature and fan speed with those of the GPU under them, each beside its chip; the performance mode is named in the tooltip, and while there is no reading a dial stands for it (needle left and green for Silent, up and blue for Balanced, right and red for Turbo, no needle while not known); a value the driver does not give is left out, and without the driver the widget is hidden (see below) | opens a menu of Silent, Balanced and Turbo |
| `language` | the two letter code of the input language of the foreground window, such as `EN` (three letters for a language that has no two letter code) | opens a menu of the installed keyboard layouts; the choice is applied to the window that had the focus |
| `network` | Wi-Fi signal bars, a plug for a cable, a globe when offline | opens the Windows quick settings |
| `media` | what Windows shows on the lock screen as now playing: the cover with the player's icon in its corner (without a cover the icon, else a note) and the title, with the artist under it; the row is gone while nothing plays | plays or pauses, and the cover shows which while the pointer is on it; the mouse wheel turns the player's volume in the Windows mixer; right click: previous, next; middle click on a side bar: the large cover (see below) |
| `ai-usage` | four thin bars: the 5 hour and 7 day limits of Claude Code, then those of agy. The fill is the share of the limit used and the white mark the share of the window gone; past the mark it is red, as the limit would run out before it resets. A reading over 10 minutes old is faded. The figures are in the tooltip | right click to choose the file (see below) |
| `memory` | two thin bars filled with the share of memory (above) and of video memory (below) in use: green, yellow from 70%, red from 90%; the figures are in the tooltip. The video memory is that of the adapter with the most of its own | nothing |
| `vpn` | on the bar a row of its own: a VPN glyph and the name of what has the default route, green when that is a VPN (the profile, else the adapter), grey when it is not (the Wi-Fi name, or `Ethernet`); under it, with `↳` below the glyph, the VPNs that are up without the default route (OpenVPN, WireGuard, Wintun, Tailscale, AnyConnect, Fortinet or a Windows VPN); the tooltip also names the adapter. The profile name is known only for OpenVPN Connect | opens OpenVPN Connect if it is installed, else the VPN page of Windows settings |
| `volume` | three bars drawn by the bar, lit from the left by the level in red, green and orange, or all dim with a red slash when muted or at 0% (the percentage is in the tooltip) | opens the Windows quick settings; the mouse wheel turns the volume up and down |
| `weather` | the condition icon (a moon for the sun at night; it moves, with the panel's hourly icons, while the pointer is on the widget) and the feels-like temperature over the town's name, or a panel on a wide side bar (see below); the tooltip has the place, the condition, temperature, feels-like, wind and today's high and low | right click to choose the place and units; middle click on a side bar: collapse or expand the panel |

`vpn` can also follow [Throne](https://github.com/throneproj/Throne): turn on its remote API (it is
off by default), right click the `vpn` widget and paste the key there. In `prybar.json` it is:

```json
"throne": { "key": "...", "port": 9095 }
```

While Throne has a profile running, the row's first line is that profile when unmatched traffic goes
through it (Tun on and a routing profile whose default outbound is the proxy), else the local
network; the routing profile's VPN endpoints are listed under it. The glyph is blue while Tun is on. A click does nothing. Only the status is read, from `127.0.0.1`.

More widgets can be added as DLLs, see [Plugins](plugins.md).

Planned: CPU.

Drag a widget onto another to move it there; dropped on one in the other place (bar or tray), it
moves to that place. The new order is written to `prybar.json`.

A right click on a widget opens its settings; the window is built from the options the widget
declares (`ai-usage`, `vpn` and `weather`).

## Containers

Taking the `clock`, `start`, `tasks` or `tray` widget off the bars removes that part: it does not
return to its old place, and `prybar.json` lists it in `removed_parts`. Drag it back from the widgets
window.

Rows of 1 to 6 equal cells for the widgets on the bar. When `prybar.json` has any, they replace the
`widgets` entries placed on the bar (those placed in the tray stay):

```json
"containers": [
  { "cells": 1, "items": ["vpn"] },
  { "cells": 5, "items": ["language", "exit-flag", "network", "volume", "battery"] }
]
```

A row with `"bar": 1` is on the second bar of `bars` (counting from 0); without it the row is on the
bar with the notification area. Widgets and new rows can be dragged onto any bar; a widget dropped on the free part of another bar gets a row of its own there.

`null` leaves a cell empty and a name may appear more than once. A widget takes the richest form its
cell holds: icon and text side by side, the text under the icon, or the icon alone. All rows on a
side bar are equally tall, and a widget grows with its cell. While something is dragged the cells are
outlined and the bar previews the drop, with what is being placed highlighted; dropped on another cell the
two swap.

"Edit widgets" in the bar's right click menu opens the widgets window, and the bar is in edit mode
while it is open: a flat list is first turned into rows, widgets and new rows are dragged from the
window onto the bar, a widget dragged off the bar is removed, a row dragged off by an empty cell or out of the window's
row list is removed with its widgets, and clicks do nothing. The window also
changes a row's cell count, moves and removes rows.

The window has one card for each widget and for new rows of 1, 3 and 5 cells: a preview drawn as a
side bar draws the widget, with made-up readings, then its name and what it does. Drag a card onto a
bar. The wheel or the scrollbars scroll the cards and the row list, the title bar moves the window,
and the close button or Alt+F4 closes it; Esc or a right click cancels a drag. With
`appearance.aero` the window is glass like the bar, else dark.

## The clock as a widget

Every bar shows a clock at its end. Once `clock` is in a row (or, without rows, in `widgets`), none
of them does, and the clock is shown only where it was placed; place it once per bar that should
have one. Removing the last one brings the fixed clocks back. A row with the clock is as tall as its
lines need, and in a cell narrower than the text the text is drawn smaller. `"place": "tray"` is
ignored for it.

## The Start button as a widget

`start` works like `clock`: once placed, no bar has its own Start button, and the button is where
the widget was placed. A row with it is as tall as the art, which is never wider than its cell. The
Windows key opens the menu from the widget on the bar of the monitor under the cursor, else from
the first bar that has one. On a top or bottom bar the widget's cell is `start.size` long even when
the bar is too thin for art that large.

## Layout on a side bar

The widgets sit in one row. Each cell is as long as its content: the measured width of the label plus
the icon. Icons and text are scaled together to fill the bar, from 75% to 150%; if the row is too
wide even at 75%, the labels move under the icons, and then only the icons are shown
(the tooltip has the rest). A label is never cut to dots. The row is stretched to the width of the
bar with the content centered in each cell. Only when even the icons do not fit does the row wrap
to a second one.

## How they are built

A widget implements `Widget` in `crates/jtb-app/src/widgets.rs`: a name, `state()` (the glyph or text
and tooltip, or none to hide) and `click()`. What each one shows is plain data in
`crates/jtb-core/src/widget.rs` (tested); reading the system is in `crates/jtb-win/src/system.rs`.
The battery and the volume bars are drawn from shapes on one grid (`crates/jtb-core/src/widgeticon.rs`, tested), the
other symbols are glyphs drawn into a bitmap with GDI (`glyph.rs`, Segoe MDL2 Assets). State is
read once a second, the language every 100 ms, and the bitmap is redrawn only when the state changed.

## The quick settings flyout

A click sends Win+A and the flyout (window class `ControlCenterWindow`, hosted by `ShellHost.exe`)
is placed next to the bar that was clicked. Moving it from outside after it is shown flashes at the
default place and leaves its buttons dead for a while, so the placement happens inside
`ShellHost.exe`:

- `crates/jtb-hook` builds `prybar_hook.dll`. The app copies it to `%TEMP%\prybar-hook-<hash>.dll`,
  installs it as a one-shot `WH_CALLWNDPROC` hook on the flyout's thread and the DLL subclasses the
  window. The subclass rewrites the position in `WM_WINDOWPOSCHANGING`, only x on a side bar.
- A loaded DLL stays in `ShellHost.exe`. Each build has its own message name and subclass id, taken
  from the hash in its file name, and the app switches off the target of an older build first.
- The flyout window is parked at its old place until the first open, so the app moves it once while
  it is hidden.
- A second click while it is open sends no Win+A: the click already dismisses the flyout, and
  Win+A would open it again.
- Without `prybar_hook.dll` next to the exe, or if the hook does not attach, the app moves the window
  from outside after it appears (`flyout.rs`). That works but flashes.

Closing `prybar.exe` clears the target. A physical Win+A is never moved.

## The large cover

On a side bar a middle click on `media` turns its row into a square as wide as the bar's rows, with
the cover filling it and the title and artist on a dark strip over its bottom; lines that do not fit
go round as they do in the row. Another middle click brings the row back. Clicks, the wheel, the
tooltip and the pause mark under the pointer work as before. The rows above and the task list make
room, and a widget sharing the row moves under the square. Without a cover the note stands in the
middle. While widgets are being arranged in containers the normal row is shown.

The choice is saved in `prybar.json` as `"media": { "big_cover": true }`. Top and bottom bars ignore it,
and a middle click does nothing there.

## ASUS hardware

The `hardware` widget talks to the ASUS ACPI driver (`\\.\ATKACPI`, installed with the ASUS
system software) as [G-Helper](https://github.com/seerge/g-helper) does, without administrator
rights. It reads every 2 seconds while the widget is placed. The only thing it writes is the
performance mode picked in its menu: no fan curves, power limits, GPU or battery settings, and
not the Windows power mode.

The driver does not tell which mode is on. The widget shows the one picked in its menu, else
the one in G-Helper's `%APPDATA%\GHelper\config.json`. The pick is forgotten when G-Helper
switches modes, the power cable is plugged or unplugged, or the computer sleeps.

With G-Helper running, a mode picked here does not change what G-Helper shows, and the firmware
replaces G-Helper's custom fan curves and power limits with those of the new mode. G-Helper
puts its own mode and settings back when it next applies them, such as on a power source change
or a mode picked in it.

## AI usage file

The widget reads the file set in `ai_usage.file` once a minute. Each line is

    tool window used resets written

with `tool` `claude` or `agy`, `window` `5h` or `7d`, `used` in percent, and the reset and write
times in seconds since 1970. The status line of each tool gets these figures and writes them; a
writer replaces only the lines of its own tool, at most once a minute.

## Weather

```json
"weather": { "place": "", "units": "celsius", "collapsed": false, "token": "" }
```

`units` is `celsius` (wind in km/h) or `fahrenheit` (wind in mph).

On a side bar, a cell at least 105 px wide at 100% scale shows a panel: the icon with the
feels-like temperature and the town, and under them up to five of the next hours (as many as fit),
each with its time at that place, condition icon and temperature. A long town name is cut short. In a narrower
cell and on a top or bottom bar the widget is the icon beside the temperature, with the town under it.
In the notification area it is the icon alone, and before the first reading the icon and `?`.

In a row with other widgets the cell itself stays as it is, and the panel flies from it like a flag:
a full row of its own towards the task list (above the row when the list is above, below when it is
below), which the task list makes room for. No flag flies while widgets are being arranged in
containers.

The `memory` and `ai-usage` widgets have panels too, shown the same way: each bar with its
figures, and for the limits when they reset or, over pace, when they run out. They start collapsed;
a middle click expands one, saved as `"expanded"` under `memory` or `ai_usage`. Each bar keeps its own: the value is the list of bars (0-based, as in
`bars`) it is on for, or `true` or `false` for all of them. `big_cover` and the weather's
`collapsed` are saved the same way. Flags from one row
stack.

On a side bar a middle click on the widget collapses the panel to the icon, temperature and town, and
another one expands it again. The choice is saved as `"collapsed"` under `weather`, and saving the
widget's settings keeps it. Top and bottom bars have no panel, and a middle click does nothing there.

With `place` empty the widget finds the location from the IP address, with no setting needed. The
`exit-flag` lookup (Cloudflare) tells when the address changes, and [ipinfo.io](https://ipinfo.io/)
turns the address into a city and coordinates; when it gives none, [GeoJS](https://www.geojs.io/) is
asked. The result is the place the internet sees, so a VPN moves it; the tooltip names it and who
said so. A `place` such as `Paris` or `Paris, France` is looked up with Open-Meteo's geocoding and
the weather is read for it. The IP address is still looked up the same way, and when it is more than
100 km from `place` the town's name turns red and the tooltip says where the address is.

`"token"` under `weather` is an ipinfo.io token, sent with the lookup. It may be empty.

The weather is fetched over HTTPS every 15 minutes, and at once when the settings or the exit
address change. After a failure the last reading stays, faded once it is 45 minutes old, and the
fetch is tried again after 15 minutes or when the network changes. Coordinates are sent to two
decimals. The address and the location are not logged.

[Weather data by Open-Meteo.com](https://open-meteo.com/), under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); the values are rounded for display.
Place names for a typed place come from [GeoNames](https://www.geonames.org/). Open-Meteo's free
API is [for non-commercial use only](https://open-meteo.com/en/terms), with fewer than 10,000 calls
a day, so do not use this widget for commercial purposes. GeoJS's
[terms](https://www.geojs.io/tos/) forbid excessive use.

The weather pictures are from [Meteocons](https://meteocons.com) by Bas Milius (MIT, see
`assets/weather/LICENSE`).

## Calendar

A click on the clock opens the calendar next to it; a second click, Escape or a click elsewhere
closes it. It shows today's full date and `clock.months` months (1 to 12, default 3), stacked
vertically. Months that do not fit the height of the screen go into further columns, and the whole
flyout shrinks if that is still too large.

The arrows beside the first month's name and the mouse wheel move one month at a time, and a click on
a month's name goes back to today's month. Today has a blue box, the days of the neighbouring months
are dimmed. Weeks start on the day set in Windows; the names are English, as on the clock.

With `appearance.aero` the flyout is glass like the bar it was opened from, of the kind set in
`appearance.glass`: `clear` is see-through without blur, `system` is blurred where something such as
OpenGlass provides the Windows 7 blur. Without it the flyout is a solid panel in the bar's color.

## Crowded task lists

When the rows of a side bar would be thinner than 22 px, the windows of the largest group turn into
tiles, in lines of equal count stretched across the bar, then those of the next group, until the other rows fit. The group's
header is the first of its tiles; where that costs no line it is two tiles wide and shows the
number of windows. A tile
shows the window's icon, or the first two letters of its title when the group shows one icon. It has
no close button.
