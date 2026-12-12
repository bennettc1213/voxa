#include "../mac/fn-key.h"
#include <assert.h>
#include <string.h>

// Construct Quartz events in memory. The test never posts to the user's keyboard.
static void expect(CGEventType type, CGKeyCode code, CGEventFlags flags, const char *expected) {
    static bool held;
    CGEventRef event = CGEventCreateKeyboardEvent(NULL, code, true);
    assert(event);
    CGEventSetType(event, type);
    CGEventSetFlags(event, flags);
    const char *edge = fnEdge(type, event, &held);
    assert(expected ? edge && strcmp(edge, expected) == 0 : edge == NULL);
    CFRelease(event);
}

int main(void) {
    const CGEventFlags fn = kCGEventFlagMaskSecondaryFn;
    expect(kCGEventFlagsChanged, kVK_Function, fn, "down");
    expect(kCGEventFlagsChanged, kVK_Function, fn, NULL);
    expect(kCGEventFlagsChanged, kVK_Function, 0, "up");
    expect(kCGEventFlagsChanged, kVK_Function, 0, NULL);
    expect(kCGEventKeyDown, kVK_F1, fn, NULL);
    expect(kCGEventFlagsChanged, kVK_Function, fn | kCGEventFlagMaskCommand, NULL);
    expect(kCGEventFlagsChanged, kVK_Function, 0, NULL);
    expect(kCGEventFlagsChanged, kVK_Function, fn, "down");
    expect(kCGEventKeyDown, kVK_Delete, fn, "reset");
    expect(kCGEventFlagsChanged, kVK_Function, 0, NULL);
    expect(kCGEventFlagsChanged, kVK_Function, fn, "down");
    expect(kCGEventFlagsChanged, kVK_Shift, fn | kCGEventFlagMaskShift, "reset");
}
