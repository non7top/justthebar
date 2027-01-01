/* Shows how long Windows has been up. A click resets the count shown, and the wheel switches between
 * hours and minutes.
 *
 *   x86_64-w64-mingw32-gcc -shared -O2 -I../../include -o uptime.dll uptime.c
 */
#include <stdio.h>
#include <stdlib.h>
#include <windows.h>

#include "prybar_plugin.h"

typedef struct {
    ULONGLONG since;
    int in_minutes;
} Uptime;

static void *create(void)
{
    return calloc(1, sizeof(Uptime));
}

static int32_t state(void *instance, PrybarState *out)
{
    Uptime *self = instance;
    if (!self)
        return 0;
    unsigned long long minutes = (GetTickCount64() - self->since) / 60000;
    snprintf(out->symbol, sizeof out->symbol, "\xEE\xA4\x96"); /* U+E916, a stopwatch */
    if (self->in_minutes)
        snprintf(out->label, sizeof out->label, "%llum", minutes);
    else
        snprintf(out->label, sizeof out->label, "%lluh", minutes / 60);
    snprintf(out->tooltip, sizeof out->tooltip, "Up %llu h %llu min", minutes / 60, minutes % 60);
    return 1;
}

static void click(void *instance)
{
    Uptime *self = instance;
    if (self)
        self->since = self->since ? 0 : GetTickCount64();
}

static void wheel(void *instance, float notches)
{
    Uptime *self = instance;
    if (self)
        self->in_minutes = notches < 0;
}

static const PrybarPlugin PLUGIN = {
    .abi_version = PRYBAR_ABI_VERSION,
    .size = sizeof(PrybarPlugin),
    .title = "Uptime",
    .description = "How long Windows has been up.",
    .create = create,
    .state = state,
    .click = click,
    .wheel = wheel,
    .destroy = free,
};

PRYBAR_EXPORT const PrybarPlugin *prybar_plugin(uint32_t host_abi)
{
    return host_abi == PRYBAR_ABI_VERSION ? &PLUGIN : NULL;
}
