from __future__ import annotations

import re

from orbitchat.core.errors import ApiError


def byte_range(value: str | None, size: int) -> tuple[int, int] | None:
    """Resolve one byte range; ignore unsupported units, syntax and multipart ranges."""
    if value is None or len(value) > 128:
        return None
    match = re.fullmatch(r"bytes=(\d*)-(\d*)", value.strip(), flags=re.ASCII)
    if match is None or not any(match.groups()):
        return None
    first, last = match.groups()
    if first:
        start = int(first)
        end = min(int(last), size - 1) if last else size - 1
    else:
        suffix = int(last)
        start, end = max(0, size - suffix), size - 1
    if size == 0 or start > end or start >= size:
        raise ApiError(
            416,
            "range_not_satisfiable",
            "Requested byte range is unavailable",
            headers={"Content-Range": f"bytes */{size}"},
        )
    return start, end - start + 1
