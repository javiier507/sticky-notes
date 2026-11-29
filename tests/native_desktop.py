#!/usr/bin/env python3
"""Opt-in X11/XWayland smoke test against real native windows and the WM.

Run after cargo build: python3 tests/native_desktop.py
Uses only Python's standard library plus libX11/libXtst. All notes and saves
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
                        wait_for(lambda: above in x11.property(window, "_NET_WM_STATE"), "always-on-top state")
                        hints = x11.property(window, "_MOTIF_WM_HINTS")
                        assert hints and hints[2] == 0, "Native decorations must be disabled"
                        _, _, width, height = x11.geometry(window)
                        assert width == height and width < x11.geometry(x11.root)[2], "Expected paper-sized windows, not a desktop host"

                    # Prove the notes stay above a raised, unrelated native window.
                    background = x11.x.XCreateSimpleWindow(x11.display, x11.root, 80, 100, 800, 500, 0, 0, 0x253645)
                    x11.x.XStoreName(x11.display, background, b"Sticky Notes native test underlay")
                    x11.x.XMapWindow(x11.display, background)
                    x11.x.XFlush(x11.display)
                    wait_for(lambda: background in x11.property(x11.root, "_NET_CLIENT_LIST_STACKING"), "test underlay mapped")
                    x11.x.XRaiseWindow(x11.display, background)
                    x11.x.XFlush(x11.display)
                    time.sleep(0.2)
                    stacking = x11.property(x11.root, "_NET_CLIENT_LIST_STACKING")
                    assert all(stacking.index(w) > stacking.index(background) for w in windows)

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
                    for window in restored:
                        x11.close(window)
                    assert process.wait(timeout=8) == 0
                    print("PASS: independent frameless windows, always-on-top over another app, native moves,")
                    print("      native resize, autosave, safe per-note close, and exact restart geometry")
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
