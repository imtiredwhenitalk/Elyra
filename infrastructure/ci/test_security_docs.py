"""Check documented desktop paths and CSP against the checked-out sources."""

import json
import re
import unittest
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DESKTOP = ROOT / "apps/desktop"


class PreviewPolicy(HTMLParser):
    content = None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "meta" and attrs.get("http-equiv", "").lower() == "content-security-policy":
            self.content = attrs["content"]


def directives(policy):
    return {entry.strip() for entry in policy.split(";") if entry.strip()}


class SecurityDocs(unittest.TestCase):
    def test_module_paths(self):
        for language in ("en", "ua"):
            doc = ROOT / "docs" / language / "security.md"
            paths = re.findall(r"`(apps/desktop/src-tauri/src/[\w/.-]+\.rs)`", doc.read_text(encoding="utf-8"))
            self.assertTrue(paths, doc)
            for path in paths:
                self.assertTrue((ROOT / path).is_file(), f"{doc}: {path}")

    def test_policy_and_preview(self):
        config = json.loads((DESKTOP / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
        desktop = directives(config["app"]["security"]["csp"])
        preview = PreviewPolicy()
        preview.feed((DESKTOP / "src/index.html").read_text(encoding="utf-8"))
        self.assertIsNotNone(preview.content)
        self.assertIn("frame-ancestors 'none'", desktop)
        self.assertEqual(desktop - {"frame-ancestors 'none'"}, directives(preview.content))
        for language in ("en", "ua"):
            doc = (ROOT / "docs" / language / "security.md").read_text(encoding="utf-8")
            self.assertNotIn("csp: null", doc)
            for rule in ("script-src 'self'", "object-src 'none'", "base-uri 'self'",
                         "form-action 'none'", "frame-ancestors 'none'"):
                self.assertIn(rule, desktop)
                self.assertIn(f"`{rule}`", doc)
