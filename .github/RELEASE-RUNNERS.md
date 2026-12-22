# Flint release runners

Keep both switches off until the protected infrastructure is verified. Do not put
signing credentials on a general repository runner. Labels only route jobs.
Use an organization runner group limited to
`socir9/Flint/.github/workflows/release-after-green.yml@refs/heads/main`
and restrict both environments to protected main. If workflow restrictions
are unavailable for this account, keep signing offline until equivalent
isolation is available. Protect workflow and release tool changes by review.

Extract verified GitHub runner distributions outside the checkout. Use the
two commands below on the corresponding machines with the actual restricted
group name. Enter short-lived registration tokens in the runner prompt.
Run the Windows listener interactively as the existing signing user, never
as LocalSystem. Use the installed SDK 35, NDK 27.2.12479018, Rust Android
ARM64 target, Java 17 and Gradle 8.11.1. The checked-out commit must contain
origin/integration per release-android.ps1. The Linux runner needs Arch build
tools, Rust 1.98.0, LAN access to SSH and outbound HTTPS. Keep it separate
from the feed server and CodeQL VM.

```powershell
python .github/scripts/configure-release-runner.py signer C:\flint-runner --restricted-group FlintRelease
C:\flint-runner\run.cmd
```

```bash
python3 .github/scripts/configure-release-runner.py publisher /srv/flint-runner --restricted-group FlintRelease
cd /srv/flint-runner && ./run.sh
```

Generate a dedicated Ed25519 SSH key on a trusted administration host.
On the feed server install apksigner, aapt, sudo and Python 3, then run
`sudo bash screenshare/android/scripts/install-receiver.sh /path/to/deploy.pub`
from a reviewed copy. This creates a forced-command account and a fixed sudo
rule. Do not grant the account any other login method. Keep the desktop
publisher separate. To revoke mobile access, remove the managed authorized
key and sudo rule. Keep the immutable releases and metadata-history intact.

Set release-publishing secrets FLINT_ANDROID_SSH_KEY and
FLINT_PUBLISH_KNOWN_HOSTS (verify the host key independently), plus variable
FLINT_PUBLISH_HOST reachable from Linux. Desktop also needs FLINT_PUBLISH_SSH_KEY,
FLINT_PUBLISH_USER, FLINT_PUBLISH_ROOT, FLINT_PUBLISH_COMMAND and the separately
installed native publisher. Set FLINT_WINDOWS_RUNTIME_DIRECTORY for release-signing.
Enable repository variable FLINT_RELEASE_ENABLED for packaging first. Inspect
signed artifacts and verify access before setting FLINT_PUBLISH_ENABLED.
A mixed release checks both builds before deployment. Android activates first.
If desktop fails later, Android remains live. Check both feeds before retrying.
A fresh Android build advances the version if the live feed already has it.

## Current public-repository fallback

The public `socir9/Flint` repository cannot safely host the signing runners.
The available API credential cannot access organization runner groups, and
repository-level runners on a public repository would be reachable by
untrusted pull-request workflows. The configured alternative is the private
`Nyxaa-UXdrozd/Flint-release` repository. It owns `flint-signer` and
`flint-publisher`, checks the merged public `main` SHA and CI before checkout,
and keeps `FLINT_PUBLISH_ENABLED=false` until production approval.
