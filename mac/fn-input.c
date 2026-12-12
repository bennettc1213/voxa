#include "fn-key.h"
#include <node_api.h>
#include <stdlib.h>

// Installed on Electron's main run loop. No character data crosses the tap.
static CFMachPortRef tap;
static CFRunLoopSourceRef source;
static napi_threadsafe_function notify;
static bool held;

static void deliver(napi_env env, napi_value callback, void *context, void *data) {
    if (!env || !callback) return;
    napi_value message, receiver;
    napi_create_string_utf8(env, (const char *)data, NAPI_AUTO_LENGTH, &message);
    napi_get_undefined(env, &receiver);
    napi_call_function(env, receiver, callback, 1, &message, NULL);
}

static CGEventRef observe(CGEventTapProxy proxy, CGEventType type, CGEventRef event, void *info) {
    const char *edge = NULL;
    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        held = false;
        edge = "reset";
        CGEventTapEnable(tap, true);
    } else {
        edge = fnEdge(type, event, &held);
    }
    if (edge) napi_call_threadsafe_function(notify, (void *)edge, napi_tsfn_nonblocking);
    return event;
}

static void cleanup(void *unused) {
    if (tap) {
        CGEventTapEnable(tap, false);
        CFRunLoopRemoveSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
        CFMachPortInvalidate(tap);
        CFRelease(source);
        CFRelease(tap);
        source = NULL;
        tap = NULL;
    }
    if (notify) {
        napi_release_threadsafe_function(notify, napi_tsfn_abort);
        notify = NULL;
    }
    held = false;
}

static napi_value boolean(napi_env env, bool value) {
    napi_value result;
    napi_get_boolean(env, value, &result);
    return result;
}

static napi_value listen(napi_env env, napi_callback_info info) {
    if (tap) return boolean(env, CGEventTapIsEnabled(tap));
    napi_value callback, label;
    size_t argc = 1;
    napi_get_cb_info(env, info, &argc, &callback, NULL, NULL);
    napi_valuetype type;
    if (!argc || napi_typeof(env, callback, &type) != napi_ok || type != napi_function) {
        napi_throw_type_error(env, NULL, "Expected an Fn event callback");
        return NULL;
    }
    CGEventMask mask = CGEventMaskBit(kCGEventFlagsChanged) | CGEventMaskBit(kCGEventKeyDown);
    tap = CGEventTapCreate(kCGSessionEventTap, kCGHeadInsertEventTap, kCGEventTapOptionListenOnly,
                           mask, observe, NULL);
    if (!tap) return boolean(env, false);
    napi_create_string_utf8(env, "Voxa Fn", NAPI_AUTO_LENGTH, &label);
    if (napi_create_threadsafe_function(env, callback, NULL, label, 0, 1, NULL, NULL,
                                        NULL, deliver, &notify) != napi_ok) {
        CFRelease(tap);
        tap = NULL;
        napi_throw_error(env, NULL, "Could not connect the Fn listener");
        return NULL;
    }
    napi_unref_threadsafe_function(env, notify);
    source = CFMachPortCreateRunLoopSource(NULL, tap, 0);
    CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
    CGEventTapEnable(tap, true);
    return boolean(env, CGEventTapIsEnabled(tap));
}

static napi_value stop(napi_env env, napi_callback_info info) {
    cleanup(NULL);
    return boolean(env, true);
}

static napi_value canListen(napi_env env, napi_callback_info info) {
    return boolean(env, CGPreflightListenEventAccess());
}

static bool press(CGKeyCode key, CGEventFlags flags) {
    if (!AXIsProcessTrusted()) return false;
    CGEventRef down = CGEventCreateKeyboardEvent(NULL, key, true);
    CGEventRef up = CGEventCreateKeyboardEvent(NULL, key, false);
    if (down && up) {
        CGEventSetFlags(down, flags);
        CGEventSetFlags(up, flags);
        CGEventPost(kCGSessionEventTap, down);
        CGEventPost(kCGSessionEventTap, up);
    }
    bool posted = down && up;
    if (down) CFRelease(down);
    if (up) CFRelease(up);
    return posted;
}

static napi_value paste(napi_env env, napi_callback_info info) {
    return boolean(env, press(kVK_ANSI_V, kCGEventFlagMaskCommand));
}

static napi_value enter(napi_env env, napi_callback_info info) {
    return boolean(env, press(kVK_Return, 0));
}

static napi_value selection(napi_env env, napi_callback_info info) {
    napi_value result;
    napi_create_string_utf8(env, "", 0, &result);
    if (!AXIsProcessTrusted()) return result;
    AXUIElementRef system = AXUIElementCreateSystemWide();
    CFTypeRef focus = NULL, value = NULL;
    AXUIElementCopyAttributeValue(system, kAXFocusedUIElementAttribute, &focus);
    if (focus && CFGetTypeID(focus) == AXUIElementGetTypeID()) {
        AXUIElementCopyAttributeValue((AXUIElementRef)focus, kAXSelectedTextAttribute, &value);
    }
    if (value && CFGetTypeID(value) == CFStringGetTypeID()) {
        CFStringRef text = (CFStringRef)value;
        CFIndex len = CFStringGetLength(text);
        UniChar *chars = malloc(sizeof(UniChar) * len);
        if (chars) {
            CFStringGetCharacters(text, CFRangeMake(0, len), chars);
            napi_create_string_utf16(env, (const char16_t *)chars, len, &result);
            free(chars);
        }
    }
    if (value) CFRelease(value);
    if (focus) CFRelease(focus);
    CFRelease(system);
    return result;
}

NAPI_MODULE_INIT() {
    napi_add_env_cleanup_hook(env, cleanup, NULL);
    napi_property_descriptor methods[] = {
        { .utf8name = "listen", .method = listen }, { .utf8name = "stop", .method = stop },
        { .utf8name = "canListen", .method = canListen }, { .utf8name = "paste", .method = paste },
        { .utf8name = "enter", .method = enter }, { .utf8name = "selection", .method = selection }
    };
    napi_define_properties(env, exports, sizeof(methods) / sizeof(methods[0]), methods);
    return exports;
}
