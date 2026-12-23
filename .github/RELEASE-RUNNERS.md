# Flint release runners

Only register the release runners with the dedicated private release repository.
The public release workflow runs on GitHub-hosted Ubuntu and checks eligibility.
Never attach the signer or publisher to the public repository. Restrict write
access to the private repository to administrators trusted with the signing
profile. A label selects a machine and provides no authorization.

The Windows runner needs interactive logon for CurrentUser certificate and DPAPI
access. Use separate short target directories for desktop and Android outside
the checkout. Run desktop Cargo in the public source directory to pick up
`.cargo/config.toml`, including Windows static CRT. The reviewed FFmpeg bin
directory must have a sibling LICENSE in its parent. Use SDK 35, NDK
27.2.12479018, Java 17 and Gradle 8.11.1 for Android.

The Linux runner is an unprivileged service with NoNewPrivileges, no Docker
group and no sudo commands. Use KillMode=control-group so that a restart does
not leave an orphaned listener. The runner uses distinct loopback-only keys
for the forced Arch build and staging receiver. Pin the SSH server key and
disable forwarding, PTYs, arbitrary commands and password logins. The Arch
wrapper uses a locally pinned image containing the Rust dependencies, WebRTC
and makepkg. Prefetch the exact lock file and verify the image ID on every
new host. The build receives the source via stdin and returns two files.
It runs offline without capabilities or host mounts as the builder user.

The staging account owns only the staging feeds and their ledger directory.
The root-owned receiver uses an explicit channel and checks its Unix identity.
Each platform needs an initial ledger containing `{"published":{}}` and a
baseline manifest. Preserve these files across restarts. Never initialize over
existing data. See [release automation](../docs/RELEASE_AUTOMATION.md).

The new production receiver requires separate provisioning, keys, channel
state and acceptance. Keep both production flags false. The earlier operator
Android utility and its two-file transfer protocol are separate from the
private workflow. Do not mix the protocols or staging and production keys.
