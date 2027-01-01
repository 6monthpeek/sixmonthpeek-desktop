"""Tells Sixmonthpeek Desktop which sessions are at work, wait for somebody or are done.

Some of these events carry a question, a goal or a summary. None of that is read here: only who, how it stands, and for a
failure its class. Where the bar does not run nothing happens, and Hermes never waits for any of this.
"""

import sys

from hermes_sdk import HookContext, Plugin, SetupContext, hooks

from .board import Board, Ear, Post, deliver

plugin = Plugin()
board = Board(lambda word: None)


@plugin.setup
def setup(ctx: SetupContext):
    global board
    if sys.platform == "win32":
        post = Post(deliver, listen=lambda: Ear(board.again))
        ctx.on_cleanup(post.close)
        board = Board(post, ctx.services.profiles.active)


def _of_the_user(ctx: HookContext) -> bool:
    """Not the turn of a helper, and none of the reviews and side questions Hermes starts by itself: those go by the name of
    the session too, and nobody says when they are over."""
    try:
        return not ctx.session.fork_origin and not ctx.session.in_delegated_child()
    except RuntimeError:
        return True


@plugin.on(hooks.stream.started)
def started(ctx: HookContext, event: hooks.StreamStarted) -> None:
    if _of_the_user(ctx):
        board.started(event.session_id, event.turn_id, event.model, event.surface)


@plugin.on(hooks.turn.end)
def ended(ctx: HookContext, event: hooks.TurnEnded) -> None:
    if _of_the_user(ctx):
        board.ended(event.session_id, event.turn_id, failed=bool(event.failed), interrupted=bool(event.interrupted), error=event.failure_class, resets=event.failure_resets_at)


@plugin.on(hooks.input.requested)
def asks(ctx: HookContext, event: hooks.HumanWaitStarted) -> None:
    board.asks(event.session_id, event.request_id, event.kind)


@plugin.on(hooks.input.resolved)
def answered(ctx: HookContext, event: hooks.HumanWaitEnded) -> None:
    board.answered(event.request_id)


@plugin.on(hooks.subagent.started)
def helper(ctx: HookContext, event: hooks.ChildRequested) -> None:
    board.helper(event.parent_session_id, event.child_session_id)


@plugin.on(hooks.subagent.stopped)
def helped(ctx: HookContext, event: hooks.ChildFinished) -> None:
    board.helped(event.child_session_id)


@plugin.on(hooks.session.compacted)
def renamed(ctx: HookContext, event: hooks.Compacted) -> None:
    board.renamed(event.old_session_id, event.session_id)


@plugin.on(hooks.session.close)
def closed(ctx: HookContext, event: hooks.SessionClosing) -> None:
    board.closed(event.session_id)
