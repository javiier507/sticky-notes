#!/usr/bin/env python3
"""Opt-in X11/XWayland smoke test against real native windows and the WM.

Run after cargo build: python3 tests/native_desktop.py
Uses only Python's standard library plus libX11/libXtst/libXrandr. All notes and saves
are isolated in a temporary config directory. Only the spawned app is closed.
"""

import ctypes as c
import ctypes.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def wait_for(check, description, timeout=8):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        value = check()
        if value:
            return value
        time.sleep(0.05)
    raise AssertionError(f"Timed out: {description}")


class ClientData(c.Union):
    _fields_ = [("b", c.c_char * 20), ("s", c.c_short * 10), ("l", c.c_long * 5)]


class ClientMessage(c.Structure):
    _fields_ = [("type", c.c_int), ("serial", c.c_ulong), ("send_event", c.c_int),
                ("display", c.c_void_p), ("window", c.c_ulong),
                ("message_type", c.c_ulong), ("format", c.c_int), ("data", ClientData)]


class Event(c.Union):
    _fields_ = [("client", ClientMessage), ("padding", c.c_long * 24)]


class XErrorEvent(c.Structure):
    _fields_ = [("type", c.c_int), ("display", c.c_void_p), ("resourceid", c.c_ulong),
                ("serial", c.c_ulong), ("error_code", c.c_ubyte),
                ("request_code", c.c_ubyte), ("minor_code", c.c_ubyte)]


class MonitorInfo(c.Structure):
    _fields_ = [("name", c.c_ulong), ("primary", c.c_int), ("automatic", c.c_int),
                ("noutput", c.c_int), ("x", c.c_int), ("y", c.c_int),
                ("width", c.c_int), ("height", c.c_int),
                ("mwidth", c.c_int), ("mheight", c.c_int), ("outputs", c.POINTER(c.c_ulong))]


class X11:
    def __init__(self):
        self.x = c.CDLL(ctypes.util.find_library("X11"))
        self.xtest = c.CDLL(ctypes.util.find_library("Xtst"))
        signatures = {
            "XOpenDisplay": ([c.c_char_p], c.c_void_p),
            "XDefaultRootWindow": ([c.c_void_p], c.c_ulong),
            "XInternAtom": ([c.c_void_p, c.c_char_p, c.c_int], c.c_ulong),
            "XGetWindowProperty": ([c.c_void_p, c.c_ulong, c.c_ulong, c.c_long, c.c_long,
                                    c.c_int, c.c_ulong, c.POINTER(c.c_ulong), c.POINTER(c.c_int),
                                    c.POINTER(c.c_ulong), c.POINTER(c.c_ulong), c.POINTER(c.c_void_p)], c.c_int),
            "XGetGeometry": ([c.c_void_p, c.c_ulong, c.POINTER(c.c_ulong), c.POINTER(c.c_int), c.POINTER(c.c_int),
                              c.POINTER(c.c_uint), c.POINTER(c.c_uint), c.POINTER(c.c_uint), c.POINTER(c.c_uint)], c.c_int),
            "XTranslateCoordinates": ([c.c_void_p, c.c_ulong, c.c_ulong, c.c_int, c.c_int,
                                       c.POINTER(c.c_int), c.POINTER(c.c_int), c.POINTER(c.c_ulong)], c.c_int),
            "XSendEvent": ([c.c_void_p, c.c_ulong, c.c_int, c.c_long, c.POINTER(Event)], c.c_int),
            "XFlush": ([c.c_void_p], c.c_int),
            "XFree": ([c.c_void_p], c.c_int),
            "XCloseDisplay": ([c.c_void_p], c.c_int),
            "XCreateSimpleWindow": ([c.c_void_p, c.c_ulong, c.c_int, c.c_int, c.c_uint, c.c_uint,
                                     c.c_uint, c.c_ulong, c.c_ulong], c.c_ulong),
            "XStoreName": ([c.c_void_p, c.c_ulong, c.c_char_p], c.c_int),
            "XMapWindow": ([c.c_void_p, c.c_ulong], c.c_int),
            "XRaiseWindow": ([c.c_void_p, c.c_ulong], c.c_int),
            "XDestroyWindow": ([c.c_void_p, c.c_ulong], c.c_int),
            "XQueryPointer": ([c.c_void_p, c.c_ulong, c.POINTER(c.c_ulong), c.POINTER(c.c_ulong),
                               c.POINTER(c.c_int), c.POINTER(c.c_int), c.POINTER(c.c_int), c.POINTER(c.c_int), c.POINTER(c.c_uint)], c.c_int),
        }
        for name, (args, result) in signatures.items():
            function = getattr(self.x, name)
            function.argtypes, function.restype = args, result
        self.xtest.XTestFakeMotionEvent.argtypes = [c.c_void_p, c.c_int, c.c_int, c.c_int, c.c_ulong]
        self.xtest.XTestFakeButtonEvent.argtypes = [c.c_void_p, c.c_uint, c.c_int, c.c_ulong]
        self.display = self.x.XOpenDisplay(None)
        if not self.display:
            raise RuntimeError("An X11 or XWayland DISPLAY is required")
        self.root = self.x.XDefaultRootWindow(self.display)
        # The WM's client list may still contain a window destroyed between
        # enumeration and a property query. Ignore only that expected race;
        # retain Xlib's default handling for every other protocol error.
        error_handler = c.CFUNCTYPE(c.c_int, c.c_void_p, c.POINTER(XErrorEvent))
        self.x.XSetErrorHandler.argtypes = [error_handler]
        self.x.XSetErrorHandler.restype = error_handler

        def handle_error(display, event):
            if event.contents.error_code == 3:  # BadWindow
                return 0
            return self.previous_error_handler(display, event)

        self.error_handler = error_handler(handle_error)
        self.previous_error_handler = self.x.XSetErrorHandler(self.error_handler)

    def atom(self, name):
        return self.x.XInternAtom(self.display, name.encode(), 0)

    def property(self, window, name):
        actual, count, remaining, fmt, data = c.c_ulong(), c.c_ulong(), c.c_ulong(), c.c_int(), c.c_void_p()
        result = self.x.XGetWindowProperty(self.display, window, self.atom(name), 0, 4096, 0, 0,
                                          c.byref(actual), c.byref(fmt), c.byref(count), c.byref(remaining), c.byref(data))
        if result or not data.value:
            return []
        try:
            if fmt.value == 32:
                return list(c.cast(data, c.POINTER(c.c_ulong))[:count.value])
            return c.string_at(data, count.value)
        finally:
            self.x.XFree(data)

    def windows(self, pid):
        return [w for w in self.property(self.root, "_NET_CLIENT_LIST")
                if self.property(w, "_NET_WM_PID") == [pid]]

    def monitor_bounds(self):
        randr = c.CDLL(ctypes.util.find_library("Xrandr"))
        randr.XRRGetMonitors.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.POINTER(c.c_int)]
        randr.XRRGetMonitors.restype = c.POINTER(MonitorInfo)
        randr.XRRFreeMonitors.argtypes = [c.POINTER(MonitorInfo)]
        count = c.c_int()
        monitors = randr.XRRGetMonitors(self.display, self.root, 1, c.byref(count))
        try:
            return [(m.x, m.y, m.width, m.height) for m in monitors[:count.value]]
        finally:
            randr.XRRFreeMonitors(monitors)

    def geometry(self, window):
        root, child = c.c_ulong(), c.c_ulong()
        x, y = c.c_int(), c.c_int()
        width, height, border, depth = c.c_uint(), c.c_uint(), c.c_uint(), c.c_uint()
        assert self.x.XGetGeometry(self.display, window, c.byref(root), c.byref(x), c.byref(y),
                                  c.byref(width), c.byref(height), c.byref(border), c.byref(depth))
        self.x.XTranslateCoordinates(self.display, window, self.root, 0, 0, c.byref(x), c.byref(y), c.byref(child))
        return x.value, y.value, width.value, height.value

    def message(self, window, name, values, root=True):
        event = Event()
        event.client.type = 33
        event.client.display = self.display
        event.client.window = window
        event.client.message_type = self.atom(name)
        event.client.format = 32
        for i, value in enumerate(values):
            event.client.data.l[i] = value
        self.x.XSendEvent(self.display, self.root if root else window, 0,
                         (1 << 20) | (1 << 19) if root else 0, c.byref(event))
        self.x.XFlush(self.display)

    def activate(self, window):
        self.message(window, "_NET_ACTIVE_WINDOW", [2, 0, 0])
        wait_for(lambda: self.property(self.root, "_NET_ACTIVE_WINDOW") == [window], "window activated")

    def stacked_above(self, upper, lower):
        stacking = self.property(self.root, "_NET_CLIENT_LIST_STACKING")
        return upper in stacking and lower in stacking and stacking.index(upper) > stacking.index(lower)

    def close(self, window):
        self.message(window, "WM_PROTOCOLS", [self.atom("WM_DELETE_WINDOW"), 0], root=False)

    def move_resize(self, window, x, y, width, height):
        self.message(window, "_NET_MOVERESIZE_WINDOW", [(15 << 8) | (1 << 12), x, y, width, height])

    def motion(self, x, y):
        self.xtest.XTestFakeMotionEvent(self.display, -1, x, y, 0)
        self.x.XFlush(self.display)
        time.sleep(0.05)

    def button(self, down):
        self.xtest.XTestFakeButtonEvent(self.display, 1, down, 0)
        self.x.XFlush(self.display)
        time.sleep(0.05)

    def pointer(self):
        root, child, mask = c.c_ulong(), c.c_ulong(), c.c_uint()
        x, y, wx, wy = c.c_int(), c.c_int(), c.c_int(), c.c_int()
        self.x.XQueryPointer(self.display, self.root, c.byref(root), c.byref(child), c.byref(x), c.byref(y), c.byref(wx), c.byref(wy), c.byref(mask))
        return x.value, y.value


def main():
    binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/sticky-notes").resolve()
    assert binary.is_file(), "Run cargo build first"
    x11 = X11()
    pointer = x11.pointer()
    active = x11.property(x11.root, "_NET_ACTIVE_WINDOW")
    background = 0
    process = None
    try:
        with tempfile.TemporaryDirectory(prefix="sticky-notes-native-") as config:
            directory = Path(config) / "sticky-notes"
            directory.mkdir()
            path = directory / "notes.json"
            records = [dict(id=f"note-{i+1}", text=text, color=i*2, pinned=True, x=120+i*340, y=140+i*30,
                            width=252, height=252, z=i+1) for i, text in enumerate(("Native window one", "Native window two"))]
            path.write_text(json.dumps(dict(notes=records, next_id=3)))
            env = dict(os.environ, XDG_CONFIG_HOME=config, STICKY_NOTES_WINDOW_SYSTEM="x11")
            with tempfile.TemporaryFile(mode="w+") as log:
                def launch():
                    return subprocess.Popen([str(binary)], env=env, stdout=log, stderr=log)

                process = launch()
                try:
                    windows = wait_for(lambda: x11.windows(process.pid) if len(x11.windows(process.pid)) == 2 else None,
                                       "two independent top-level windows")
                    windows.sort(key=lambda w: x11.geometry(w)[0])
                    first, second = windows
                    above = x11.atom("_NET_WM_STATE_ABOVE")
                    for window in windows:
                        hints = x11.property(window, "_MOTIF_WM_HINTS")
                        assert hints and hints[2] == 0, "Native decorations must be disabled"
                        _, _, width, height = x11.geometry(window)
                        assert width == height and width < x11.geometry(x11.root)[2], "Expected paper-sized windows, not a desktop host"

                    # Legacy automatic pins must not prevent another application
                    # from covering every inactive note.
                    background = x11.x.XCreateSimpleWindow(x11.display, x11.root, 80, 100, 800, 500, 0, 0, 0x253645)
                    x11.x.XStoreName(x11.display, background, b"Sticky Notes native test underlay")
                    x11.x.XMapWindow(x11.display, background)
                    x11.x.XFlush(x11.display)
                    wait_for(lambda: background in x11.property(x11.root, "_NET_CLIENT_LIST_STACKING"), "test underlay mapped")
                    x11.activate(background)
                    wait_for(lambda: all(x11.stacked_above(background, w) for w in windows), "another app covers inactive notes")
                    time.sleep(0.6)
                    assert all(above not in x11.property(w, "_NET_WM_STATE") for w in windows)
                    assert all(x11.stacked_above(background, w) for w in windows), "autosave must not raise inactive notes"

                    # Selecting a note brings it forward normally. Switching back
                    # to the other app must hide it again, without closing it.
                    x11.activate(first)
                    wait_for(lambda: x11.stacked_above(first, background), "active note is in front")
                    x11.activate(background)
                    wait_for(lambda: all(x11.stacked_above(background, w) for w in windows), "switching away covers the notes again")

                    # A card move would not change the top-level X window. Test
                    # header gestures when permitted; GNOME Wayland may block XTest.
                    original = x11.geometry(first)
                    target = (original[0] + original[2] // 2, original[1] + round(original[3] * 14 / 252))
                    x11.motion(*target)
                    if x11.pointer() == target:
                        x11.button(True)
                        x11.motion(target[0] + 12, target[1] + 6)
                        x11.motion(target[0] + 72, target[1] + 46)
                        x11.button(False)
                        moved = wait_for(lambda: x11.geometry(first) if x11.geometry(first)[:2] != original[:2] else None, "native header drag")
                    else:
                        print("INFO: compositor blocks XTest; verifying native movement via the WM instead")
                        x11.move_resize(first, original[0] + 72, original[1] + 46, original[2], original[3])
                        moved = wait_for(lambda: x11.geometry(first) if x11.geometry(first)[:2] != original[:2] else None, "WM-driven native move")

                    # A WM-driven resize must also be captured, not just our own grip.
                    x11.move_resize(first, moved[0], moved[1], original[2] + 74, original[3] + 52)
                    resized = wait_for(lambda: x11.geometry(first) if x11.geometry(first)[2:] != original[2:] else None, "native resize")
                    time.sleep(0.6)
                    saved = json.loads(path.read_text())["notes"]
                    saved_first = next(n for n in saved if n["id"] == "note-1")
                    assert (round(saved_first["x"]), round(saved_first["y"])) == resized[:2]
                    assert all(not n["pinned"] for n in saved), "legacy pins must be migrated in storage"
                    x11.activate(background)
                    time.sleep(0.6)
                    assert all(x11.stacked_above(background, w) for w in windows), "geometry autosave must not re-raise notes"

                    # Native close keeps this note in storage and the other window alive.
                    x11.close(first)
                    wait_for(lambda: len(x11.windows(process.pid)) == 1, "only the selected note closes")
                    assert process.poll() is None
                    assert len(json.loads(path.read_text())["notes"]) == 2
                    x11.close(second)
                    assert process.wait(timeout=8) == 0

                    # Fresh process: exact desktop positions/sizes, not a reconstructed board.
                    process = launch()
                    restored = wait_for(lambda: x11.windows(process.pid) if len(x11.windows(process.pid)) == 2 else None, "windows restored on restart")
                    wait_for(lambda: resized in [x11.geometry(w) for w in restored], "exact native geometry restored")
                    time.sleep(0.6)  # Let both windows finish mapping before testing activation.
                    x11.activate(background)
                    wait_for(lambda: all(x11.stacked_above(background, w) for w in restored), "restored notes remain normal windows")
                    for window in restored:
                        x11.close(window)
                    assert process.wait(timeout=8) == 0

                    # Explicit opt-in pins in the new format still work and must
                    # affect only the selected note, including across a restart.
                    payload = json.loads(path.read_text())
                    assert payload["version"] == 1
                    next(n for n in payload["notes"] if n["id"] == "note-1")["pinned"] = True
                    path.write_text(json.dumps(payload))
                    process = launch()
                    opted_in = wait_for(lambda: x11.windows(process.pid) if len(x11.windows(process.pid)) == 2 else None, "explicit pin session")
                    wait_for(lambda: resized in [x11.geometry(w) for w in opted_in], "pinned note geometry restored")
                    pinned = next(w for w in opted_in if x11.geometry(w) == resized)
                    normal = next(w for w in opted_in if w != pinned)
                    wait_for(lambda: above in x11.property(pinned, "_NET_WM_STATE"), "explicit always-on-top state")
                    x11.activate(background)
                    wait_for(lambda: x11.stacked_above(pinned, background) and x11.stacked_above(background, normal), "only an explicitly pinned note stays above other apps")
                    for window in opted_in:
                        x11.close(window)
                    assert process.wait(timeout=8) == 0
                    # Regression: notes on the far right must not be recovered
                    # onto the provisional 1200x800 screen during native startup.
                    # Both windows, including the untouched one, must survive
                    # repeated launches at the real display's DPI scale.
                    bx, by, bw, bh = max(x11.monitor_bounds(), key=lambda b: b[0] + b[2])
                    paper = round(160 * original[2] / 252)
                    workarea = x11.property(x11.root, "_NET_WORKAREA")
                    top = max(by + 64, workarea[1] + 16 if workarea else by + 64)
                    if bw >= paper + 128 and top + 2 * paper + 64 <= by + bh - 64:
                        right = bx + bw - paper - 64
                        expected = [(right, top, paper, paper), (right, top + paper + 64, paper, paper)]
                        for note, rect in zip(records, expected):
                            note.update(pinned=False, x=rect[0], y=rect[1], width=160, height=160)
                        path.write_text(json.dumps(dict(version=1, notes=records, next_id=3)))
                        for _ in range(3):
                            process = launch()
                            restored = wait_for(lambda: x11.windows(process.pid) if len(x11.windows(process.pid)) == 2 else None,
                                                "two right-hand notes restored")
                            wait_for(lambda: sorted(x11.geometry(w) for w in restored) == expected,
                                     "both right-hand positions and sizes restored")
                            time.sleep(0.6)
                            saved = json.loads(path.read_text())["notes"]
                            assert sorted((round(n["x"]), round(n["y"])) for n in saved) == [r[:2] for r in expected]
                            assert all(n["width"] == n["height"] == 160 for n in saved)
                            for window in restored:
                                x11.close(window)
                            assert process.wait(timeout=8) == 0
                        print("PASS: two vertically arranged right-hand notes preserve geometry across three launches")

                        # Real off-screen notes still need recovery, using the
                        # physical paper sizes rather than the bootstrap scale.
                        for note in records:
                            note.update(x=100000, y=100000)
                        path.write_text(json.dumps(dict(version=1, notes=records, next_id=3)))
                        process = launch()
                        recovered = wait_for(lambda: x11.windows(process.pid) if len(x11.windows(process.pid)) == 2 else None,
                                             "disconnected-monitor notes recovered")
                        bounds = x11.monitor_bounds()

                        def recovered_without_overlap():
                            rects = sorted(x11.geometry(w) for w in recovered)
                            for rx, ry, rw, rh in rects:
                                if not any(rx >= mx and ry >= my and rx + rw <= mx + mw and ry + rh <= my + mh
                                           for mx, my, mw, mh in bounds):
                                    return False
                            ax, ay, aw, ah = rects[0]
                            bx, by, bw, bh = rects[1]
                            return ax + aw <= bx or bx + bw <= ax or ay + ah <= by or by + bh <= ay

                        wait_for(recovered_without_overlap, "recovered notes are visible and do not overlap")
                        time.sleep(0.6)
                        assert sorted((round(n["x"]), round(n["y"])) for n in json.loads(path.read_text())["notes"]) == sorted(
                            x11.geometry(w)[:2] for w in recovered)
                        for window in recovered:
                            x11.close(window)
                        assert process.wait(timeout=8) == 0
                        print("PASS: genuinely off-screen notes are recovered without DPI-induced overlap")
                    else:
                        print("INFO: display is too small for the vertical right-hand restart fixture")
                    print("PASS: normal focus-based stacking, legacy pin migration, explicit per-note pins,")
                    print("      independent windows, native moves/resizes, autosave, safe close, and restart")
                except Exception:
                    log.seek(0)
                    print(log.read(), file=sys.stderr)
                    raise
    finally:
        if process is not None and process.poll() is None:
            process.terminate()
            process.wait(timeout=5)
        if background:
            x11.x.XDestroyWindow(x11.display, background)
        x11.motion(*pointer)
        if active:
            x11.message(active[0], "_NET_ACTIVE_WINDOW", [1, 0, 0])
        x11.x.XCloseDisplay(x11.display)


if __name__ == "__main__":
    main()
