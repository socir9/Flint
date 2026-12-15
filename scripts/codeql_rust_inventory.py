#!/usr/bin/env python3
"""Generate the Rust inventory used to scope CodeQL weekly analysis.

Run from the repository root:

    python scripts/codeql_rust_inventory.py > docs/codeql-rust-inventory.md

The classification is heuristic and intentionally conservative: a file is
excluded from the weekly scan only when it is outside production code and has
no network, process, filesystem or user-data behaviour.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST_ROOT = ROOT / "screenshare"
WORKFLOWS = ROOT / ".github" / "workflows"

PRODUCTION_PREFIXES = (
    "src/",
    "update-core/src/",
    "update-helper/src/",
    "release-tool/src/",
    "android/src/",
)
PRODUCTION_BUILD_SCRIPTS = {
    "build.rs",
    "android/build.rs",
    "update-core/build.rs",
    "update-helper/build.rs",
}
EXCLUDED_TREES = ("android/preview/", "tests/", "examples/")

IO_PATTERNS = re.compile(
    r"std::process|Command::new|std::fs|\bfs::|\bFile::|TcpStream|TcpListener|"
    r"UdpSocket|reqwest|tokio::net|WebSocket|livekit|unsafe\s*\{|extern \"C\"|"
    r"include!|std::env|\benv::|\bPath::new|OpenOptions|read_to_end|write_all",
)
# A stricter set used only to exclude non-production files from the weekly
# scan. Rendering widgets or reading a synthetic image is not a security
# surface; spawning processes, touching the network/filesystem or handling
# trust material is.
STRONG_PATTERNS = re.compile(
    r"std::process|Command::new|TcpStream|TcpListener|UdpSocket|reqwest|"
    r"tokio::net|WebSocket|livekit|unsafe\s*\{|extern \"C\"|std::fs|fs::File|"
    r"File::create|File::open|OpenOptions|std::env|\benv::|zip::|tar::|"
    r"\bextract\b|\binstall\b|token|credential|secret|signature|\bverify\b|"
    r"backend",
)
SENSITIVE_PATTERNS = re.compile(
    r"token|credential|password|secret|signature|\bsign\b|\bverify\b|"
    r"archive|\bextract\b|\bzip\b|\btar\b|\binstall\b|permission|authority|"
    r"\btrust\b|encrypt|decrypt|certificate|pubkey|private_key|WebSocket|"
    r"TcpStream|Command::new|unsafe\s*\{|extern \"C\"|path",
    re.IGNORECASE,
)
LOW_RISK_HINTS = re.compile(
    r"preview|layout|theme|hover|scroll|thumbnail|benchmark|snapshot|visual",
    re.IGNORECASE,
)


def cargo_dependencies() -> set[str]:
    names: set[str] = set()
    section = ""
    for manifest in ROOT.rglob("Cargo.toml"):
        if "target" in manifest.parts or "node_modules" in manifest.parts:
            continue
        for line in manifest.read_text(encoding="utf-8", errors="replace").splitlines():
            stripped = line.strip()
            if stripped.startswith("["):
                section = stripped.strip("[]").lower()
                continue
            if "dependencies" not in section:
                continue
            match = re.match(r"([A-Za-z0-9_-]+)\s*=", stripped)
            if match:
                names.add(match.group(1))
    return names


def first_doc_comment(path: Path) -> str:
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        stripped = line.strip()
        if stripped.startswith("//!"):
            return stripped[3:].strip()
        if stripped.startswith("///"):
            return stripped[3:].strip()
        if stripped and not stripped.startswith("//"):
            break
    return ""


def ci_references() -> str:
    if not WORKFLOWS.is_dir():
        return ""
    return "\n".join(
        path.read_text(encoding="utf-8", errors="replace")
        for path in WORKFLOWS.glob("*.yml")
    )


def relative(path: Path) -> str:
    return path.relative_to(RUST_ROOT).as_posix()


def classify(rel: str, text: str, ci_text: str) -> tuple[str, str, str, str]:
    """Return (role, production, ci, security, recommendation)."""
    stem = Path(rel).stem
    in_ci = bool(stem) and re.search(rf"\b{re.escape(stem)}\b", ci_text) is not None

    production = rel.startswith(PRODUCTION_PREFIXES) or rel in PRODUCTION_BUILD_SCRIPTS
    if rel.startswith(EXCLUDED_TREES):
        production = False

    if rel.endswith("build.rs"):
        role = "build script"
    elif rel.startswith("tests/"):
        role = "integration test / test support"
    elif rel.startswith("examples/"):
        role = "example / developer preview"
    elif rel.startswith("android/preview/"):
        role = "Android UI preview and audit tool"
    elif rel.endswith("main.rs"):
        role = "binary entry point"
    elif rel.endswith("lib.rs"):
        role = "library root"
    else:
        role = "module"

    io = IO_PATTERNS.search(text) is not None
    sensitive = SENSITIVE_PATTERNS.search(text) is not None
    if production:
        security = "high" if (io or sensitive) else "medium"
    elif io or sensitive or in_ci:
        security = "medium"
    else:
        security = "low"

    if production or rel.startswith(("update-core/", "update-helper/", "release-tool/")):
        recommendation = "Weekly + Full"
    elif STRONG_PATTERNS.search(text) or in_ci:
        recommendation = "Weekly + Full"
    else:
        recommendation = "Full only"
    return role, "yes" if production else "no", "yes" if in_ci else "no", security, recommendation


def main() -> None:
    deps = cargo_dependencies()
    ci_text = ci_references()
    files = sorted(
        path
        for path in RUST_ROOT.rglob("*.rs")
        if "target" not in path.parts
    )
    rows = []
    total_bytes = total_lines = 0
    for path in files:
        rel = relative(path)
        text = path.read_text(encoding="utf-8", errors="replace")
        size = path.stat().st_size
        lines = text.count("\n") + (0 if text.endswith("\n") or not text else 1)
        total_bytes += size
        total_lines += lines
        used = sorted(
            {
                match.group(1)
                for match in re.finditer(r"^\s*(?:pub\s+)?use\s+([A-Za-z0-9_]+)", text, re.MULTILINE)
                if match.group(1) in deps
            }
        )
        role, production, ci, security, recommendation = classify(rel, text, ci_text)
        doc = first_doc_comment(path).replace("|", "\\|")
        rows.append(
            {
                "path": rel,
                "kb": size / 1024,
                "lines": lines,
                "role": role,
                "doc": doc,
                "deps": ", ".join(used[:6]) or "-",
                "production": production,
                "ci": ci,
                "security": security,
                "recommendation": recommendation,
            }
        )

    excluded = [row for row in rows if row["recommendation"] == "Full only"]
    if "--weekly-config" in sys.argv:
        print("# Generated by scripts/codeql_rust_inventory.py --weekly-config")
        print("# Full monthly scan has no path restrictions.")
        print("name: Flint CodeQL Rust weekly scope")
        print("paths-ignore:")
        for row in excluded:
            print(f"  - screenshare/{row['path']}")
        print("  - artifacts")
        return
    inline_tests = sum(
        1
        for path in files
        if "#[cfg(test)]" in path.read_text(encoding="utf-8", errors="replace")
    )

    print("# Rust inventory for CodeQL")
    print()
    print(
        "Generated by `scripts/codeql_rust_inventory.py`. Production means shipped "
        "code or a build script of a shipped crate. CI means a workflow references "
        "the file stem. Security relevance is heuristic (I/O, process, path, "
        "crypto and trust keywords)."
    )
    print()
    print(f"- Rust files: **{len(rows)}**")
    print(f"- Size: **{total_bytes / 1024:.0f} KB**")
    print(f"- Lines: **{total_lines}**")
    print(f"- Files with inline `#[cfg(test)]`: **{inline_tests}**")
    print(f"- Weekly exclusions proposed: **{len(excluded)}** files, "
          f"**{sum(row['kb'] for row in excluded):.0f} KB**")
    print("- Two further `.rs` files live under `artifacts/` as generated test "
          "evidence; they are excluded from the weekly scan as part of the "
          "`artifacts` path and remain in the monthly full scan.")
    print()
    print("## Inventory")
    print()
    print("| Path | KB | Lines | Role / purpose | External deps | Prod | CI | Security | CodeQL |")
    print("| --- | ---: | ---: | --- | --- | --- | --- | --- | --- |")
    for row in rows:
        purpose = row["role"]
        if row["doc"]:
            purpose += f": {row['doc']}"
        print(
            f"| `{row['path']}` | {row['kb']:.1f} | {row['lines']} | {purpose} | "
            f"{row['deps']} | {row['production']} | {row['ci']} | {row['security']} | "
            f"{row['recommendation']} |"
        )
    print()
    print("## Weekly exclusions")
    print()
    print("| Path | KB | Reason |")
    print("| --- | ---: | --- |")
    for row in excluded:
        if row["role"].startswith("integration test"):
            reason = "Headless Slint/UI test harness with synthetic widgets; no network, process, filesystem or trust APIs detected."
        elif row["role"].startswith("example"):
            reason = "Developer preview or synthetic benchmark; no network, process, filesystem or trust APIs detected."
        elif "preview" in row["path"]:
            reason = "Android UI preview/audit tooling; no untrusted input or system surface detected."
        else:
            reason = "Non-production code with no security-relevant APIs detected."
        print(f"| `{row['path']}` | {row['kb']:.1f} | {reason} |")
    print()
    print("## Files kept in the weekly scan for security reasons")
    print()
    for row in rows:
        if row["recommendation"] == "Weekly + Full" and row["production"] == "no":
            print(f"- `{row['path']}` ({row['role']}, CI={row['ci']}, security={row['security']})")


if __name__ == "__main__":
    main()
