# Current scope: backend; the previous client inventory was removed on 2026-10-10.

# Third-party notices and license inventory

Inventory date: 2026-07-13; license-transition refresh 2026-12-14. Flint (formerly OrbitChat) is
licensed under the **GNU Affero General Public License v3 (AGPL-3.0)**; that project license does
not replace or restrict the licenses of third-party software.

Targeted refresh (2026-09-08): the js-yaml, brace-expansion, undici, tar and aiohttp
rows were re-derived from the current lockfiles and installed Python distribution
metadata. Other rows and inventory totals retain the dated original inventory scope above.

Do not remove third-party copyright, license, attribution, NOTICE, or source-offer material from
source archives, containers, installers, or unpacked applications. Notices and
the license material installed by Debian, Alpine, Python, and npm must remain intact in distributed
artifacts.

## Release-blocking review findings

- `minio/minio` and `minio/mc` are governed by AGPL-3.0, the same license family as this project.
  They run as separate, unmodified upstream containers; their notices and corresponding-source
  offer obligations must still be preserved in any distribution.
- Redis 8 is offered under a choice of RSALv2, SSPLv1, or AGPLv3. The project must record the chosen
  license and compliance path, replace Redis with a reviewed compatible implementation, or obtain
  suitable commercial terms before release.
- Debian and Alpine base/runtime packages include GPL and LGPL components. These do not relicense
  OrbitChat merely because they are separate programs or system libraries, but redistribution can
  require preservation of notices, relinking rights for LGPL components, and corresponding source
  or a valid source offer for GPL-covered binaries.

These are release blockers pending qualified legal review; this file is an engineering inventory,
not legal advice.

Primary upstream references:

- [MinIO server](https://github.com/minio/minio) and
  [MinIO Client](https://github.com/minio/mc)
- [Redis 8 license](https://github.com/redis/redis/blob/unstable/LICENSE.txt)
- [LiveKit server](https://github.com/livekit/livekit) (Apache-2.0)
- [PostgreSQL license](https://www.postgresql.org/about/licence/)

## Inventory method and result

- `server/uv.lock`: 102 third-party Python distributions; 101 are installed in the Linux test image
  and the Windows-only `colorama==0.4.6` entry is included from its BSD-3-Clause project metadata.
  No third-party license metadata is missing. License families are permissive/attribution, PSF, or
  MPL-2.0. `certifi` is the only MPL-2.0 Python distribution; no Python strong-copyleft library was
  found.
- Docker Scout 1.22.0 generated SPDX JSON for the exact local backend runtime,
  PostgreSQL, Redis, MinIO, MinIO Client, and LiveKit images. Reports are retained locally under
  ignored `artifacts/license-review/`; the language-package tables below are the reviewable tracked
  inventory derived from the backend lockfile and installed distribution metadata.

## Python packages

| Package | Version | Declared license |
| --- | --- | --- |
| aiohappyeyeballs | 2.7.1 | PSF-2.0 |
| aiohttp | 3.14.3 | Apache-2.0 AND MIT |
| aiosignal | 1.4.0 | Apache 2.0 |
| alembic | 1.18.5 | MIT |
| annotated-doc | 0.0.4 | MIT |
| annotated-types | 0.7.0 | License :: OSI Approved :: MIT License |
| anyio | 4.14.2 | MIT |
| argon2-cffi | 25.1.0 | MIT |
| argon2-cffi-bindings | 25.1.0 | MIT |
| asyncpg | 0.31.0 | Apache-2.0 |
| attrs | 26.1.0 | MIT |
| boolean.py | 5.0 | BSD-2-Clause |
| CacheControl | 0.14.4 | Apache-2.0 |
| certifi | 2026.6.17 | MPL-2.0 |
| cffi | 2.1.0 | MIT-0 |
| charset-normalizer | 3.4.9 | MIT |
| click | 8.4.2 | BSD-3-Clause |
| colorama | 0.4.6 | BSD-3-Clause |
| coverage | 7.15.1 | Apache-2.0 |
| cyclonedx-python-lib | 11.11.0 | Apache-2.0 |
| defusedxml | 0.7.1 | PSFL |
| dnspython | 2.8.0 | ISC |
| email-validator | 2.3.0 | Unlicense |
| fastapi | 0.138.2 | MIT |
| filelock | 3.29.7 | MIT |
| filetype | 1.2.0 | MIT |
| frozenlist | 1.8.0 | Apache-2.0 |
| greenlet | 3.5.3 | MIT AND PSF-2.0 |
| h11 | 0.16.0 | MIT |
| httpcore2 | 2.5.0 | BSD-3-Clause |
| httptools | 0.8.0 | MIT |
| httpx2 | 2.5.0 | BSD-3-Clause |
| idna | 3.18 | BSD-3-Clause |
| iniconfig | 2.3.0 | MIT |
| jsonschema | 4.26.0 | MIT |
| jsonschema-path | 0.5.0 | Apache-2.0 |
| jsonschema-specifications | 2025.9.1 | MIT |
| lazy-object-proxy | 1.12.0 | BSD-2-Clause |
| license-expression | 30.4.4 | Apache-2.0 |
| livekit-api | 1.2.0 | Apache-2.0 |
| livekit-protocol | 1.1.19 | Apache-2.0 |
| Mako | 1.3.12 | MIT |
| markdown-it-py | 4.2.0 | License :: OSI Approved :: MIT License |
| MarkupSafe | 3.0.3 | BSD-3-Clause |
| mdurl | 0.1.2 | License :: OSI Approved :: MIT License |
| minio | 7.2.20 | Apache-2.0 |
| msgpack | 1.2.1 | Apache-2.0 |
| multidict | 6.7.1 | Apache License 2.0 |
| nodeenv | 1.10.0 | BSD |
| nodejs-wheel-binaries | 24.16.0 | License :: OSI Approved :: MIT License |
| openapi-schema-validator | 0.9.0 | BSD-3-Clause |
| openapi-spec-validator | 0.9.0 | Apache-2.0 |
| packageurl-python | 0.17.6 | MIT |
| packaging | 26.2 | Apache-2.0 OR BSD-2-Clause |
| pathable | 0.6.0 | Apache-2.0 |
| pip | 26.1.2 | MIT |
| pip_audit | 2.10.1 | License :: OSI Approved :: Apache Software License |
| pip-api | 0.0.34 | License :: OSI Approved :: Apache Software License |
| pip-requirements-parser | 32.0.1 | MIT |
| platformdirs | 4.10.0 | MIT |
| pluggy | 1.6.0 | MIT |
| propcache | 0.5.2 | Apache-2.0 |
| protobuf | 7.35.1 | 3-Clause BSD License |
| py-serializable | 2.1.0 | Apache-2.0 |
| pycparser | 3.0 | BSD-3-Clause |
| pycryptodome | 3.23.0 | BSD, Public Domain |
| pydantic | 2.13.4 | MIT |
| pydantic_core | 2.46.4 | MIT |
| pydantic-settings | 2.14.2 | MIT |
| Pygments | 2.20.0 | BSD-2-Clause |
| PyJWT | 2.13.0 | MIT |
| pyparsing | 3.3.2 | MIT |
| pyright | 1.1.411 | MIT |
| pytest | 9.1.1 | MIT |
| pytest-asyncio | 1.4.0 | Apache-2.0 |
| pytest-cov | 7.1.0 | MIT |
| python-dotenv | 1.2.2 | BSD-3-Clause |
| python-multipart | 0.0.32 | Apache-2.0 |
| PyYAML | 6.0.3 | MIT |
| redis | 8.0.1 | MIT |
| referencing | 0.37.0 | MIT |
| requests | 2.34.2 | Apache-2.0 |
| rfc3339-validator | 0.1.4 | MIT license |
| rich | 15.0.0 | MIT |
| rpds-py | 2026.6.3 | MIT |
| ruff | 0.15.21 | MIT |
| six | 1.17.0 | MIT |
| sortedcontainers | 2.4.0 | Apache 2.0 |
| SQLAlchemy | 2.0.51 | MIT |
| starlette | 1.3.1 | BSD-3-Clause |
| tomli | 2.4.1 | MIT |
| tomli_w | 1.2.0 | License :: OSI Approved :: MIT License |
| truststore | 0.10.4 | MIT |
| types-protobuf | 7.34.1.20260518 | Apache-2.0 |
| typing_extensions | 4.16.0 | PSF-2.0 |
| typing-inspection | 0.4.2 | MIT |
| urllib3 | 2.7.0 | MIT |
| uvicorn | 0.51.0 | BSD-3-Clause |
| uvloop | 0.22.1 | MIT License |
| watchfiles | 1.2.0 | MIT |
| websockets | 16.1 | BSD-3-Clause |
| yarl | 1.24.2 | Apache-2.0 |
