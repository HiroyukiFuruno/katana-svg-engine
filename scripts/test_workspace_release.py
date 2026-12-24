"""Regression checks for the SVG dependency inherited by Bridge."""

from pathlib import Path
import unittest
from unittest.mock import patch

import workspace_release as release


def manifest(version: str) -> str:
    return f'[package]\nversion = "{version}"\n'


class WorkspaceReleaseTests(unittest.TestCase):
    def check(self, svg: str, bridge: str) -> None:
        base = [manifest("0.4.50"), manifest("0.1.24")]
        current = [manifest(svg), manifest(bridge)]
        with patch.object(release.subprocess, "check_output", side_effect=base), \
             patch.object(Path, "read_text", side_effect=current):
            release.check_release("a" * 40)

    def test_unchanged_pair(self) -> None:
        self.check("0.4.50", "0.1.24")

    def test_release_pair(self) -> None:
        self.check("0.4.51", "0.1.25")

    def test_bridge_correction(self) -> None:
        self.check("0.4.50", "0.1.25")

    def test_reject_reused_bridge(self) -> None:
        with self.assertRaisesRegex(ValueError, "Bump katana-diagram-bridge"):
            self.check("0.4.51", "0.1.24")

    def test_reject_backwards_versions(self) -> None:
        for svg, bridge in [("0.4.9", "0.1.25"), ("0.4.51", "0.1.23")]:
            with self.subTest(svg=svg, bridge=bridge), self.assertRaisesRegex(ValueError, "downgrade"):
                self.check(svg, bridge)
