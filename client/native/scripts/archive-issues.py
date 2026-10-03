"""Archive issue requirements through actual MCP, omitting credential-bearing material."""
import importlib.util
import re
from pathlib import Path

spec = importlib.util.spec_from_file_location("github_mcp", Path(__file__).with_name("github-mcp.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


def clean(value):
    value = str(value or "")
    value = re.sub(r"(?i)(bearer\s+)[A-Za-z0-9._~-]+", r"\1[REDACTED]", value)
    value = re.sub(r"(?i)(?:gh[pousr]_[A-Za-z0-9_]+|github_pat_[A-Za-z0-9_]+|sk-[A-Za-z0-9_-]{20,})", "[REDACTED]", value)
    value = re.sub(r"(?i)((?:password|token|secret|cookie|authorization|api_key)\s*[=:]\s*)\S+", r"\1[REDACTED]", value)
    value = re.sub(r"(https?://[^\s?#]+)\?[^\s]+", r"\1?[QUERY REDACTED]", value)
    return value


def first(result):
    return result[0] if result else {}


client = module.GitHubMcp()
lines = ["# React/Electron issue requirement archive", "", "Retrieved 2026-10-03 through the official GitHub MCP server. Requirement content and significant comments are preserved below with credential/query redaction. This is a status snapshot; no issue or PR was closed by this export.", ""]
try:
    for number in [17, *range(98, 118)]:
        issue = first(client.call("issue_read", {"owner": module.OWNER, "repo": module.REPO, "issue_number": number, "method": "get"}))
        comments = first(client.call("issue_read", {"owner": module.OWNER, "repo": module.REPO, "issue_number": number, "method": "get_comments", "perPage": 100}))
        category = "DEPLOYMENT / SERVER" if number in (98, 116) else "REQUIREMENT_STILL_VALID / SHARED" if number == 17 else "REQUIREMENT_STILL_VALID (legacy implementation references retained)"
        lines += [f"## #{number} — {clean(issue.get('title'))}", "", f"State: **{issue.get('state')}** · {category} · [GitHub]({issue.get('html_url')})", "", clean(issue.get("body")), ""]
        entries = comments if isinstance(comments, list) else comments.get("comments", []) if isinstance(comments, dict) else []
        for comment in entries:
            lines += [f"Comment {comment.get('id')} ({comment.get('created_at')}):", "", clean(comment.get("body")), ""]
        print(f"Archived #{number}: {issue.get('state')}, {len(entries)} comments", flush=True)
    pr = first(client.call("pull_request_read", {"owner": module.OWNER, "repo": module.REPO, "pullNumber": 118, "method": "get"}))
    files = first(client.call("pull_request_read", {"owner": module.OWNER, "repo": module.REPO, "pullNumber": 118, "method": "get_files", "perPage": 100}))
    paths = [entry.get("filename", "") for entry in files] if isinstance(files, list) else []
    shared = [path for path in paths if path.startswith(("server/", "contracts/", "infra/", ".github/"))]
    lines += ["## PR #118", "", f"State: **{pr.get('state')}**, merged: **{pr.get('merged')}** · [GitHub](https://github.com/socir9/OrbitChat/pull/118)", "", clean(pr.get("title")), "", clean(pr.get("body")), "", "Changed shared/backend paths (first page, not a closure authorization):", "", *[f"- `{path}`" for path in shared], "", "No automatic merge or closure. Recover/review useful shared changes before any legacy disposition.", ""]
finally:
    client.close()
output = Path(__file__).parents[3] / "docs/migration/react-electron-issue-archive.md"
output.write_text("\n".join(lines), encoding="utf-8")
print(f"Wrote {output}")
