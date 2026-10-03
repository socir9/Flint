"""Run the official GitHub MCP server with transient Git credential-helper auth.

No credentials are written to disk, printed, or stored in MCP configuration.
Repository calls are restricted to OrbitChat; merge/review/closure tools are excluded.
"""
import argparse
import json
import os
import subprocess
import sys

OWNER = "socir9"
REPO = "OrbitChat"
IMAGE = "ghcr.io/github/github-mcp-server@sha256:7aaeeec9ae4fe9a736d100c1ff0798f3c219b5009e05f5d3945fcacb13cc196b"
ALLOWED_TOOLS = {"issue_read", "issue_write", "search_issues", "search_pull_requests", "list_pull_requests", "pull_request_read", "create_pull_request", "update_pull_request", "actions_list", "actions_get", "get_job_logs"}


class GitHubMcp:
    def __init__(self):
        credential = subprocess.run(
            ["git", "-c", "credential.interactive=never", "credential", "fill"],
            input="protocol=https\nhost=github.com\n\n", text=True,
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True,
        )
        values = dict(line.split("=", 1) for line in credential.stdout.splitlines() if "=" in line)
        token = values.get("password")
        if not token:
            raise RuntimeError("Git credential helper has no GitHub credential")
        environment = os.environ.copy()
        environment.update(GITHUB_PERSONAL_ACCESS_TOKEN=token, DISABLE_TELEMETRY="1", GITHUB_TOOLSETS="repos,issues,pull_requests,actions")
        self.process = subprocess.Popen(
            ["docker", "run", "--rm", "-i", "-e", "GITHUB_PERSONAL_ACCESS_TOKEN",
             "-e", "DISABLE_TELEMETRY", "-e", "GITHUB_TOOLSETS", IMAGE], env=environment,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            text=True, encoding="utf-8", bufsize=1,
        )
        self.next_id = 0
        self.request("initialize", {"protocolVersion": "2025-03-26", "capabilities": {},
                                    "clientInfo": {"name": "orbitchat-migration", "version": "1"}})
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        self.process.stdin.flush()

    def request(self, method, params):
        self.next_id += 1
        request_id = self.next_id
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": request_id,
                                            "method": method, "params": params}) + "\n")
        self.process.stdin.flush()
        for line in self.process.stdout:
            response = json.loads(line)
            if response.get("id") == request_id:
                if "error" in response:
                    raise RuntimeError("Official MCP request failed")
                return response["result"]
        raise RuntimeError("Official MCP server exited before responding")

    def call(self, name, arguments):
        if name not in ALLOWED_TOOLS:
            raise ValueError("Tool is outside the migration allowlist")
        if name == "issue_write" and arguments.get("state") == "closed":
            raise ValueError("This checkpoint does not close historical issues")
        if arguments.get("owner", OWNER) != OWNER or arguments.get("repo", REPO) != REPO:
            raise ValueError("Only the authorized OrbitChat repository is allowed")
        result = self.request("tools/call", {"name": name, "arguments": arguments})
        if result.get("isError"):
            raise RuntimeError("Official MCP tool returned an error")
        blocks = [item["text"] for item in result.get("content", []) if item.get("type") == "text"]
        return [json.loads(block) if block.lstrip().startswith(("{", "[")) else block for block in blocks]

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=10)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("tool")
    parser.add_argument("arguments", nargs="?", default="{}")
    parser.add_argument("--arguments-file")
    parser.add_argument("--output")
    args = parser.parse_args()
    arguments = json.loads(open(args.arguments_file, encoding="utf-8").read()
                           if args.arguments_file else args.arguments)
    client = GitHubMcp()
    try:
        result = client.request("tools/list", {}) if args.tool == "list-tools" else client.call(args.tool, arguments)
        encoded = json.dumps(result, ensure_ascii=False, indent=2)
        if args.output:
            with open(args.output, "w", encoding="utf-8") as file:
                file.write(encoded)
            print("Official GitHub MCP response saved")
        else:
            print(encoded)
    finally:
        client.close()


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        # No server payload, environment, credential, or raw transport trace.
        print(f"GitHub MCP bridge failed ({type(error).__name__})", file=sys.stderr)
        sys.exit(1)
