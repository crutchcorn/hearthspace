"""Verify the search field's real clipboard transport, not injected paste events."""

import contextlib
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from agentlib.canvas_search_clipboard import run
from shell_headless import ROOT, run_shell_session


@contextlib.contextmanager
def isolated_catalog(_directory, _evidence, env, _deadline):
    # The bus has already started with system schema discovery intact. Host app
    # catalogs add unrelated result-window creation to this clipboard workflow.
    env["XDG_DATA_DIRS"] = str(ROOT / "data")
    yield


@unittest.skipUnless(os.environ.get("HEARTHSPACE_E2E") == "1", "set HEARTHSPACE_E2E=1")
class CanvasSearchClipboardTests(unittest.TestCase):
    def test_external_paste_cut_roundtrip_and_unicode_replacement(self):
        with tempfile.TemporaryDirectory(prefix="hs-search-clip-") as temporary:
            directory = Path(temporary)
            root = os.environ.get("HEARTHSPACE_SHELL_EVIDENCE")
            evidence = Path(root) / "search-clipboard" if root else directory
            evidence.mkdir(parents=True, exist_ok=True)
            run_shell_session(
                self,
                directory,
                evidence,
                run,
                "HEARTHSPACE_SEARCH_CLIPBOARD",
                services=isolated_catalog,
                size=(1280, 800),
                scale=1,
            )
