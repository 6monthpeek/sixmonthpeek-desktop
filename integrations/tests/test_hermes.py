"""The plugin for Hermes Agent, without Hermes, a model or a window.

    python -m unittest discover -s integrations/tests

The second half needs `hermes_sdk` on the path (it comes with Hermes Agent 1.1 and later) and is left out without it.
"""
import importlib.util
import json
import pathlib
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1] / "hermes"


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / file, submodule_search_locations=[str(ROOT)] if file == "__init__.py" else None)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


board = load("sixmonthpeek_board", "board.py")


class Sessions(unittest.TestCase):
    def setUp(self):
        self.said = []
        self.b = board.Board(self.said.append)

    def states(self):
        out = [(w["session"], w["state"]) for w in self.said]
        self.said.clear()
        return out

    def test_a_turn(self):
        self.b.started("s", "t1", "gpt", "cli")
        self.b.started("s", "t1", "gpt", "cli")  # after every tool there is another answer of the model
        self.b.ended("s", "t1")
        word = self.said[0]
        self.assertEqual(self.states(), [("s", "working"), ("s", "done")])
        self.assertEqual({k: word[k] for k in ("v", "source", "turn", "model", "platform", "profile", "helpers")}, {"v": 1, "source": "hermes", "turn": "t1", "model": "gpt", "platform": "cli", "profile": "", "helpers": 0})
        self.assertGreater(word["pid"], 0)

    def test_which_profile(self):
        board.Board(self.said.append, "work").started("s", "t1", "gpt", "cli")
        self.assertEqual(self.said[0]["profile"], "work")

    def test_how_it_ended(self):
        for how, state in (({"interrupted": True, "failed": True}, "idle"), ({"failed": True}, "failed"), ({}, "done")):
            self.b.started("s", state, "", "")
            self.said.clear()
            self.b.ended("s", state, **how)
            self.assertEqual(self.states(), [("s", state)])
        self.b.started("s", "x", "", "")
        self.said.clear()
        self.b.ended("s", "x", failed=True, error="rate_limit", resets=1798800000.7)
        self.assertEqual((self.said[0]["error"], self.said[0]["resets"]), ("rate_limit", 1798800000))
        self.b.started("s", "y", "", "")
        self.assertEqual((self.said[-1]["error"], self.said[-1]["resets"]), ("", 0), "a new turn starts clean")

    def test_the_stream_is_told_late(self):
        self.b.started("s", "t1", "", "")
        self.b.ended("s", "t1")
        self.b.started("s", "t1", "", "")
        self.assertEqual(self.states(), [("s", "working"), ("s", "done")])
        # It ended before anybody heard that it had begun.
        self.b.ended("q", "t9")
        self.b.started("q", "t9", "", "")
        self.assertEqual(self.states(), [("q", "done")])

    def test_waiting_for_somebody(self):
        self.b.started("s", "t", "", "")
        self.b.asks("s", "r1", "clarify")
        self.b.answered("r1")
        self.b.asks("s", "r2", "approval")
        self.b.asks("s", "r3", "sudo")
        self.b.answered("r2")  # the other one is still open
        self.b.answered("r3")
        self.assertEqual(self.states(), [("s", s) for s in ("working", "question", "working", "approval", "working")])
        self.b.asks("s", "r4", "something new")
        self.b.answered("r4")
        self.b.answered("never asked")
        self.assertEqual(self.states(), [])
        # The next words of the model do not hide that somebody is needed.
        self.b.asks("s", "r5", "approval")
        self.b.started("s", "t", "", "")
        self.b.ended("s", "t", interrupted=True)
        self.b.answered("r5")
        self.assertEqual(self.states(), [("s", "approval"), ("s", "idle")])

    def test_helpers(self):
        self.b.started("s", "t", "", "")
        self.b.helper("s", "c1")
        self.b.helper("s", "c2")
        self.b.helper("c1", "c3")  # one of its own
        self.assertEqual([w["helpers"] for w in self.said], [0, 1, 2, 3])
        self.said.clear()
        self.b.started("c1", "x", "", "")
        self.b.ended("c1", "x", failed=True)
        self.assertEqual(self.states(), [], "a helper is no session of the user")
        self.b.asks("c3", "r", "approval")
        self.assertEqual(self.states(), [("s", "approval")], "but when it asks, the session does")
        self.b.answered("r")
        for c in ("c3", "c1", "c2", "c2"):
            self.b.helped(c)
        self.assertEqual([w["helpers"] for w in self.said], [3, 2, 1, 0])

    def test_a_session_gets_another_name(self):
        self.b.started("a", "t", "", "")
        self.b.renamed("a", "b")
        self.b.renamed("b", "c")
        self.b.renamed("c", "c")
        self.b.started("c", "t", "", "")
        self.b.ended("c", "t")
        self.assertEqual(self.states(), [("a", "working"), ("a", "done")])
        self.b.closed("c")
        self.assertEqual(self.states(), [("a", "over")])

    def test_over(self):
        self.b.started("s", "t", "", "")
        self.b.helper("s", "c")
        self.b.asks("s", "r", "approval")
        self.said.clear()
        self.b.closed("c")
        self.assertEqual(self.states(), [], "a helper that closes")
        self.b.closed("s")
        self.b.closed("s")
        self.b.closed("never")
        self.b.answered("r")
        self.assertEqual(self.states(), [("s", "over")])

    def test_a_bar_that_comes_later_hears_of_everybody(self):
        clock = iter(range(100, 200))
        self.b = board.Board(self.said.append, now=lambda: next(clock))
        self.b.again()
        self.assertEqual(self.said, [], "nobody is there")
        self.b.started("works", "t", "gpt", "gui")
        self.b.started("asks", "t", "", "")
        self.b.asks("asks", "r", "approval")
        for s, how in (("done", {}), ("failed", {"failed": True}), ("stopped", {"interrupted": True})):
            self.b.started(s, "t", "", "")
            self.b.ended(s, "t", **how)
        self.b.started("gone", "t", "", "")
        self.b.closed("gone")
        self.b.started("helped", "t", "", "")
        self.b.helper("helped", "c")
        self.b.ended("helped", "t")  # its helper goes on
        before = {w["session"]: w for w in self.said}
        self.said.clear()
        self.b.again()
        # What is over has been told once, and would only be announced again.
        self.assertEqual([(w["session"], w["state"]) for w in self.said], [("works", "working"), ("asks", "approval"), ("helped", "done")])
        self.assertEqual(self.said, [before[w["session"]] for w in self.said], "word for word, also since when")
        self.said.clear()
        self.b.started("works", "t", "gpt", "gui")
        self.assertEqual(self.said, [], "and nothing is new because of that")

    def test_since_when(self):
        clock = iter((100, 107, 160, 200, 300))
        b = board.Board(self.said.append, now=lambda: next(clock))
        b.started("s", "t1", "", "")
        b.started("s", "t1", "another model", "")
        b.helper("s", "c")
        b.asks("s", "r", "approval")
        b.answered("r")
        b.helped("c")
        b.ended("s", "t1")
        b.started("s", "t2", "", "")
        self.assertEqual([(w["state"], w["since"]) for w in self.said], [("working", 100), ("working", 100), ("working", 100), ("approval", 107), ("working", 160), ("working", 160), ("done", 200), ("working", 300)])

    def test_events_without_a_session(self):
        for nobody in (None, ""):
            self.b.started(nobody, "t", None, None)
            self.b.ended(nobody, "t")
            self.b.asks(nobody, "r", "approval")
            self.b.helper(nobody, "c")
            self.b.helper("s", nobody)
            self.b.renamed(nobody, "x")
            self.b.closed(nobody)
        self.assertEqual(self.said, [])
        self.b.started("s", None, None, None)
        self.assertEqual((self.said[0]["turn"], self.said[0]["model"], self.said[0]["platform"]), ("", "", ""))


class Post(unittest.TestCase):
    def test_nobody_waits_and_nothing_breaks(self):
        got, held = [], board.threading.Event()

        def slow(data):
            held.wait(5)
            got.append(json.loads(data))
            if len(got) == 1:
                raise OSError("the window is gone")

        post = board.Post(slow, most=3)
        start = board.time.monotonic()
        for n in range(50):
            post({"n": n})
        self.assertLess(board.time.monotonic() - start, 0.5)
        held.set()
        post.close()
        # The oldest ones had to go, the last word is what counts.
        self.assertEqual(got[-1], {"n": 49})
        self.assertLessEqual(len(got), 5)
        post({"n": 50})
        self.assertEqual(got[-1], {"n": 49}, "closed is closed")

    def test_thrown_out_while_hermes_runs(self):
        with tempfile.TemporaryDirectory() as folder:
            file = pathlib.Path(folder) / "board.py"
            file.write_bytes((ROOT / "board.py").read_bytes())
            spec = importlib.util.spec_from_file_location("sixmonthpeek_gone", file)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            got = []
            post = module.Post(got.append)
            post({"n": 1})
            while not got:
                module.time.sleep(0.01)
            file.unlink()  # what is in memory stays there until Hermes is started again
            post({"n": 2})
            post.close()
            self.assertEqual(got, [b'{"n": 1}'])

    def test_it_listens_once_there_was_something_to_say(self):
        made = []

        class Ear:
            def __init__(self):
                self.closed = False
                made.append(self)

            def close(self):
                self.closed = True

        post = board.Post(lambda data: None, listen=Ear)
        self.assertEqual(made, [], "most programs of Hermes never say anything")
        for n in range(3):
            post({"n": n})
        self.assertEqual(len(made), 1)
        post.close()
        self.assertTrue(made[0].closed)
        quiet = board.Post(lambda data: None, listen=Ear)
        quiet.close()
        quiet({"n": 1})
        self.assertEqual(len(made), 1)

    @unittest.skipUnless(sys.platform == "win32", "waits for something of Windows")
    def test_who_listens_hears_every_bar_that_starts(self):
        import ctypes

        kernel, name = ctypes.WinDLL("kernel32"), f"Local\\SixmonthpeekDesktopTest{board.os.getpid()}"
        kernel.CreateEventW.restype = kernel.OpenEventW.restype = ctypes.c_void_p
        kernel.CreateEventW.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_wchar_p]
        kernel.SetEvent.argtypes = kernel.ResetEvent.argtypes = kernel.CloseHandle.argtypes = [ctypes.c_void_p]

        def bar_starts(and_ends=False):
            bell = kernel.CreateEventW(None, True, False, name)
            kernel.SetEvent(bell)
            if not and_ends:
                board.time.sleep(0.02)
                kernel.ResetEvent(bell)
            kernel.CloseHandle(bell)

        bar_starts()  # nobody is there to hear it
        heard = []
        ears = [board.Ear(lambda n=n: heard.append(n), name, rest=60) for n in range(2)]
        board.time.sleep(0.2)
        self.assertEqual(heard, [], "and it is not kept for those who come later")
        for n in range(1, 4):
            bar_starts()
            board.time.sleep(0.2)
            self.assertEqual(sorted(heard), sorted([0, 1] * n))
        # One that ended before it could stop the bell.
        heard.clear()
        bar_starts(and_ends=True)
        board.time.sleep(0.8)
        self.assertTrue(heard.count(0) in range(1, 5) and heard.count(1) in range(1, 5), heard)
        heard.clear()
        board.time.sleep(0.3)
        self.assertEqual(heard, [], "that does not go on for ever")
        bar_starts()
        board.time.sleep(0.2)
        self.assertEqual(sorted(heard), [0, 1], "and the next one is heard")
        start = board.time.monotonic()
        for ear in ears:
            ear.close()
        self.assertLess(board.time.monotonic() - start, 0.5)
        bar_starts()
        board.time.sleep(0.1)
        self.assertEqual(len(heard), 2, "closed is closed")
        self.assertFalse(any(ear._thread.is_alive() for ear in ears))

    @unittest.skipUnless(sys.platform == "win32", "talks to a window")
    def test_no_window_no_harm(self):
        start = board.time.monotonic()
        board.deliver(b"{}", "NoWindowHasThisClass")
        self.assertLess(board.time.monotonic() - start, 0.2)


try:
    from hermes_sdk import hooks
    from hermes_sdk.testing import FakeServices, FakeSession, TestHost
except ImportError:
    hooks = None


@unittest.skipIf(hooks is None, "hermes_sdk is not here")
class Plugin(unittest.TestCase):
    """Events as Hermes sends them, with everything in them that must not get out."""

    def setUp(self):
        self.module = load("sixmonthpeek_plugin", "__init__.py")
        self.said = []
        self.module.board = self.module.Board(self.said.append)

    def fire(self, events, **session):
        with TestHost(self.module.plugin, services=FakeServices(session=FakeSession(**session)) if session else None) as host:
            # Its own setup would open the way to the window.
            self.module.board = self.module.Board(self.said.append)
            for hook, payload in events:
                self.assertEqual(host.fire_hook(hook, payload), [None])

    STREAM = {"session_id": "s", "turn_id": "t", "iteration": 1, "model": "gpt", "provider": "openai", "surface": "gui"}
    WAIT = {"request_id": "r", "kind": "approval", "session_id": "s", "session_key": "k", "platform": "gui", "prompt": "SECRET rm -rf"}
    END = {"session_id": "s", "task_id": "x", "turn_id": "t", "model": "gpt", "platform": "gui", "completed": True, "failed": False, "interrupted": False, "turn_exit_reason": "SECRET", "conversation_id": "s"}
    CHILD = {"parent_session_id": "s", "parent_turn_id": "t", "child_session_id": "c", "child_role": "leaf"}

    def test_a_whole_turn_and_not_a_word_of_it(self):
        self.fire([
            (hooks.stream.started, self.STREAM),
            (hooks.subagent.started, {**self.CHILD, "child_subagent_id": "a", "child_goal": "SECRET goal"}),
            (hooks.subagent.stopped, {**self.CHILD, "child_summary": "SECRET summary", "child_status": "completed", "tool_call_history": [{"args": "SECRET"}], "duration_ms": 5}),
            (hooks.input.requested, self.WAIT),
            (hooks.input.resolved, {**self.WAIT, "outcome": "SECRET"}),
            (hooks.session.compacted, {"session_id": "s2", "old_session_id": "s"}),
            (hooks.turn.end, {**self.END, "session_id": "s2"}),
            (hooks.session.close, {"session_id": "s2", "platform": "gui", "reason": "closed"}),
        ])
        self.assertEqual([(w["session"], w["state"], w["helpers"]) for w in self.said], [("s", "working", 0), ("s", "working", 1), ("s", "working", 0), ("s", "approval", 0), ("s", "working", 0), ("s", "done", 0), ("s", "over", 0)])
        self.assertNotIn("SECRET", json.dumps(self.said))

    def test_what_hermes_does_by_itself_is_no_work_of_the_session(self):
        # A review after the turn streams under the same session, and nobody ever says that it has ended.
        self.fire([(hooks.stream.started, {**self.STREAM, "turn_id": "review"})], session_id="s", fork_origin="background_review")
        self.fire([(hooks.stream.started, {**self.STREAM, "session_id": "c"}), (hooks.turn.end, {**self.END, "session_id": "c"})], session_id="c", delegated_child=True)
        self.assertEqual(self.said, [])

    def test_a_limit(self):
        self.fire([(hooks.turn.end, {**self.END, "completed": False, "failed": True, "failure_class": "rate_limit", "failure_resets_at": 1798800000.5})])
        self.assertEqual([(w["state"], w["error"], w["resets"]) for w in self.said], [("failed", "rate_limit", 1798800000)])

    def test_its_setup_opens_the_way(self):
        if sys.platform != "win32":
            self.skipTest("there is no window")
        with TestHost(self.module.plugin):
            mine = self.module.board
            self.assertEqual((type(mine._say), mine._profile), (self.module.Post, "default"))
        mine._say({})
        self.assertIsNone(mine._say._thread, "closed with the host")

    def test_only_watching(self):
        # A hook that decides something could stop a turn when it fails.
        self.assertTrue(all(s.hook.phase == "observe" and s.hook.name != "pre_llm_call" for s in self.module.plugin.subscriptions))


if __name__ == "__main__":
    unittest.main()
