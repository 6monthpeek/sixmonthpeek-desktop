"""How each session stands, and the way to the bar. Knows nothing of Hermes."""

import ctypes
import json
import os
import queue
import threading
import time

WAITS = {"clarify": "question", "approval": "approval", "sudo": "approval"}
BUSY = ("working", "question", "approval")
BELL = "Local\\SixmonthpeekDesktopHere"  # what a bar rings when it starts


class Board:
    """The sessions of one profile in this process. `say` gets a dictionary whenever one of them stands differently."""

    def __init__(self, say, profile="", now=time.time):
        self._say = say
        self._profile = profile
        self._now = now
        self._lock = threading.Lock()
        self._stands = {}  # session: what was said about it last
        self._over = {}  # session: its last turn that has ended
        self._open = {}  # question: (session, what kind)
        self._parent = {}  # helper: who it works for
        self._first = {}  # new name of a session: the name it is known by

    def _root(self, session):
        """The session of the user behind a helper, by the name it had first."""
        for _ in range(50):
            above = self._parent.get(session) or self._first.get(session)
            if not above:
                break
            session = above
        return session

    def _set(self, session, **news):
        was = self._stands.get(session)
        blank = {"v": 1, "source": "hermes", "session": session, "state": "working", "turn": "", "model": "", "platform": "", "profile": self._profile, "error": "", "resets": 0, "since": 0, "pid": os.getpid()}
        now = {**(was or blank), **news}
        now["helpers"] = sum(self._root(helper) == session for helper in self._parent)
        waits = [kind for of, kind in self._open.values() if of == session]
        if now["state"] in ("working", "question", "approval"):
            now["state"] = waits[-1] if waits else "working"
        if now != was:
            if was is None or (was["state"], was["turn"]) != (now["state"], now["turn"]):
                now["since"] = int(self._now())
            self._stands[session] = now
            self._say(dict(now))

    def again(self):
        """A bar has started. It knows nothing of what was said before, so it hears of everybody who works or waits."""
        with self._lock:
            for now in self._stands.values():
                if now["state"] in BUSY or now["helpers"]:
                    self._say(dict(now))

    def started(self, session, turn, model, platform):
        """The model answers, which it does many times in a turn."""
        with self._lock:
            # Told by another thread, so the end of the turn may have been faster.
            if session and session not in self._parent and (not turn or self._over.get(self._root(session)) != turn):
                self._set(self._root(session), state="working", turn=turn or "", model=model or "", platform=platform or "", error="", resets=0)

    def ended(self, session, turn, *, failed=False, interrupted=False, error=None, resets=None):
        with self._lock:
            if session and session not in self._parent:
                session = self._root(session)
                self._over[session] = turn
                self._open = {k: v for k, v in self._open.items() if v[0] != session}
                state = "idle" if interrupted else "failed" if failed else "done"
                self._set(session, state=state, turn=turn or "", error=error or "", resets=int(resets or 0))

    def asks(self, session, question, kind):
        with self._lock:
            if session and kind in WAITS:
                session = self._root(session)
                self._open[question] = (session, WAITS[kind])
                self._set(session, state="working")

    def answered(self, question):
        with self._lock:
            session, _ = self._open.pop(question, (None, None))
            if session in self._stands:
                self._set(session)

    def helper(self, session, helper):
        with self._lock:
            if session and helper and helper != session:
                self._parent[helper] = session
                self._set(self._root(session))

    def helped(self, helper):
        with self._lock:
            session = self._root(helper)
            if self._parent.pop(helper, None) and session in self._stands:
                self._set(session)

    def renamed(self, old, new):
        """A conversation that got too long goes on under another name."""
        with self._lock:
            if old and new and old != new and self._root(old) != new:
                self._first[new] = self._root(old)

    def closed(self, session):
        with self._lock:
            if not session or session in self._parent:
                return
            session = self._root(session)
            was = self._stands.pop(session, None)
            self._parent = {h: p for h, p in self._parent.items() if self._root(h) != session}
            self._open = {k: v for k, v in self._open.items() if v[0] != session}
            self._first = {n: f for n, f in self._first.items() if f != session}
            self._over.pop(session, None)
            if was:
                self._say({**was, "state": "over", "helpers": 0})


class Post:
    """Hands on what is said from a thread of its own. Whoever says something never waits, and never hears of a failure."""

    def __init__(self, deliver, most=256, listen=None):
        self._deliver = deliver
        self._listen = listen  # makes an `Ear`, once there was something to say
        self._ear = None
        self._words = queue.Queue(most)
        self._closed = False
        self._thread = None

    def __call__(self, word):
        if self._closed:
            return
        if self._thread is None:
            self._thread = threading.Thread(target=self._work, name="sixmonthpeek-desktop", daemon=True)
            self._thread.start()
            self._ear = self._listen() if self._listen else None
        self._put(word)

    def _put(self, word):
        while True:
            try:
                return self._words.put_nowait(word)
            except queue.Full:
                try:
                    self._words.get_nowait()
                except queue.Empty:
                    pass

    def _work(self):
        while (word := self._words.get()) is not None:
            try:
                # Thrown out while Hermes runs, this stays in memory until it is started again. But it was told to be quiet.
                if os.path.exists(__file__):
                    self._deliver(json.dumps(word).encode())
            except Exception:
                pass  # the bar is not worth a line in the log of Hermes

    def close(self):
        self._closed = True
        if self._ear is not None:
            self._ear.close()
        if self._thread is not None:
            self._put(None)
            self._thread.join(2)


class Ear:
    """Hears when a bar starts, on a thread of its own. That costs nothing until it happens."""

    def __init__(self, heard, name=BELL, rest=1000):
        from ctypes import wintypes as w

        self._kernel = kernel = ctypes.WinDLL("kernel32")
        kernel.CreateEventW.argtypes = [ctypes.c_void_p, w.BOOL, w.BOOL, w.LPCWSTR]
        kernel.CreateEventW.restype = w.HANDLE
        kernel.WaitForMultipleObjects.argtypes = [w.DWORD, ctypes.POINTER(w.HANDLE), w.BOOL, w.DWORD]
        kernel.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
        kernel.SetEvent.argtypes = kernel.ResetEvent.argtypes = kernel.CloseHandle.argtypes = [w.HANDLE]
        self._heard = heard
        self._rest = rest
        self._events = (w.HANDLE * 2)(*(kernel.CreateEventW(None, True, False, n) for n in (None, name)))  # enough, and the bell
        self._thread = threading.Thread(target=self._wait, name="sixmonthpeek-desktop-ear", daemon=True)
        self._thread.start()

    def _wait(self):
        enough, bell = self._events
        times = 0
        while self._kernel.WaitForMultipleObjects(2, self._events, False, 0xFFFFFFFF) == 1:
            self._heard()
            if self._kernel.WaitForSingleObject(enough, self._rest) == 0:
                break
            # It rings for much less than that. Whoever goes on has ended in the middle of it, and nobody else would stop it.
            times = times + 1 if self._kernel.WaitForSingleObject(bell, 0) == 0 else 0
            if times == 3:
                self._kernel.ResetEvent(bell)

    def close(self):
        self._kernel.SetEvent(self._events[0])
        self._thread.join(2)
        if not self._thread.is_alive():
            for event in self._events:
                self._kernel.CloseHandle(event)


def deliver(data, window="SixmonthpeekShellHost"):
    """To every bar that runs on this desktop, usually one or none. None of them can hold this up for long."""
    from ctypes import wintypes as w

    class CopyData(ctypes.Structure):
        _fields_ = [("mark", ctypes.c_size_t), ("size", w.DWORD), ("data", ctypes.c_char_p)]

    user = ctypes.WinDLL("user32")
    user.FindWindowExW.argtypes = [w.HWND, w.HWND, w.LPCWSTR, w.LPCWSTR]
    user.FindWindowExW.restype = w.HWND
    user.SendMessageTimeoutW.argtypes = [w.HWND, w.UINT, w.WPARAM, ctypes.c_void_p, w.UINT, w.UINT, ctypes.c_void_p]
    message, answer, at = CopyData(0x53585031, len(data), data), ctypes.c_size_t(), None
    for _ in range(8):
        at = user.FindWindowExW(None, at, window, None)
        if not at:
            break
        user.SendMessageTimeoutW(at, 0x004A, 0, ctypes.byref(message), 0x0002, 300, ctypes.byref(answer))  # WM_COPYDATA, SMTO_ABORTIFHUNG
