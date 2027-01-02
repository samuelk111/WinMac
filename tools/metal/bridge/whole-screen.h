// WINMAC_WHOLE_SCREEN=1: the title's window covers all of its display, the strip beside a MacBook's camera included (the window
// is made in crates/winmac-hle/src/modules/lifecycle.rs). Here: a picture of about the screen's shape reaches its edges, and the
// top of the title's interface is shown a little lower where the camera would hide it. Measured on M5 only.
#pragma once
#include <stdatomic.h>

static BOOL whole_screen(void)
{
    static int on = -1;
    if (on < 0) { const char *e = getenv("WINMAC_WHOLE_SCREEN"); on = e && !strcmp(e, "1"); }
    return on;
}

// Whether a `pw` x `ph` picture takes all of `width` x `height` although the two shapes differ a little. The MacBooks' panels are
// 1.538 to 1.547 wide for 1 high, and 20:13 (1920x1248) is within about 1 % of each of them: nobody sees that, but bars of a few pixels.
static BOOL whole_covers(NSUInteger width, NSUInteger height, NSUInteger pw, NSUInteger ph)
{
    const double across = (double)width * ph, down = (double)height * pw;
    return whole_screen() && pw && ph && fabs(across - down) <= down * 0.0105;
}

// The highest thing of the title's that matters is the round mark of its compass, 1.87 % of the height from the top (its menus' words
// begin at 3.17 %), and the camera's strip (`hidden` points of a window `window` high) is higher than that. So many points lower there
// are four between the two; 0 where nothing is hidden.
static double whole_lower_points(double window, double hidden)
{
    return hidden > 0 ? fmin(fmax(hidden + 4 - window * 0.0187, 0), window * 0.03) : 0;
}

// How far from the edges the FPS counter stays, in its half-points: `own` is its usual distance. At the very edge of the display the
// panel's round corner would cut a small counter, and no screenshot shows that. 8 points clear a corner of up to 27.
static float whole_hud_margin(float own)
{
    return whole_screen() ? fmaxf(own, 16.0f) : own;
}

static _Atomic int whole_lower; // the same in rows of the drawable; written on the main thread, read by the presenting one
// The title has drawn its world: what it shows before that are whole pictures, and they stay where they are. An upscale says so, or, where the
// title upscales by itself, winmac.exe by the draws (crates/winmac-gpu/src/metal/world.rs).
static _Atomic int whole_world;

// On the main thread, when the layer gets its size.
static void whole_look(NSView *view, CGSize points, CGSize pixels)
{
    if (!whole_screen()) return;
    NSWindow *window = [view isKindOfClass:[NSView class]] ? view.window : nil;
    NSScreen *screen = window.screen;
    double hidden = 0;
    if (screen && screen.safeAreaInsets.top > 0) {
        const double strip = screen.safeAreaInsets.top;
        const double top = NSMaxY([window convertRectToScreen:[view convertRect:view.bounds toView:nil]]);
        hidden = fmin(fmax(top - (NSMaxY(screen.frame) - strip), 0), strip);
    }
    const int rows = points.height >= 1 ? (int)lround(whole_lower_points(points.height, hidden) * pixels.height / points.height) : 0;
    if (atomic_exchange(&whole_lower, rows) != rows)
        fprintf(stderr, "winmac_metal: whole screen: %.0fx%.0f points, %.0f of them beside the camera, interface %d rows lower\n",
                points.width, points.height, hidden, rows);
}

// How many rows lower than the picture at `v` the interface goes. A picture with bars above it is clear of the camera.
static int whole_rows(MTLViewport v)
{
    const int rows = atomic_load_explicit(&whole_lower, memory_order_relaxed);
    return rows > 0 && v.originY < 1 && rows * 8 < v.height && atomic_load_explicit(&whole_world, memory_order_relaxed) ? rows : 0;
}

// Where a row of the interface is shown, both as shares of the picture's height, `lower` the share it goes down at the top. As far as
// WHOLE_HEAD (the compass, the bar of a menu) everything goes down as it is. From there to WHOLE_STILL it comes closer together by
// about 5 %, and below that it stays where the title put it: the sight is where the shots go, and nothing is lost at the bottom.
#define WHOLE_HEAD 0.082
#define WHOLE_STILL 0.45
static double whole_shown(double at, double lower)
{
    if (at <= WHOLE_HEAD) return at + lower;
    return at >= WHOLE_STILL ? at : WHOLE_STILL - (WHOLE_STILL - at) * (WHOLE_STILL - WHOLE_HEAD - lower) / (WHOLE_STILL - WHOLE_HEAD);
}

// Draws the interface (`draw`) over a picture at `v`; `place` sets the encoder's viewport and scissor. The rows that get free at
// the top show what the interface has above its compass, so the back of a menu still goes up to the edge. Every picture goes through
// here, the title's own and the made ones: the interface would tremble between them otherwise.
static void whole_interface(MTLViewport v, void (^place)(MTLViewport view, MTLScissorRect cut), void (^draw)(void))
{
    const NSUInteger rows = whole_rows(v), x = v.originX, y = v.originY, w = v.width, h = v.height;
    if (!rows) { draw(); return; }
    const double lower = (double)rows / v.height;
    const NSUInteger head = lround(whole_shown(WHOLE_HEAD, lower) * v.height), still = lround(WHOLE_STILL * v.height);
    const double free = fmin(rows, v.height * 0.016), closer = (WHOLE_STILL - WHOLE_HEAD - lower) / (WHOLE_STILL - WHOLE_HEAD);
    const struct { NSUInteger from, to; double origin, scale; } parts[] = {
        { 0, rows, 0, rows / free },
        { rows, head, rows, 1 },
        { head, still, WHOLE_STILL * v.height * (1 - closer), closer },
        { still, h, 0, 1 },
    };
    for (size_t i = 0; i < sizeof parts / sizeof parts[0]; i++) {
        place((MTLViewport){ v.originX, v.originY + parts[i].origin, v.width, v.height * parts[i].scale, 0, 1 },
              (MTLScissorRect){ x, y + parts[i].from, w, parts[i].to - parts[i].from });
        draw();
    }
    place(v, (MTLScissorRect){ x, y, w, h });
}
