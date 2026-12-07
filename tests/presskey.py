#!/usr/bin/env python3
"""Press and release keys on $DISPLAY through XTest, without modifiers.

    presskey.py KEYSYM...

Older xdotool (3.20160805, Ubuntu's) sends `xdotool key F1` as Alt+F1,
because F1 is listed on several levels of its keycode. A keyboard sends F1
alone, and so does this: the first keycode of the keysym, no modifier.
"""
import ctypes
import sys

x = ctypes.cdll.LoadLibrary("libX11.so.6")
t = ctypes.cdll.LoadLibrary("libXtst.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XStringToKeysym.restype = ctypes.c_ulong
x.XStringToKeysym.argtypes = [ctypes.c_char_p]
x.XKeysymToKeycode.restype = ctypes.c_ubyte
x.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
t.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
x.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]

d = x.XOpenDisplay(None)
if not d:
    sys.exit("presskey: cannot open the display")
for name in sys.argv[1:]:
    code = x.XKeysymToKeycode(d, x.XStringToKeysym(name.encode()))
    if not code:
        sys.exit(f"presskey: no key for {name}")
    t.XTestFakeKeyEvent(d, code, 1, 0)
    t.XTestFakeKeyEvent(d, code, 0, 0)
x.XSync(d, 0)
