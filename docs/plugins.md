# Plugins

A plugin is a 64-bit DLL that adds a bar widget. Put it in a `plugins` folder beside `prybar.exe`
and name it as a widget, without `.dll`:

```json
"widgets": ["plugin:uptime", "volume"]
```

It works in `containers` too, and the widgets window has a card for every DLL in the folder. The
file name may hold letters, digits, `-` and `_`.

A plugin runs inside the bar with all of your rights, so only put DLLs you trust there. One that
crashes takes the bar with it, and the Explorer taskbar may stay hidden until the next start or
`prybar.exe --restore-explorer`.

A DLL is loaded when `prybar.json` names it or the widgets window is opened, and stays loaded until
the bar quits, so quit the bar to replace it. Load failures are logged to `prybar.log` as `plugins:`.

## The ABI

[`include/prybar_plugin.h`](../include/prybar_plugin.h) is the whole of it. A DLL exports
`prybar_plugin`, which returns a `PrybarPlugin`: a title, a description and the functions `create`,
`state`, `click`, `middle_click`, `right_click`, `wheel`, `hover` and `destroy`. Only `state` is required. It
fills a glyph, a label, a second line, a tooltip and a color. A right click on a plugin without
`right_click` opens the same window as on any widget without settings.

All calls come on the bar's UI thread. Slow work belongs on a thread of the plugin's own, with
`state` returning the last result. An instance is made for each placed widget, and again when the
widgets are rearranged or the config changes, so keep what must last outside the instance.

A change that breaks existing DLLs raises `PRYBAR_ABI_VERSION`; the bar refuses a plugin of another
version. A plugin cannot yet have settings or a picture.

## Example

[`examples/plugin/uptime.c`](../examples/plugin/uptime.c), built with mingw-w64:

```sh
x86_64-w64-mingw32-gcc -shared -O2 -Iinclude -o uptime.dll examples/plugin/uptime.c
```

## Effects

An effect changes how a button looks from moment to moment: its size, the opacity of its face and
title, the light on it and a glow around it. It draws nothing itself. `ripple` and `breathing`
are built in; a DLL in the `effects` folder beside the exe that exports `prybar_effect` adds one
under its name. `include/prybar_plugin.h` declares the ABI.

Effects run on taskbar items requiring attention (or on folded group headers representing them). Choose one by right-clicking a task button or group title (`Attention effect`), or in a theme with `button.flashing { animation: ripple; }` or `button.group { animation: breathing; }`. The ripple of the bar appearing and of a group folding is not replaceable.

The folder is read once, the first time it is needed, so restart PryBar after adding a DLL.
