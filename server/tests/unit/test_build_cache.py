"""Narrow static invariants; no services, dependency sync or image builds."""

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class DockerBuildCacheTests(unittest.TestCase):
    def test_source_changes_leave_dependency_layer_cacheable(self):
        for name in ("Dockerfile", "Dockerfile.test"):
            with self.subTest(dockerfile=name):
                content = (ROOT / name).read_text()
                metadata = content.index("COPY pyproject.toml uv.lock README.md LICENSE ./")
                dependencies = content.index("--no-install-project")
                source = content.index("COPY src ./src")
                final_install = content.index("uv sync --frozen", source)
                self.assertLess(metadata, dependencies)
                self.assertLess(dependencies, source)
                self.assertLess(source, final_install)
                self.assertIn("--no-editable", content[final_install:])
                self.assertEqual(content.count("target=/root/.cache/uv"), 2)
                if name == "Dockerfile":
                    self.assertEqual(content.count("--no-dev"), 2)
                    self.assertIn("USER 10001:10001", content)

    def test_context_excludes_local_cache_and_credentials_not_test_sources(self):
        patterns = set((ROOT / ".dockerignore").read_text().splitlines())
        for entry in (".venv", ".env*", "**/__pycache__", ".pytest_cache", "artifacts"):
            self.assertIn(entry, patterns)
        self.assertNotIn("tests", patterns)
        self.assertNotIn("src", patterns)
        self.assertNotIn("migrations", patterns)
        for name in ("pyproject.toml", "uv.lock", "README.md", "LICENSE"):
            self.assertTrue((ROOT / name).is_file())


if __name__ == "__main__":
    unittest.main()
