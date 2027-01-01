/* The C ABI of PryBar widget plugins, version 1. See docs/plugins.md. */
#ifndef PRYBAR_PLUGIN_H
#define PRYBAR_PLUGIN_H

#include <stdint.h>

#define PRYBAR_ABI_VERSION 1u

/* A tint other than 0, which is the bar's text color. */
#define PRYBAR_RGB(r, g, b) \
    (0x01000000u | (uint32_t)(r) << 16 | (uint32_t)(g) << 8 | (uint32_t)(b))

/* What the widget shows. The strings are UTF-8 and end at a NUL or at the end of their array.
 * The host zeroes the struct and sets `size` before each call. */
typedef struct PrybarState {
    uint32_t size;
    uint32_t tint;     /* color of the glyph */
    char symbol[16];   /* one glyph of Segoe MDL2 Assets */
    char label[32];    /* short text next to the glyph */
    char detail[64];   /* second line under the label; the widget then takes a row of its own */
    char tooltip[512];
} PrybarState;

/* Every function is called on the bar's UI thread and has to return quickly. */
typedef struct PrybarPlugin {
    uint32_t abi_version; /* PRYBAR_ABI_VERSION */
    uint32_t size;        /* sizeof(PrybarPlugin) */
    const char *title;       /* in the widgets window */
    const char *description; /* in the widgets window */
    /* One instance per placed widget; its result is passed to the others. May be NULL. */
    void *(*create)(void);
    /* Fills `out` and returns nonzero, or returns 0 to hide the widget. Called once a second.
     * Must not run a message loop (no dialogs or menus). */
    int32_t (*state)(void *instance, PrybarState *out);
    /* The mouse, each NULL when not wanted. These may run a message loop, during which `state` and
     * they are still called. `state` is read again right after each, and after `hover`. */
    void (*click)(void *instance); /* left button */
    void (*middle_click)(void *instance);
    void (*right_click)(void *instance); /* replaces the widget's right click window */
    /* A turn of the wheel in notches, away from the user being positive; a touchpad sends
     * fractions of one. */
    void (*wheel)(void *instance, float notches);
    /* The pointer came onto the widget (`over` nonzero) or left it. An instance made under a
     * resting pointer is told on its next move. May be NULL. */
    void (*hover)(void *instance, int32_t over);
    /* May be NULL. */
    void (*destroy)(void *instance);
} PrybarPlugin;

/* The one export: `const PrybarPlugin *prybar_plugin(uint32_t host_abi)`. The returned struct and
 * its strings must stay valid while the DLL is loaded. Return NULL for an ABI you cannot serve. */
typedef const PrybarPlugin *(*PrybarEntry)(uint32_t host_abi);

#ifdef _WIN32
#define PRYBAR_EXPORT __declspec(dllexport)
#else
#define PRYBAR_EXPORT
#endif

_Static_assert(sizeof(PrybarState) == 632, "PrybarState layout");

#endif
