#pragma once
#include <ApplicationServices/ApplicationServices.h>
#include <Carbon/Carbon.h>

static const char *fnEdge(CGEventType type, CGEventRef event, bool *held) {
    const char *edge = NULL;
    if (type == kCGEventFlagsChanged &&
        CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode) == kVK_Function) {
        CGEventFlags flags = CGEventGetFlags(event);
        bool down = (flags & kCGEventFlagMaskSecondaryFn) != 0;
        CGEventFlags other = kCGEventFlagMaskCommand | kCGEventFlagMaskShift |
                             kCGEventFlagMaskControl | kCGEventFlagMaskAlternate;
        if (down && !*held && !(flags & other)) { *held = true; edge = "down"; }
        if (!down && *held) { *held = false; edge = "up"; }
    } else if (*held && (type == kCGEventKeyDown || type == kCGEventFlagsChanged)) {
        // Fn + another key belongs to macOS (e.g. forward delete or Mission Control).
        *held = false;
        edge = "reset";
    }
    return edge;
}
