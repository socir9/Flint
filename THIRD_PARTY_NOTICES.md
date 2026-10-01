# Third-party notices and license inventory

Inventory date: 2026-07-13. OrbitChat is **Proprietary — All Rights Reserved**, but that project
license does not replace or restrict the licenses of third-party software.

Targeted refresh (2026-09-08): the js-yaml, brace-expansion, undici, tar and aiohttp
rows were re-derived from the current lockfiles and installed Python distribution
metadata. The separate contract-generator lock also resolves js-yaml 4.3.2 (MIT).
Other rows and inventory totals retain the dated original inventory scope above.

Targeted addition (2026-10-01, issue #101): `fix-webm-duration@1.0.6` is an exact-pinned
runtime dependency, declared MIT in the installed package and lockfile. It supplies the
WebM Duration metadata missing from Chromium MediaRecorder output; backend validation
remains strict. The package license and attribution are reproduced below. The original
inventory totals above have not been re-audited for this addition.

### fix-webm-duration 1.0.6

Upstream: https://github.com/yusitnikov/fix-webm-duration

The MIT license

Copyright (c) 2018 Yury Sitnikov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

Do not remove third-party copyright, license, attribution, NOTICE, or source-offer material from
source archives, containers, installers, or unpacked applications. Electron/Chromium notices and
the license material installed by Debian, Alpine, Python, and npm must remain intact in distributed
artifacts.

## Release-blocking review findings

- `minio/minio` and `minio/mc` are governed by AGPL-3.0. The project currently starts the pinned
  upstream containers without source modification, but a proprietary distribution or hosted
  service still requires documented legal approval, replacement with a compatible service, or an
  appropriate commercial license.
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

- `client/package-lock.json`: 640 unique third-party name/version pairs; every entry declares a
  license. License families are MIT (499), ISC (42), Apache-2.0 (34), BSD-2-Clause (15),
  BSD-3-Clause (16), MPL-2.0 (13), BlueOak-1.0.0 (9), and 10 other permissive/attribution or
  dual-license expressions. The MPL entries are file-level copyleft; no npm strong-copyleft
  library was found.
- `server/uv.lock`: 102 third-party Python distributions; 101 are installed in the Linux test image
  and the Windows-only `colorama==0.4.6` entry is included from its BSD-3-Clause project metadata.
  No third-party license metadata is missing. License families are permissive/attribution, PSF, or
  MPL-2.0. `certifi` is the only MPL-2.0 Python distribution; no Python strong-copyleft library was
  found.
- Docker Scout 1.22.0 generated SPDX JSON for the exact local backend runtime, client build image,
  PostgreSQL, Redis, MinIO, MinIO Client, and LiveKit images. Reports are retained locally under
  ignored `artifacts/license-review/`; the language-package tables below are the reviewable tracked
  inventory derived from the two committed lockfiles and installed distribution metadata.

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

## npm packages

| Package | Version | Declared license | Scope |
| --- | --- | --- | --- |
| @adobe/css-tools | 4.5.0 | MIT | Development |
| @asamuzakjp/css-color | 5.1.11 | MIT | Development |
| @asamuzakjp/dom-selector | 7.1.1 | MIT | Development |
| @asamuzakjp/generational-cache | 1.0.1 | MIT | Development |
| @asamuzakjp/nwsapi | 2.3.9 | MIT | Development |
| @babel/code-frame | 7.29.7 | MIT | Development |
| @babel/compat-data | 7.29.7 | MIT | Development |
| @babel/core | 7.29.7 | MIT | Development |
| @babel/generator | 7.29.7 | MIT | Development |
| @babel/helper-compilation-targets | 7.29.7 | MIT | Development |
| @babel/helper-globals | 7.29.7 | MIT | Development |
| @babel/helper-module-imports | 7.29.7 | MIT | Development |
| @babel/helper-module-transforms | 7.29.7 | MIT | Development |
| @babel/helper-string-parser | 7.29.7 | MIT | Development |
| @babel/helper-validator-identifier | 7.29.7 | MIT | Development |
| @babel/helper-validator-option | 7.29.7 | MIT | Development |
| @babel/helpers | 7.29.7 | MIT | Development |
| @babel/parser | 7.29.7 | MIT | Development |
| @babel/runtime | 7.29.7 | MIT | Development |
| @babel/template | 7.29.7 | MIT | Development |
| @babel/traverse | 7.29.7 | MIT | Development |
| @babel/types | 7.29.7 | MIT | Development |
| @bcoe/v8-coverage | 1.0.2 | MIT | Development |
| @bramus/specificity | 2.4.2 | MIT | Development |
| @bufbuild/protobuf | 1.10.1 | (Apache-2.0 AND BSD-3-Clause) | Runtime |
| @csstools/color-helpers | 6.1.0 | MIT-0 | Development |
| @csstools/css-calc | 3.2.1 | MIT | Development |
| @csstools/css-color-parser | 4.1.9 | MIT | Development |
| @csstools/css-parser-algorithms | 4.0.0 | MIT | Development |
| @csstools/css-syntax-patches-for-csstree | 1.1.6 | MIT-0 | Development |
| @csstools/css-tokenizer | 4.0.0 | MIT | Development |
| @electron-internal/extract-zip | 1.0.4 | BSD-2-Clause | Development |
| @electron/asar | 3.4.1 | MIT | Development |
| @electron/fuses | 1.8.0 | MIT | Development |
| @electron/get | 3.1.0 | MIT | Development |
| @electron/get | 5.0.0 | MIT | Development |
| @electron/notarize | 2.5.0 | MIT | Development |
| @electron/osx-sign | 1.3.3 | BSD-2-Clause | Development |
| @electron/rebuild | 4.2.0 | MIT | Development |
| @electron/universal | 2.0.3 | MIT | Development |
| @electron/windows-sign | 1.2.2 | BSD-2-Clause | Development |
| @emnapi/core | 1.11.1 | MIT | Development |
| @emnapi/runtime | 1.11.1 | MIT | Development |
| @emnapi/wasi-threads | 1.2.2 | MIT | Development |
| @eslint-community/eslint-utils | 4.9.1 | MIT | Development |
| @eslint-community/regexpp | 4.12.2 | MIT | Development |
| @eslint/config-array | 0.21.2 | Apache-2.0 | Development |
| @eslint/config-helpers | 0.4.2 | Apache-2.0 | Development |
| @eslint/core | 0.17.0 | Apache-2.0 | Development |
| @eslint/eslintrc | 3.3.6 | MIT | Development |
| @eslint/js | 9.39.5 | MIT | Development |
| @eslint/object-schema | 2.1.7 | Apache-2.0 | Development |
| @eslint/plugin-kit | 0.4.1 | Apache-2.0 | Development |
| @exodus/bytes | 1.15.1 | MIT | Development |
| @humanfs/core | 0.19.2 | Apache-2.0 | Development |
| @humanfs/node | 0.16.8 | Apache-2.0 | Development |
| @humanfs/types | 0.15.0 | Apache-2.0 | Development |
| @humanwhocodes/module-importer | 1.0.1 | Apache-2.0 | Development |
| @humanwhocodes/retry | 0.4.3 | Apache-2.0 | Development |
| @isaacs/fs-minipass | 4.0.1 | ISC | Development |
| @jridgewell/gen-mapping | 0.3.13 | MIT | Development |
| @jridgewell/remapping | 2.3.5 | MIT | Development |
| @jridgewell/resolve-uri | 3.1.2 | MIT | Development |
| @jridgewell/sourcemap-codec | 1.5.5 | MIT | Development |
| @jridgewell/trace-mapping | 0.3.31 | MIT | Development |
| @livekit/mutex | 1.1.1 | Apache-2.0 | Runtime |
| @livekit/protocol | 1.46.6 | Apache-2.0 | Runtime |
| @malept/cross-spawn-promise | 2.0.0 | Apache-2.0 | Development |
| @malept/flatpak-bundler | 0.4.0 | MIT | Development |
| @napi-rs/wasm-runtime | 1.1.6 | MIT | Development |
| @noble/hashes | 1.4.0 | MIT | Development |
| @noble/hashes | 2.2.0 | MIT | Development |
| @oxc-project/types | 0.139.0 | MIT | Development |
| @peculiar/asn1-schema | 2.8.0 | MIT | Development |
| @peculiar/json-schema | 1.1.12 | MIT | Development |
| @peculiar/utils | 2.0.3 | MIT | Development |
| @peculiar/webcrypto | 1.7.1 | MIT | Development |
| @playwright/test | 1.61.1 | Apache-2.0 | Development |
| @rolldown/binding-android-arm64 | 1.1.5 | MIT | Development |
| @rolldown/binding-darwin-arm64 | 1.1.5 | MIT | Development |
| @rolldown/binding-darwin-x64 | 1.1.5 | MIT | Development |
| @rolldown/binding-freebsd-x64 | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-arm-gnueabihf | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-arm64-gnu | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-arm64-musl | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-ppc64-gnu | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-s390x-gnu | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-x64-gnu | 1.1.5 | MIT | Development |
| @rolldown/binding-linux-x64-musl | 1.1.5 | MIT | Development |
| @rolldown/binding-openharmony-arm64 | 1.1.5 | MIT | Development |
| @rolldown/binding-wasm32-wasi | 1.1.5 | MIT | Development |
| @rolldown/binding-win32-arm64-msvc | 1.1.5 | MIT | Development |
| @rolldown/binding-win32-x64-msvc | 1.1.5 | MIT | Development |
| @rolldown/pluginutils | 1.0.1 | MIT | Development |
| @sindresorhus/is | 4.6.0 | MIT | Development |
| @standard-schema/spec | 1.1.0 | MIT | Development |
| @szmarczak/http-timer | 4.0.6 | MIT | Development |
| @tanstack/query-core | 5.101.2 | MIT | Runtime |
| @tanstack/react-query | 5.101.2 | MIT | Runtime |
| @tanstack/react-virtual | 3.14.6 | MIT | Runtime |
| @tanstack/virtual-core | 3.17.4 | MIT | Runtime |
| @testing-library/dom | 10.4.1 | MIT | Development |
| @testing-library/jest-dom | 6.9.1 | MIT | Development |
| @testing-library/react | 16.3.2 | MIT | Development |
| @testing-library/user-event | 14.6.1 | MIT | Development |
| @tybys/wasm-util | 0.10.3 | MIT | Development |
| @types/aria-query | 5.0.4 | MIT | Development |
| @types/cacheable-request | 6.0.3 | MIT | Development |
| @types/chai | 5.2.3 | MIT | Development |
| @types/debug | 4.1.13 | MIT | Development |
| @types/deep-eql | 4.0.2 | MIT | Development |
| @types/dom-mediacapture-record | 1.0.22 | MIT | Runtime |
| @types/estree | 1.0.9 | MIT | Development |
| @types/fs-extra | 9.0.13 | MIT | Development |
| @types/http-cache-semantics | 4.2.0 | MIT | Development |
| @types/json-schema | 7.0.15 | MIT | Development |
| @types/keyv | 3.1.4 | MIT | Development |
| @types/ms | 2.1.0 | MIT | Development |
| @types/node | 22.20.1 | MIT | Development |
| @types/node | 24.13.3 | MIT | Development |
| @types/react | 19.2.17 | MIT | Runtime |
| @types/react-dom | 19.2.3 | MIT | Development |
| @types/responselike | 1.0.3 | MIT | Development |
| @typescript-eslint/eslint-plugin | 8.63.0 | MIT | Development |
| @typescript-eslint/parser | 8.63.0 | MIT | Development |
| @typescript-eslint/project-service | 8.63.0 | MIT | Development |
| @typescript-eslint/scope-manager | 8.63.0 | MIT | Development |
| @typescript-eslint/tsconfig-utils | 8.63.0 | MIT | Development |
| @typescript-eslint/type-utils | 8.63.0 | MIT | Development |
| @typescript-eslint/types | 8.63.0 | MIT | Development |
| @typescript-eslint/typescript-estree | 8.63.0 | MIT | Development |
| @typescript-eslint/utils | 8.63.0 | MIT | Development |
| @typescript-eslint/visitor-keys | 8.63.0 | MIT | Development |
| @vitejs/plugin-react | 6.0.3 | MIT | Development |
| @vitest/coverage-v8 | 4.1.10 | MIT | Development |
| @vitest/expect | 4.1.10 | MIT | Development |
| @vitest/mocker | 4.1.10 | MIT | Development |
| @vitest/pretty-format | 4.1.10 | MIT | Development |
| @vitest/runner | 4.1.10 | MIT | Development |
| @vitest/snapshot | 4.1.10 | MIT | Development |
| @vitest/spy | 4.1.10 | MIT | Development |
| @vitest/utils | 4.1.10 | MIT | Development |
| @xmldom/xmldom | 0.8.13 | MIT | Development |
| abbrev | 4.0.0 | ISC | Development |
| acorn | 8.17.0 | MIT | Development |
| acorn-jsx | 5.3.2 | MIT | Development |
| agent-base | 7.1.4 | MIT | Development |
| ajv | 6.15.0 | MIT | Development |
| ajv | 8.20.0 | MIT | Development |
| ansi-regex | 5.0.1 | MIT | Development |
| ansi-styles | 4.3.0 | MIT | Development |
| ansi-styles | 5.2.0 | MIT | Development |
| app-builder-lib | 26.15.3 | MIT | Development |
| argparse | 2.0.1 | Python-2.0 | Development |
| aria-query | 5.3.0 | Apache-2.0 | Development |
| aria-query | 5.3.2 | Apache-2.0 | Development |
| array-buffer-byte-length | 1.0.2 | MIT | Development |
| array-includes | 3.1.9 | MIT | Development |
| array.prototype.flat | 1.3.3 | MIT | Development |
| array.prototype.flatmap | 1.3.3 | MIT | Development |
| arraybuffer.prototype.slice | 1.0.4 | MIT | Development |
| asn1js | 3.0.10 | BSD-3-Clause | Development |
| assertion-error | 2.0.1 | MIT | Development |
| ast-types-flow | 0.0.8 | MIT | Development |
| ast-v8-to-istanbul | 1.0.4 | MIT | Development |
| async | 3.2.6 | MIT | Development |
| async-exit-hook | 2.0.1 | MIT | Development |
| async-function | 1.0.0 | MIT | Development |
| asynckit | 0.4.0 | MIT | Development |
| at-least-node | 1.0.0 | ISC | Development |
| available-typed-arrays | 1.0.7 | MIT | Development |
| aws4 | 1.13.2 | MIT | Development |
| axe-core | 4.12.1 | MPL-2.0 | Development |
| axobject-query | 4.1.0 | Apache-2.0 | Development |
| balanced-match | 1.0.2 | MIT | Development |
| balanced-match | 4.0.4 | MIT | Development |
| base64-js | 1.5.1 | MIT | Development |
| baseline-browser-mapping | 2.10.43 | Apache-2.0 | Development |
| bidi-js | 1.0.3 | MIT | Development |
| bluebird | 3.7.2 | MIT | Development |
| boolean | 3.2.0 | MIT | Development |
| brace-expansion | 1.1.18 | MIT | Development |
| brace-expansion | 2.1.4 | MIT | Development |
| brace-expansion | 5.0.9 | MIT | Development |
| browserslist | 4.28.6 | MIT | Development |
| buffer-from | 1.1.2 | MIT | Development |
| builder-util | 26.15.3 | MIT | Development |
| builder-util-runtime | 9.7.0 | MIT | Development |
| bytestreamjs | 2.0.1 | BSD-3-Clause | Development |
| cacheable-lookup | 5.0.4 | MIT | Development |
| cacheable-request | 7.0.4 | MIT | Development |
| call-bind | 1.0.9 | MIT | Development |
| call-bind-apply-helpers | 1.0.2 | MIT | Development |
| call-bound | 1.0.4 | MIT | Development |
| callsites | 3.1.0 | MIT | Development |
| caniuse-lite | 1.0.30001805 | CC-BY-4.0 | Development |
| chai | 6.2.2 | MIT | Development |
| chalk | 4.1.2 | MIT | Development |
| chownr | 3.0.0 | BlueOak-1.0.0 | Development |
| chromium-pickle-js | 0.2.0 | MIT | Development |
| ci-info | 4.3.1 | MIT | Development |
| ci-info | 4.4.0 | MIT | Development |
| cliui | 8.0.1 | ISC | Development |
| clone-response | 1.0.3 | MIT | Development |
| color-convert | 2.0.1 | MIT | Development |
| color-name | 1.1.4 | MIT | Development |
| combined-stream | 1.0.8 | MIT | Development |
| commander | 5.1.0 | MIT | Development |
| commander | 9.5.0 | MIT | Development |
| compare-version | 0.1.2 | MIT | Development |
| concat-map | 0.0.1 | MIT | Development |
| convert-source-map | 2.0.0 | MIT | Development |
| cookie | 1.1.1 | MIT | Runtime |
| core-util-is | 1.0.3 | MIT | Development |
| cross-dirname | 0.1.0 | MIT | Development |
| cross-spawn | 7.0.6 | MIT | Development |
| css-tree | 3.2.1 | MIT | Development |
| css.escape | 1.5.1 | MIT | Development |
| csstype | 3.2.3 | MIT | Runtime |
| damerau-levenshtein | 1.0.8 | BSD-2-Clause | Development |
| data-urls | 7.0.0 | MIT | Development |
| data-view-buffer | 1.0.2 | MIT | Development |
| data-view-byte-length | 1.0.2 | MIT | Development |
| data-view-byte-offset | 1.0.1 | MIT | Development |
| debug | 4.4.3 | MIT | Development |
| decimal.js | 10.6.0 | MIT | Development |
| decompress-response | 6.0.0 | MIT | Development |
| deep-is | 0.1.4 | MIT | Development |
| defer-to-connect | 2.0.1 | MIT | Development |
| define-data-property | 1.1.4 | MIT | Development |
| define-properties | 1.2.1 | MIT | Development |
| delayed-stream | 1.0.0 | MIT | Development |
| dequal | 2.0.3 | MIT | Development |
| detect-libc | 2.1.2 | Apache-2.0 | Development |
| detect-node | 2.1.0 | MIT | Development |
| dir-compare | 4.2.0 | MIT | Development |
| dmg-builder | 26.15.3 | MIT | Development |
| dom-accessibility-api | 0.5.16 | MIT | Development |
| dom-accessibility-api | 0.6.3 | MIT | Development |
| dotenv | 16.6.1 | BSD-2-Clause | Development |
| dotenv-expand | 11.0.7 | BSD-2-Clause | Development |
| dunder-proto | 1.0.1 | MIT | Development |
| duplexer2 | 0.1.4 | BSD-3-Clause | Development |
| ejs | 3.1.10 | Apache-2.0 | Development |
| electron | 43.1.0 | MIT | Development |
| electron-builder | 26.15.3 | MIT | Development |
| electron-builder-squirrel-windows | 26.15.3 | MIT | Development |
| electron-publish | 26.15.3 | MIT | Development |
| electron-to-chromium | 1.5.389 | ISC | Development |
| electron-winstaller | 5.4.0 | MIT | Development |
| emoji-regex | 8.0.0 | MIT | Development |
| emoji-regex | 9.2.2 | MIT | Development |
| end-of-stream | 1.4.5 | MIT | Development |
| entities | 8.0.0 | BSD-2-Clause | Development |
| env-paths | 2.2.1 | MIT | Development |
| env-paths | 3.0.0 | MIT | Development |
| err-code | 2.0.3 | MIT | Development |
| es-abstract | 1.24.2 | MIT | Development |
| es-abstract-get | 1.0.0 | MIT | Development |
| es-define-property | 1.0.1 | MIT | Development |
| es-errors | 1.3.0 | MIT | Development |
| es-module-lexer | 2.3.1 | MIT | Development |
| es-object-atoms | 1.1.2 | MIT | Development |
| es-set-tostringtag | 2.1.0 | MIT | Development |
| es-shim-unscopables | 1.1.0 | MIT | Development |
| es-to-primitive | 1.3.4 | MIT | Development |
| es6-error | 4.1.1 | MIT | Development |
| escalade | 3.2.0 | MIT | Development |
| escape-string-regexp | 4.0.0 | MIT | Development |
| eslint | 9.39.5 | MIT | Development |
| eslint-plugin-jsx-a11y | 6.10.2 | MIT | Development |
| eslint-plugin-react-hooks | 7.1.1 | MIT | Development |
| eslint-scope | 8.4.0 | BSD-2-Clause | Development |
| eslint-visitor-keys | 3.4.3 | Apache-2.0 | Development |
| eslint-visitor-keys | 4.2.1 | Apache-2.0 | Development |
| eslint-visitor-keys | 5.0.1 | Apache-2.0 | Development |
| espree | 10.4.0 | BSD-2-Clause | Development |
| esquery | 1.7.0 | BSD-3-Clause | Development |
| esrecurse | 4.3.0 | BSD-2-Clause | Development |
| estraverse | 5.3.0 | BSD-2-Clause | Development |
| estree-walker | 3.0.3 | MIT | Development |
| esutils | 2.0.3 | BSD-2-Clause | Development |
| events | 3.3.0 | MIT | Runtime |
| expect-type | 1.4.0 | Apache-2.0 | Development |
| exponential-backoff | 3.1.3 | Apache-2.0 | Development |
| fast-deep-equal | 3.1.3 | MIT | Development |
| fast-json-stable-stringify | 2.1.0 | MIT | Development |
| fast-levenshtein | 2.0.6 | MIT | Development |
| fast-uri | 3.1.3 | BSD-3-Clause | Development |
| fdir | 6.5.0 | MIT | Development |
| file-entry-cache | 8.0.0 | MIT | Development |
| filelist | 1.0.6 | Apache-2.0 | Development |
| find-up | 5.0.0 | MIT | Development |
| flat-cache | 4.0.1 | MIT | Development |
| flatted | 3.4.2 | ISC | Development |
| for-each | 0.3.5 | MIT | Development |
| form-data | 4.0.6 | MIT | Development |
| fs-extra | 10.1.0 | MIT | Development |
| fs-extra | 11.3.1 | MIT | Development |
| fs-extra | 11.3.6 | MIT | Development |
| fs-extra | 7.0.1 | MIT | Development |
| fs-extra | 8.1.0 | MIT | Development |
| fs-extra | 9.1.0 | MIT | Development |
| fs.realpath | 1.0.0 | ISC | Development |
| fsevents | 2.3.2 | MIT | Development |
| fsevents | 2.3.3 | MIT | Development |
| function-bind | 1.1.2 | MIT | Development |
| function.prototype.name | 1.2.0 | MIT | Development |
| functions-have-names | 1.2.3 | MIT | Development |
| generator-function | 2.0.1 | MIT | Development |
| gensync | 1.0.0-beta.2 | MIT | Development |
| get-caller-file | 2.0.5 | ISC | Development |
| get-intrinsic | 1.3.0 | MIT | Development |
| get-proto | 1.0.1 | MIT | Development |
| get-stream | 5.2.0 | MIT | Development |
| get-symbol-description | 1.1.0 | MIT | Development |
| glob | 7.2.3 | ISC | Development |
| glob-parent | 6.0.2 | ISC | Development |
| global-agent | 3.0.0 | BSD-3-Clause | Development |
| globals | 14.0.0 | MIT | Development |
| globalthis | 1.0.4 | MIT | Development |
| gopd | 1.2.0 | MIT | Development |
| got | 11.8.6 | MIT | Development |
| graceful-fs | 4.2.11 | ISC | Development |
| has-bigints | 1.1.0 | MIT | Development |
| has-flag | 4.0.0 | MIT | Development |
| has-property-descriptors | 1.0.2 | MIT | Development |
| has-proto | 1.2.0 | MIT | Development |
| has-symbols | 1.1.0 | MIT | Development |
| has-tostringtag | 1.0.2 | MIT | Development |
| hasown | 2.0.4 | MIT | Development |
| hermes-estree | 0.25.1 | MIT | Development |
| hermes-parser | 0.25.1 | MIT | Development |
| hosted-git-info | 4.1.0 | ISC | Development |
| html-encoding-sniffer | 6.0.0 | MIT | Development |
| html-escaper | 2.0.2 | MIT | Development |
| http-cache-semantics | 4.2.0 | BSD-2-Clause | Development |
| http-proxy-agent | 7.0.2 | MIT | Development |
| http2-wrapper | 1.0.3 | MIT | Development |
| https-proxy-agent | 7.0.6 | MIT | Development |
| ignore | 5.3.2 | MIT | Development |
| ignore | 7.0.6 | MIT | Development |
| import-fresh | 3.3.1 | MIT | Development |
| imurmurhash | 0.1.4 | MIT | Development |
| indent-string | 4.0.0 | MIT | Development |
| inflight | 1.0.6 | ISC | Development |
| inherits | 2.0.4 | ISC | Development |
| internal-slot | 1.1.0 | MIT | Development |
| is-array-buffer | 3.0.5 | MIT | Development |
| is-async-function | 2.1.1 | MIT | Development |
| is-bigint | 1.1.0 | MIT | Development |
| is-boolean-object | 1.2.2 | MIT | Development |
| is-callable | 1.2.7 | MIT | Development |
| is-data-view | 1.0.2 | MIT | Development |
| is-date-object | 1.1.0 | MIT | Development |
| is-document.all | 1.0.0 | MIT | Development |
| is-extglob | 2.1.1 | MIT | Development |
| is-finalizationregistry | 1.1.1 | MIT | Development |
| is-fullwidth-code-point | 3.0.0 | MIT | Development |
| is-generator-function | 1.1.2 | MIT | Development |
| is-glob | 4.0.3 | MIT | Development |
| is-map | 2.0.3 | MIT | Development |
| is-negative-zero | 2.0.3 | MIT | Development |
| is-number-object | 1.1.1 | MIT | Development |
| is-potential-custom-element-name | 1.0.1 | MIT | Development |
| is-regex | 1.2.1 | MIT | Development |
| is-set | 2.0.3 | MIT | Development |
| is-shared-array-buffer | 1.0.4 | MIT | Development |
| is-string | 1.1.1 | MIT | Development |
| is-symbol | 1.1.1 | MIT | Development |
| is-typed-array | 1.1.15 | MIT | Development |
| is-weakmap | 2.0.2 | MIT | Development |
| is-weakref | 1.1.1 | MIT | Development |
| is-weakset | 2.0.4 | MIT | Development |
| isarray | 1.0.0 | MIT | Development |
| isarray | 2.0.5 | MIT | Development |
| isbinaryfile | 4.0.10 | MIT | Development |
| isbinaryfile | 5.0.7 | MIT | Development |
| isexe | 2.0.0 | ISC | Development |
| isexe | 3.1.5 | BlueOak-1.0.0 | Development |
| isexe | 4.0.0 | BlueOak-1.0.0 | Development |
| istanbul-lib-coverage | 3.2.2 | BSD-3-Clause | Development |
| istanbul-lib-report | 3.0.1 | BSD-3-Clause | Development |
| istanbul-reports | 3.2.0 | BSD-3-Clause | Development |
| jake | 10.9.4 | Apache-2.0 | Development |
| jiti | 2.7.0 | MIT | Development |
| jose | 6.2.3 | MIT | Runtime |
| js-tokens | 10.0.0 | MIT | Development |
| js-tokens | 4.0.0 | MIT | Development |
| js-yaml | 4.3.2 | MIT | Development |
| jsdom | 29.1.1 | MIT | Development |
| jsesc | 3.1.0 | MIT | Development |
| json-buffer | 3.0.1 | MIT | Development |
| json-schema-traverse | 0.4.1 | MIT | Development |
| json-schema-traverse | 1.0.0 | MIT | Development |
| json-stable-stringify-without-jsonify | 1.0.1 | MIT | Development |
| json-stringify-safe | 5.0.1 | ISC | Development |
| json5 | 2.2.3 | MIT | Development |
| jsonfile | 4.0.0 | MIT | Development |
| jsonfile | 6.2.1 | MIT | Development |
| jsx-ast-utils | 3.3.5 | MIT | Development |
| keyv | 4.5.4 | MIT | Development |
| language-subtag-registry | 0.3.23 | CC0-1.0 | Development |
| language-tags | 1.0.9 | MIT | Development |
| lazy-val | 1.0.5 | MIT | Development |
| levn | 0.4.1 | MIT | Development |
| lightningcss | 1.32.0 | MPL-2.0 | Development |
| lightningcss-android-arm64 | 1.32.0 | MPL-2.0 | Development |
| lightningcss-darwin-arm64 | 1.32.0 | MPL-2.0 | Development |
| lightningcss-darwin-x64 | 1.32.0 | MPL-2.0 | Development |
| lightningcss-freebsd-x64 | 1.32.0 | MPL-2.0 | Development |
| lightningcss-linux-arm-gnueabihf | 1.32.0 | MPL-2.0 | Development |
| lightningcss-linux-arm64-gnu | 1.32.0 | MPL-2.0 | Development |
| lightningcss-linux-arm64-musl | 1.32.0 | MPL-2.0 | Development |
| lightningcss-linux-x64-gnu | 1.32.0 | MPL-2.0 | Development |
| lightningcss-linux-x64-musl | 1.32.0 | MPL-2.0 | Development |
| lightningcss-win32-arm64-msvc | 1.32.0 | MPL-2.0 | Development |
| lightningcss-win32-x64-msvc | 1.32.0 | MPL-2.0 | Development |
| livekit-client | 2.20.1 | Apache-2.0 | Runtime |
| locate-path | 6.0.0 | MIT | Development |
| lodash | 4.18.1 | MIT | Development |
| lodash.merge | 4.6.2 | MIT | Development |
| loglevel | 1.9.2 | MIT | Runtime |
| lowercase-keys | 2.0.0 | MIT | Development |
| lru-cache | 11.5.2 | BlueOak-1.0.0 | Development |
| lru-cache | 5.1.1 | ISC | Development |
| lru-cache | 6.0.0 | ISC | Development |
| lucide-react | 1.24.0 | ISC | Runtime |
| lz-string | 1.5.0 | MIT | Development |
| magic-string | 0.30.21 | MIT | Development |
| magicast | 0.5.3 | MIT | Development |
| make-dir | 4.0.0 | MIT | Development |
| matcher | 3.0.0 | MIT | Development |
| math-intrinsics | 1.1.0 | MIT | Development |
| mdn-data | 2.27.1 | CC0-1.0 | Development |
| mime | 2.6.0 | MIT | Development |
| mime-db | 1.52.0 | MIT | Development |
| mime-types | 2.1.35 | MIT | Development |
| mimic-response | 1.0.1 | MIT | Development |
| mimic-response | 3.1.0 | MIT | Development |
| min-indent | 1.0.1 | MIT | Development |
| minimatch | 10.2.5 | BlueOak-1.0.0 | Development |
| minimatch | 3.1.5 | ISC | Development |
| minimatch | 5.1.9 | ISC | Development |
| minimatch | 9.0.9 | ISC | Development |
| minimist | 1.2.8 | MIT | Development |
| minipass | 7.1.3 | BlueOak-1.0.0 | Development |
| minizlib | 3.1.0 | MIT | Development |
| mkdirp | 0.5.6 | MIT | Development |
| ms | 2.1.3 | MIT | Development |
| nanoid | 3.3.16 | MIT | Development |
| natural-compare | 1.4.0 | MIT | Development |
| node-abi | 4.33.0 | MIT | Development |
| node-api-version | 0.2.1 | MIT | Development |
| node-gyp | 12.4.0 | MIT | Development |
| node-int64 | 0.4.0 | MIT | Development |
| node-releases | 2.0.51 | MIT | Development |
| nopt | 9.0.0 | ISC | Development |
| normalize-url | 6.1.0 | MIT | Development |
| object-inspect | 1.13.4 | MIT | Development |
| object-keys | 1.1.1 | MIT | Development |
| object.assign | 4.1.7 | MIT | Development |
| object.fromentries | 2.0.8 | MIT | Development |
| object.values | 1.2.1 | MIT | Development |
| obug | 2.1.3 | MIT | Development |
| once | 1.4.0 | ISC | Development |
| optionator | 0.9.4 | MIT | Development |
| own-keys | 1.0.1 | MIT | Development |
| p-cancelable | 2.1.1 | MIT | Development |
| p-limit | 3.1.0 | MIT | Development |
| p-locate | 5.0.0 | MIT | Development |
| parent-module | 1.0.1 | MIT | Development |
| parse5 | 8.0.1 | MIT | Development |
| path-exists | 4.0.0 | MIT | Development |
| path-is-absolute | 1.0.1 | MIT | Development |
| path-key | 3.1.1 | MIT | Development |
| pathe | 2.0.3 | MIT | Development |
| pe-library | 0.4.1 | MIT | Development |
| picocolors | 1.1.1 | ISC | Development |
| picomatch | 4.0.5 | MIT | Development |
| pkijs | 3.4.0 | BSD-3-Clause | Development |
| playwright | 1.61.1 | Apache-2.0 | Development |
| playwright-core | 1.61.1 | Apache-2.0 | Development |
| plist | 3.1.0 | MIT | Development |
| possible-typed-array-names | 1.1.0 | MIT | Development |
| postcss | 8.5.18 | MIT | Development |
| postject | 1.0.0-alpha.6 | MIT | Development |
| prelude-ls | 1.2.1 | MIT | Development |
| prettier | 3.9.5 | MIT | Development |
| pretty-format | 27.5.1 | MIT | Development |
| proc-log | 6.1.0 | ISC | Development |
| process-nextick-args | 2.0.1 | MIT | Development |
| progress | 2.0.3 | MIT | Development |
| promise-retry | 2.0.1 | MIT | Development |
| proper-lockfile | 4.1.2 | MIT | Development |
| pump | 3.0.4 | MIT | Development |
| punycode | 2.3.1 | MIT | Development |
| pvtsutils | 1.3.6 | MIT | Development |
| pvutils | 1.1.5 | MIT | Development |
| quick-lru | 5.1.1 | MIT | Development |
| react | 19.2.7 | MIT | Runtime |
| react-dom | 19.2.7 | MIT | Runtime |
| react-is | 17.0.2 | MIT | Development |
| react-router | 7.18.1 | MIT | Runtime |
| react-router-dom | 7.18.1 | MIT | Runtime |
| read-binary-file-arch | 1.0.6 | MIT | Development |
| readable-stream | 2.3.8 | MIT | Development |
| redent | 3.0.0 | MIT | Development |
| reflect.getprototypeof | 1.0.10 | MIT | Development |
| regexp.prototype.flags | 1.5.4 | MIT | Development |
| require-directory | 2.1.1 | MIT | Development |
| require-from-string | 2.0.2 | MIT | Development |
| resedit | 1.7.2 | MIT | Development |
| resolve-alpn | 1.2.1 | MIT | Development |
| resolve-from | 4.0.0 | MIT | Development |
| responselike | 2.0.1 | MIT | Development |
| retry | 0.12.0 | MIT | Development |
| rimraf | 2.6.3 | ISC | Development |
| roarr | 2.15.4 | BSD-3-Clause | Development |
| rolldown | 1.1.5 | MIT | Development |
| rxjs | 7.8.2 | Apache-2.0 | Runtime |
| safe-array-concat | 1.1.4 | MIT | Development |
| safe-buffer | 5.1.2 | MIT | Development |
| safe-push-apply | 1.0.0 | MIT | Development |
| safe-regex-test | 1.1.0 | MIT | Development |
| sanitize-filename | 1.6.4 | WTFPL OR ISC | Development |
| sax | 1.6.0 | BlueOak-1.0.0 | Development |
| saxes | 6.0.0 | ISC | Development |
| scheduler | 0.27.0 | MIT | Runtime |
| sdp | 3.2.2 | MIT | Runtime |
| sdp-transform | 2.15.0 | MIT | Runtime |
| semver | 5.7.2 | ISC | Development |
| semver | 6.3.1 | ISC | Development |
| semver | 7.7.4 | ISC | Development |
| semver | 7.8.5 | ISC | Development |
| semver-compare | 1.0.0 | MIT | Development |
| serialize-error | 7.0.1 | MIT | Development |
| set-cookie-parser | 2.7.2 | MIT | Runtime |
| set-function-length | 1.2.2 | MIT | Development |
| set-function-name | 2.0.2 | MIT | Development |
| set-proto | 1.0.0 | MIT | Development |
| shebang-command | 2.0.0 | MIT | Development |
| shebang-regex | 3.0.0 | MIT | Development |
| side-channel | 1.1.1 | MIT | Development |
| side-channel-list | 1.0.1 | MIT | Development |
| side-channel-map | 1.0.1 | MIT | Development |
| side-channel-weakmap | 1.0.2 | MIT | Development |
| siginfo | 2.0.0 | ISC | Development |
| signal-exit | 3.0.7 | ISC | Development |
| simple-update-notifier | 2.0.0 | MIT | Development |
| source-map | 0.6.1 | BSD-3-Clause | Development |
| source-map-js | 1.2.1 | BSD-3-Clause | Development |
| source-map-support | 0.5.21 | MIT | Development |
| sprintf-js | 1.1.3 | BSD-3-Clause | Development |
| stackback | 0.0.2 | MIT | Development |
| stat-mode | 1.0.0 | MIT | Development |
| std-env | 4.2.0 | MIT | Development |
| stop-iteration-iterator | 1.1.0 | MIT | Development |
| string_decoder | 1.1.1 | MIT | Development |
| string-width | 4.2.3 | MIT | Development |
| string.prototype.includes | 2.0.1 | MIT | Development |
| string.prototype.trim | 1.2.11 | MIT | Development |
| string.prototype.trimend | 1.0.10 | MIT | Development |
| string.prototype.trimstart | 1.0.8 | MIT | Development |
| strip-ansi | 6.0.1 | MIT | Development |
| strip-indent | 3.0.0 | MIT | Development |
| strip-json-comments | 3.1.1 | MIT | Development |
| sumchecker | 3.0.1 | Apache-2.0 | Development |
| supports-color | 7.2.0 | MIT | Development |
| symbol-tree | 3.2.4 | MIT | Development |
| tar | 7.5.22 | BlueOak-1.0.0 | Development |
| temp | 0.9.4 | MIT | Development |
| temp-file | 3.4.0 | MIT | Development |
| tiny-async-pool | 1.3.0 | MIT | Development |
| tinybench | 2.9.0 | MIT | Development |
| tinyexec | 1.2.4 | MIT | Development |
| tinyglobby | 0.2.17 | MIT | Development |
| tinyrainbow | 3.1.0 | MIT | Development |
| tldts | 7.4.8 | MIT | Development |
| tldts-core | 7.4.8 | MIT | Development |
| tmp | 0.2.7 | MIT | Development |
| tmp-promise | 3.0.3 | MIT | Development |
| tough-cookie | 6.0.2 | BSD-3-Clause | Development |
| tr46 | 6.0.0 | MIT | Development |
| truncate-utf8-bytes | 1.0.2 | WTFPL | Development |
| ts-api-utils | 2.5.0 | MIT | Development |
| tslib | 2.8.1 | 0BSD | Runtime |
| type-check | 0.4.0 | MIT | Development |
| type-fest | 0.13.1 | (MIT OR CC0-1.0) | Development |
| typed-array-buffer | 1.0.3 | MIT | Development |
| typed-array-byte-length | 1.0.3 | MIT | Development |
| typed-array-byte-offset | 1.0.4 | MIT | Development |
| typed-array-length | 1.0.8 | MIT | Development |
| typed-emitter | 2.1.0 | MIT | Runtime |
| typescript | 6.0.3 | Apache-2.0 | Development |
| typescript-eslint | 8.63.0 | MIT | Development |
| unbox-primitive | 1.1.0 | MIT | Development |
| undici | 6.28.1 | MIT | Development |
| undici | 7.29.1 | MIT | Development |
| undici-types | 6.21.0 | MIT | Development |
| undici-types | 7.18.2 | MIT | Development |
| universalify | 0.1.2 | MIT | Development |
| universalify | 2.0.1 | MIT | Development |
| unzipper | 0.12.5 | MIT | Development |
| update-browserslist-db | 1.2.3 | MIT | Development |
| uri-js | 4.4.1 | BSD-2-Clause | Development |
| utf8-byte-length | 1.0.5 | (WTFPL OR MIT) | Development |
| util-deprecate | 1.0.2 | MIT | Development |
| vite | 8.1.4 | MIT | Development |
| vitest | 4.1.10 | MIT | Development |
| w3c-xmlserializer | 5.0.0 | MIT | Development |
| webcrypto-core | 1.9.2 | MIT | Development |
| webidl-conversions | 8.0.1 | BSD-2-Clause | Development |
| webrtc-adapter | 9.0.6 | BSD-3-Clause | Runtime |
| whatwg-mimetype | 5.0.0 | MIT | Development |
| whatwg-url | 16.0.1 | MIT | Development |
| which | 2.0.2 | ISC | Development |
| which | 5.0.0 | ISC | Development |
| which | 6.0.1 | ISC | Development |
| which-boxed-primitive | 1.1.1 | MIT | Development |
| which-builtin-type | 1.2.1 | MIT | Development |
| which-collection | 1.0.2 | MIT | Development |
| which-typed-array | 1.1.22 | MIT | Development |
| why-is-node-running | 2.3.0 | MIT | Development |
| word-wrap | 1.2.5 | MIT | Development |
| wrap-ansi | 7.0.0 | MIT | Development |
| wrappy | 1.0.2 | ISC | Development |
| xml-name-validator | 5.0.0 | Apache-2.0 | Development |
| xmlbuilder | 15.1.1 | MIT | Development |
| xmlchars | 2.2.0 | MIT | Development |
| y18n | 5.0.8 | ISC | Development |
| yallist | 3.1.1 | ISC | Development |
| yallist | 4.0.0 | ISC | Development |
| yallist | 5.0.0 | BlueOak-1.0.0 | Development |
| yargs | 17.7.3 | MIT | Development |
| yargs-parser | 21.1.1 | ISC | Development |
| yocto-queue | 0.1.0 | MIT | Development |
| zod | 4.4.3 | MIT | Runtime |
| zod-validation-error | 4.0.2 | MIT | Development |
| zustand | 5.0.14 | MIT | Runtime |
