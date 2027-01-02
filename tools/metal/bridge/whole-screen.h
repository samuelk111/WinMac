// WINMAC_WHOLE_SCREEN=1: the title's window covers all of its display, the strip beside a MacBook's camera included (the window
// is made in crates/winmac-hle/src/modules/lifecycle.rs). Here: a picture of about the screen's shape reaches its edges, and the
// title's interface is shown a little lower where the camera would hide the top of it. Measured on M5 only.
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

// The title begins its words 3.17 % of its height from the top, and the camera's strip (`hidden` points of a window `window` high)
// can be higher than that. So many points lower there are five between the two; 0 where nothing is hidden.
static double whole_lower_points(double window, double hidden)
{
    return hidden > 0 ? fmin(fmax(hidden + 5 - window * 0.0317, 0), 16) : 0;
}

// How far from the edges the FPS counter stays, in its half-points: `own` is its usual distance. At the very edge of the display the
// panel's round corner would cut a small counter, and no screenshot shows that. 8 points clear a corner of up to 27.
static float whole_hud_margin(float own)
{
    return whole_screen() ? fmaxf(own, 16.0f) : own;
}

static _Atomic int whole_lower; // the same in rows of the drawable; written on the main thread, read by the presenting one
static _Atomic int whole_world; // the title has drawn its world: what it shows before that are whole pictures, and they stay where they are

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

// Draws the interface (`draw`) over a picture at `v`; `place` sets the encoder's viewport and scissor. The rows that get free at
// the top show what the interface has there itself, so the back of a menu still goes up to the edge. As many are lost at the
// bottom. Every picture goes through here, the title's own and the made ones: the interface would tremble between them otherwise.
static void whole_interface(MTLViewport v, void (^place)(MTLViewport view, MTLScissorRect cut), void (^draw)(void))
{
    const NSUInteger rows = whole_rows(v), x = v.originX, y = v.originY, w = v.width, h = v.height;
    if (!rows) { draw(); return; }
    place(v, (MTLScissorRect){ x, y, w, rows });
    draw();
    place((MTLViewport){ v.originX, v.originY + rows, v.width, v.height, 0, 1 }, (MTLScissorRect){ x, y + rows, w, h - rows });
    draw();
    place(v, (MTLScissorRect){ x, y, w, h });
}
