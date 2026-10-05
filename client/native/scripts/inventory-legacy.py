"""Produce the per-file retirement map from the preserved PR121 starting tree.

This inventories decisions only; it never deletes files. Acceptance must be supplied
after native Windows/Linux software regressions pass. Historical artifacts and
shared/service infrastructure remain explicit NO decisions.
"""
import argparse
import csv
import hashlib
import io
from pathlib import Path
import re
import subprocess
import tarfile

parser = argparse.ArgumentParser()
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--accepted', action='store_true')
args = parser.parse_args()
root = Path(__file__).resolve().parents[3]
base = '51d4316ce283eb8902271f178ff0d11b48325e86'
archive = subprocess.check_output(['git', 'archive', base, 'client', '.github/workflows'], cwd=root)
with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
    originals = {item.name: tar.extractfile(item).read() for item in tar if item.isfile() and not item.name.startswith('client/native/')}
initial = list(csv.DictReader((root / 'client/docs/verification/rust-legacy-inventory-initial.csv').open(encoding='utf-8-sig')))
retained_scripts = {
    'generate-contracts.mjs': 'Shared OpenAPI/realtime/permission generation remains required; move outputs to client/contracts/generated.',
    'windows-services.mjs': 'Owned native Windows backend fixture, verified downloads and PID/path-scoped shutdown.',
    'windows-services.test.mjs': 'Required fixture dependency digest, ownership and shutdown rejection coverage.',
    'windows-service-dependencies.json': 'Pinned native Windows fixture dependency versions/HTTPS/SHA256.',
    'test-storage-services.json': 'Required owned Compose storage/backend fixture used by native acceptance.',
    'sanitize-artifacts.py': 'Relevant secret/profile/trace sanitization remains available for controlled service evidence.',
    'sanitize-artifacts.test.py': 'Required sanitizer rejects raw profiles and secret response bodies.',
}
groups = [
    (r'build/icons|generate-icons', 'Original branding/icon resources in the retired Electron packaging tree', 'native/assets/tray-icon.png; compiled Slint branding and native package notices', 'Actual native Slint snapshots and native package runtime audit'),
    (r'inter-OFL', 'Required third-party font licensing', 'native/assets/fonts/Inter-OFL.txt; native package dependency license inventory', 'Native package contains font license/source inventory'),
    (r'vite|vitest|eslint|tsconfig|playwright|chromium-seccomp|/clean\.mjs', 'Retired TypeScript/React/Electron build, browser test runner and sandbox configuration', 'Cargo/Slint compiler; native/scripts/verify.py; native workflow contracts and owned headless fixtures', 'Native quality/UI/API/media/package matrix; local workflow syntax/proof contracts'),
    (r'updat|nsis|sign|vault|security|ipc|endpoint', 'Authentication, endpoint/origin trust, protected session material, signed update/install and process boundaries', 'rust/network/{api,endpoints,vault}; update-core/**; update-helper/**; native signing/repack contracts', 'cargo test --workspace --locked; --verify-updater; portable/package start; Windows signing contracts'),
    (r'profile|draft|preference|desktop-lifecycle|concurrency', 'Profile exclusivity, account-owned drafts/preferences/transient state and bounded work', 'rust/{profile,drafts,preferences,application}; headless::verify/verify_live', 'cargo test --workspace --locked; --verify-ui; --verify-live-ui; readiness_* scope isolation'),
    (r'ptt|push-to-talk', 'Physical focused shortcut, exact modifiers, repeat/editor/modal/focus safety and native transmit cleanup', 'rust/{ptt,ptt_ui}; headless::verify_ptt; media_session_tests', 'cargo test --workspace --locked; --verify-ptt; required owned LiveKit lifecycle tests'),
    (r'audit|ban|moderation|role|server|channel|slowmode', 'Existing role hierarchy/capabilities, category/channel management, moderation records/reasons and realtime canonical UI refresh', 'rust/{administration,administration_tests,admin_verification,permissions}; headless::verify_live_admin', 'cargo test --lib application::administration; readiness_*; --verify-api; --verify-live-ui'),
    (r'notif|unread|badge|tray', 'Account notification hierarchy/mutes, visible read receipts, replay/epoch/focus privacy and native tray lifecycle', 'rust/{notification_policy,unread,desktop,notifications}; headless::verify_ux/verify_live', 'cargo test --workspace --locked; --verify-ux; --verify-tray; --verify-notifications; private Linux D-Bus fixtures'),
    (r'wayland|linux-display|isolated-display|screen-share', 'Native screen route contract and consent-gated capture; unavailable host portal acceptance is explicitly NOT RUN', 'rust/media/{screen_policy,video}; native SDK generic portal route', 'cargo test --lib media::screen_policy; no host Wayland acceptance claimed'),
    (r'media|microphone|camera|audio|voice|livekit|recording', 'Native private decode/upload, finalized voice, live call/camera lifecycle and safe device switching', 'rust/media/**; media_presentation; media_ui_tests; media_session_tests', '--verify-media; --verify-api; required owned LiveKit PCM/video/lifecycle tests; physical devices NOT RUN'),
    (r'gpu|package|arch|electron-builder|dockerfile|installer|build-electron|dist-|after-pack|startup', 'Canonical native dependency closure, packaging, extract/install/start/uninstall and renderer path', 'native/scripts/{package,verify-portable-runtime,verify-arch,run-arch-ci,audit-runtime-package}; gpu_probe', 'Windows native ZIP/extract/start; Arch makepkg/pacman/install/start/uninstall; offscreen WGPU; package namespace audit'),
    (r'accessib|overlay|dialog|avatar|style|tokens|font|render-profile', 'Compiled native layout, focus/modal/Escape/disabled names, readable contrast/DPI and private avatar/media rendering', 'native/ui/**; rust/{headless,avatar,fonts,ux_pixels}; native/tests/theme-contract', '--verify-ui; --verify-ux; --verify-fonts; actual opened Slint PNGs; real screen readers/IME NOT RUN'),
    (r'realtime|api-client|registration|auth|services/api|shared/validation', 'Existing real HTTP/session/WS protocol, registration, replay/reconnect/cancellation and backend authority', 'rust/network/**; rust/verification; headless::verify_live', 'cargo test --workspace --locked; --verify-api; --verify-live-ui against owned two-account backend'),
]
rows = []
for old in initial:
    path = old['PATH']
    filename = Path(path.split('#')[0]).name
    body = originals.get(path, b'')
    text = body.decode('utf-8', errors='replace')
    cases = re.findall(r'\b(?:it|test)\(\s*["\x27]([^"\x27]+)', text)
    requirement = 'Native chat/friend/message/reply/search/pin/reaction state and compiled view behavior'
    replacement = 'rust/{application,presentation,verification,headless}; native/ui/app.slint'
    command = 'cargo test --workspace --locked; --verify-ui; --verify-ux; --verify-api; --verify-live-ui'
    for pattern, requirement_match, replacement_match, command_match in groups:
        if re.search(pattern, path, re.I):
            requirement, replacement, command = requirement_match, replacement_match, command_match
            break
    if cases:
        requirement += '; old cases: ' + ' | '.join(cases)
    reason = 'Native required software coverage pending acceptance'
    safe = 'YES' if args.accepted else 'NO'
    decision = 'REMOVE' if args.accepted else 'PENDING'
    equivalent = 'YES — required software scope' if args.accepted else 'NOT YET ACCEPTED'
    if path.startswith('client/docs/') or filename in {'AGENTS.md','README.md','ARCHITECTURE.md','PLATFORM_TESTING.md','.gitignore','.prettierignore','.prettierrc.json'}:
        safe, decision, equivalent = 'NO','RETAIN/UPDATE','Not an application gate'
        reason = 'Owner guidance, canonical build documentation, formatting/ignore rules or historical verification evidence; update current guidance and preserve historical measurements.'
    elif '/baselines/' in path:
        safe, decision, equivalent = 'NO','MOVE TO HISTORICAL ARCHIVE','New Slint visual acceptance is separate'
        reason = 'Preserve historical Electron golden image bytes; archive outside active tests. Do not use as native screenshots or package payload.'
    elif path.startswith('client/src/renderer/generated/') and filename in {'openapi.ts','realtime.ts','role-permissions.ts'}:
        safe, decision, equivalent = 'NO','MOVE TO client/contracts/generated','Shared contract output retained'
        reason = 'Shared generated protocol/permission types remain required; generator moves with their output location.'
    elif path.startswith('client/scripts/contract-generator/') or path.startswith('client/scripts/') and filename in retained_scripts:
        safe, decision, equivalent = 'NO','RETAIN','Relevant shared/service/security tooling'
        reason = retained_scripts.get(filename, 'Exact pinned shared-contract generator installation and lock remain required.')
    elif filename in {'package.json','package-lock.json'} and path.startswith('client/'):
        safe, decision, equivalent = 'NO','REPLACE WITH MINIMAL TOOLING','Native runtime independent of npm'
        reason = 'Keep only shared generator/format/YAML/service verification tooling; remove all React/Electron/Vite/application dependencies.'
    elif path.startswith('.github/workflows/'):
        equivalent = 'Native matrix and relevant proof/signing/service coverage'
        if '#jobs.' not in path:
            safe, decision = 'NO','RETAIN/UPDATE'
            reason = 'Keep relevant native, backend, Compose, integration, security and process/publication proof; retire only obsolete job sections.'
        elif any(x in path for x in ['backend.yml','test-evidence.yml','compose-validation','native-machine-evidence','rust-windows','rust-arch','integration-evidence','real-stack-e2e','build-unsigned','sign-application']):
            safe, decision = 'NO','RETAIN/ADAPT'
            reason = 'Required relevant coverage/provenance remains; native replacement uses existing process and publication separation.'
        else:
            reason = 'Obsolete client-specific job replaced by rust-windows/rust-arch/native-machine-evidence or native signed packaging; preserve equivalent relevant checks.'
    else:
        reason = 'Native required scope replaces this application/test/tool; retain the original source in Git history, not as an active runtime.'
    if any(x in path for x in ['microphone-processing','rtc-stats','media-diagnostics','MediaDiagnosticsPanel']):
        equivalent = 'Explicitly deferred operator scope'
        replacement = 'native/tests/reference/deferred-behaviors.json; follow-up #122/#123; required native transport/device/PTT tested separately'
        reason = 'Operator explicitly excludes VAD/manual sensitivity and detailed RTC diagnostics from PR121 blockers; compact original names/hashes/vectors preserved.'
    if 'notifications' in path or 'workspace-state' in path:
        reason += ' Only optional content preview is deferred to #124; required hierarchy/mutes/read receipts/focus/epoch/account behavior still needs native acceptance.'
    rows.append({'PATH':path,'REQUIREMENT':requirement,'WHY_NOT_REPLACED':reason,'NATIVE_REPLACEMENT':replacement,'LOCAL_TEST':command,
                 'COVERAGE_EQUIVALENT':equivalent,'SAFE_TO_DELETE':safe,'DECISION':decision,'BASE_SOURCE_SHA256':hashlib.sha256(body).hexdigest() if body else 'job/config section'})
args.output.parent.mkdir(parents=True, exist_ok=True)
with args.output.open('w', encoding='utf-8', newline='') as output:
    writer=csv.DictWriter(output,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
print(f'Inventoried {len(rows)} original paths/jobs; no deletion performed')
