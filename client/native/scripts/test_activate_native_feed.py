"""Isolated filesystem/CAS coverage with a stub verifier; not signature proof."""
import argparse
import base64
from datetime import datetime, timedelta, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name("activate-native-feed.py")
spec = importlib.util.spec_from_file_location("activate_feed", SCRIPT)
activation = importlib.util.module_from_spec(spec)
spec.loader.exec_module(activation)


@unittest.skipUnless(sys.platform.startswith("linux"), "Linux descriptor/flock activation only")
class FeedActivationTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="orbitchat-activation-test-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.feed, self.bundle = self.root / "feed", self.root / "bundle"
        self.feed.mkdir()
        self.bundle.mkdir()
        self.source = "https://updates.invalid/native/"
        self.public = self.root / "trust.json"
        self.public.write_text(json.dumps({"profile": "private-self-signed", "source": self.source}))
        self.verifier = self.root / "verifier"
        self.verifier_clock = self.root / "verifier-clock.txt"
        self.verifier.write_text("""#!/usr/bin/env python3
import datetime,json,sys,pathlib
assert sys.argv[1]=='verify-manifest' and sys.argv[2]=='--config' and sys.argv[4]=='--manifest'
json.load(open(sys.argv[3]))
value=json.load(open(sys.argv[5]))
expires=datetime.datetime.fromisoformat(value['payload']['expiresAt'])
clock=pathlib.Path(CLOCK_PATH)
now=datetime.datetime.fromisoformat(clock.read_text()) if clock.exists() else datetime.datetime.now(datetime.timezone.utc)
if value.get('rejectFixture') or expires<=now:sys.exit(2)
print(json.dumps({'status':'verified-stub-only'}))
""".replace("CLOCK_PATH", repr(str(self.verifier_clock))))
        self.verifier.chmod(0o700)
        self.current = self.make_release(self.feed, "0.1.1", age=2)
        self.candidate = self.make_release(self.bundle, "0.1.2", age=1)
        self.current_hash = hashlib.sha256(self.current).hexdigest()
        old = self.feed / "releases/0.0.9"
        old.mkdir()
        (old / "historical-data").write_bytes(b"history must survive")
        self.args = argparse.Namespace(bundle=str(self.bundle), feed_dir=str(self.feed),
            public_trust=str(self.public), verifier=str(self.verifier),
            expected_current_sha256=self.current_hash, activate=False)

    def make_release(self, root, version, age):
        directory = root / "releases" / version
        directory.mkdir(parents=True)
        now = datetime.now(timezone.utc)
        artifacts = {}
        names = {"windows-zip": f"OrbitChat-Rust-{version}-native-runtime-windows-x86_64.zip",
                 "linux-pacman": f"orbitchat-rust-{version}-1-x86_64.pkg.tar.zst"}
        for kind, name in names.items():
            data = (version + kind).encode() * 37
            (directory / name).write_bytes(data)
            artifacts[kind] = {"url": self.source + f"releases/{version}/{name}", "size": len(data),
                "sha256": hashlib.sha256(data).hexdigest(), "sha512": base64.b64encode(hashlib.sha512(data).digest()).decode()}
        value = {"keyId": "stub-only", "signature": "NOT-A-CRYPTOGRAPHIC-FIXTURE", "payload": {
            "schemaVersion": 2, "releaseVersion": version, "minimumSupportedVersion": "0.1.0",
            "publishedAt": (now-timedelta(days=age)).isoformat(), "expiresAt": (now+timedelta(days=7)).isoformat(),
            "channel": "stable", "artifacts": artifacts}}
        signed = json.dumps(value, indent=2).encode()
        (directory / activation.MANIFEST).write_bytes(signed)
        (root / activation.MANIFEST).write_bytes(signed)
        return signed

    def command(self, activate=False):
        command = [sys.executable, "-B", str(SCRIPT)]
        for name in ["bundle", "feed_dir", "public_trust", "verifier", "expected_current_sha256"]:
            command += ["--" + name.replace("_", "-"), str(getattr(self.args, name))]
        if getattr(self.args, "rollback_manifest", None):
            command += ["--rollback-manifest", self.args.rollback_manifest]
        if activate:
            command += ["--activate"]
        return subprocess.run(command, capture_output=True, text=True, timeout=30)

    def tree(self):
        return {str(path.relative_to(self.feed)): (path.stat().st_mode, path.read_bytes() if path.is_file() else None)
                for path in self.feed.rglob("*")}

    def replace_candidate(self, change):
        value = json.loads(self.candidate)
        change(value)
        data = json.dumps(value).encode()
        (self.bundle / activation.MANIFEST).write_bytes(data)
        (self.bundle / "releases/0.1.2" / activation.MANIFEST).write_bytes(data)

    def assert_current_unchanged(self):
        self.assertEqual((self.feed / activation.MANIFEST).read_bytes(), self.current)

    def test_default_dry_run_verifies_without_writing_feed(self):
        before = self.tree()
        result = self.command()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout)["status"], "dry-run")
        self.assertEqual(self.tree(), before)

    def test_activation_preserves_history_and_exact_current_backup(self):
        result = self.command(activate=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.feed / activation.MANIFEST).read_bytes(), self.candidate)
        self.assertEqual((self.feed / "metadata-history" / (self.current_hash + ".json")).read_bytes(), self.current)
        self.assertEqual((self.feed / "releases/0.0.9/historical-data").read_bytes(), b"history must survive")
        self.assertEqual((self.feed / "releases/0.1.1" / activation.MANIFEST).read_bytes(), self.current)
        incoming, target = self.bundle / "releases/0.1.2", self.feed / "releases/0.1.2"
        self.assertEqual(sorted(path.name for path in target.iterdir()), sorted(path.name for path in incoming.iterdir()))
        for path in incoming.iterdir():
            self.assertEqual((target / path.name).read_bytes(), path.read_bytes())

    def test_matching_immutable_directory_resumes_after_staging_interruption(self):
        shutil.copytree(self.bundle / "releases/0.1.2", self.feed / "releases/0.1.2")
        result = self.command(activate=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.feed / activation.MANIFEST).read_bytes(), self.candidate)

    def test_different_immutable_directory_is_rejected_even_by_dry_run(self):
        shutil.copytree(self.bundle / "releases/0.1.2", self.feed / "releases/0.1.2")
        (self.feed / "releases/0.1.2" / activation.MANIFEST).write_bytes(b"collision")
        before = self.tree()
        result = self.command()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("metadata differs", result.stderr)
        self.assertEqual(self.tree(), before)

    def test_stale_cas_rejects_without_creating_lock_or_release(self):
        self.args.expected_current_sha256 = "a" * 64
        before = self.tree()
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Stale current CAS", result.stderr)
        self.assertEqual(self.tree(), before)

    def test_tampered_artifact_and_extra_file_are_rejected(self):
        archive = next((self.bundle / "releases/0.1.2").glob("*.zip"))
        original = archive.read_bytes()
        archive.write_bytes(b"!" + original[1:])
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("digest mismatch", result.stderr)
        self.assert_current_unchanged()
        archive.write_bytes(original)
        (archive.parent / "Setup.exe").write_bytes(b"unexpected immutable namespace")
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("exactly three", result.stderr)
        self.assert_current_unchanged()

    def test_sha512_is_independently_checked(self):
        self.replace_candidate(lambda value: value["payload"]["artifacts"]["windows-zip"].update(sha512=base64.b64encode(b"x" * 64).decode()))
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("digest mismatch", result.stderr)
        self.assert_current_unchanged()

    def test_path_and_url_substitution_are_rejected(self):
        self.replace_candidate(lambda value: value["payload"]["artifacts"]["windows-zip"].update(url=self.source + "releases/0.1.2/../escape.zip"))
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("immutable release layout", result.stderr)
        self.assert_current_unchanged()

    def test_candidate_verifier_failure_and_missing_verifier_fail_closed(self):
        self.replace_candidate(lambda value: value.update(rejectFixture=True))
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("candidate manifest verification failed", result.stderr)
        self.assert_current_unchanged()
        self.verifier.unlink()
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assert_current_unchanged()

    def test_expired_current_requires_renewal(self):
        value = json.loads(self.current)
        value["payload"]["expiresAt"] = (datetime.now(timezone.utc)-timedelta(hours=1)).isoformat()
        expired = json.dumps(value).encode()
        (self.feed / activation.MANIFEST).write_bytes(expired)
        self.args.expected_current_sha256 = hashlib.sha256(expired).hexdigest()
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("signed renewal", result.stderr)
        self.assertEqual((self.feed / activation.MANIFEST).read_bytes(), expired)

    def test_expired_or_mismatched_retained_rollback_blocks_advance(self):
        rollback = self.feed / "releases/0.1.1" / activation.MANIFEST
        value = json.loads(self.current)
        value["payload"]["expiresAt"] = (datetime.now(timezone.utc)-timedelta(hours=1)).isoformat()
        rollback.write_text(json.dumps(value))
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("retained-rollback manifest verification failed", result.stderr)
        value = json.loads(self.current)
        value["payload"]["minimumSupportedVersion"] = "0.1.1"
        rollback.write_text(json.dumps(value))
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assert_current_unchanged()

    def test_missing_retained_package_blocks_advance(self):
        next((self.feed / "releases/0.1.1").glob("*.pkg.tar.zst")).unlink()
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("exactly three", result.stderr)
        self.assert_current_unchanged()
        self.assertFalse((self.feed / "releases/0.1.2").exists())

    def test_corrupted_retained_package_blocks_advance(self):
        package = next((self.feed / "releases/0.1.1").glob("*.zip"))
        data = package.read_bytes()
        package.write_bytes(b"!" + data[1:])
        result = self.command(activate=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("digest mismatch", result.stderr)
        self.assert_current_unchanged()
        self.assertFalse((self.feed / "releases/0.1.2").exists())

    def test_retained_signed_arch_pkgrel_two_is_preserved(self):
        archive = next((self.feed / "releases/0.1.1").glob("*.pkg.tar.zst"))
        previous_name = archive.name
        signed_name = previous_name.replace("-1-x86_64", "-2-x86_64")
        archive.rename(archive.with_name(signed_name))
        value = json.loads(self.current)
        value["payload"]["artifacts"]["linux-pacman"]["url"] = self.source + "releases/0.1.1/" + signed_name
        self.current = json.dumps(value).encode()
        self.current_hash = hashlib.sha256(self.current).hexdigest()
        self.args.expected_current_sha256 = self.current_hash
        (self.feed / activation.MANIFEST).write_bytes(self.current)
        (archive.parent / activation.MANIFEST).write_bytes(self.current)
        result = self.command(activate=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((archive.parent / signed_name).is_file())
        self.assertFalse((archive.parent / previous_name).exists())

    def renewal(self, change=None):
        value = json.loads(self.current)
        now = datetime.now(timezone.utc)
        value["payload"].update(publishedAt=now.isoformat(), expiresAt=(now+timedelta(days=14)).isoformat())
        if change:
            change(value)
        path = self.root / "renewed-rollback.json"
        path.write_text(json.dumps(value))
        self.args.rollback_manifest = str(path)
        return path.read_bytes()

    def test_optional_renewal_repairs_expired_retained_metadata_only_on_activation(self):
        retained = self.feed / "releases/0.1.1" / activation.MANIFEST
        old = json.loads(self.current)
        old["payload"]["expiresAt"] = (datetime.now(timezone.utc)-timedelta(hours=1)).isoformat()
        expired = json.dumps(old).encode()
        retained.write_bytes(expired)
        original_packages = {path.name: path.read_bytes() for path in retained.parent.iterdir() if path.name != activation.MANIFEST}
        renewed = self.renewal()
        before = self.tree()
        dry_run = self.command()
        self.assertEqual(dry_run.returncode, 0, dry_run.stderr)
        self.assertEqual(before, self.tree())
        result = self.command(activate=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(retained.read_bytes(), renewed)
        self.assertEqual((self.feed / activation.MANIFEST).read_bytes(), self.candidate)
        backup = self.feed / "metadata-history" / (hashlib.sha256(expired).hexdigest() + ".json")
        self.assertEqual(backup.read_bytes(), expired)
        for name, data in original_packages.items():
            self.assertEqual((retained.parent / name).read_bytes(), data)

    def test_renewal_cannot_change_key_version_minimum_or_artifact(self):
        changes = [
            lambda value: value.update(keyId="another-key"),
            lambda value: value["payload"].update(releaseVersion="0.1.2"),
            lambda value: value["payload"].update(minimumSupportedVersion="0.1.1"),
            lambda value: value["payload"]["artifacts"]["windows-zip"].update(sha256="a" * 64),
        ]
        for change in changes:
            with self.subTest(change=changes.index(change)):
                self.renewal(change)
                result = self.command(activate=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("may only refresh signed times", result.stderr)
                self.assert_current_unchanged()

    def test_renewal_rejects_bad_signature_expiry_and_time_regression(self):
        self.renewal(lambda value: value.update(rejectFixture=True))
        result = self.command(activate=True)
        self.assertIn("rollback-renewal manifest verification failed", result.stderr)
        self.assertNotEqual(result.returncode, 0)
        self.renewal(lambda value: value["payload"].update(expiresAt="2000-01-01T00:00:00+00:00"))
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.renewal(lambda value: value["payload"].update(publishedAt="2000-01-01T00:00:00+00:00"))
        result = self.command(activate=True)
        self.assertIn("publication time regressed", result.stderr)
        self.assertNotEqual(result.returncode, 0)
        self.assert_current_unchanged()

    def test_retained_manifest_cas_rejects_concurrent_renewal(self):
        self.renewal()
        self.args.activate = True
        original = activation.verify
        retained = self.feed / "releases/0.1.1" / activation.MANIFEST
        concurrent = retained.read_bytes() + b"\n"
        def verify_and_change(verifier, config, scratch, data, label):
            original(verifier, config, scratch, data, label)
            if label == "current-final":
                retained.write_bytes(concurrent)
        with patch.object(activation, "verify", side_effect=verify_and_change):
            with self.assertRaisesRegex(ValueError, "Retained rollback changed"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertEqual(retained.read_bytes(), concurrent)

    def test_pointer_failure_after_renewal_keeps_safe_old_current_and_can_resume(self):
        renewed = self.renewal()
        self.args.activate = True
        original = activation.os.replace
        calls = 0
        def fail_current(*args, **kwargs):
            nonlocal calls
            calls += 1
            if calls == 2:
                raise OSError("controlled failure after retained renewal")
            return original(*args, **kwargs)
        with patch.object(activation.os, "replace", side_effect=fail_current):
            with self.assertRaisesRegex(OSError, "controlled failure"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertEqual((self.feed / "releases/0.1.1" / activation.MANIFEST).read_bytes(), renewed)
        self.assertEqual(activation.activate(self.args)["status"], "activated")

    def test_nonincreasing_version_and_older_publication_time_are_rejected(self):
        self.replace_candidate(lambda value: value["payload"].update(publishedAt="2000-01-01T00:00:00+00:00"))
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assert_current_unchanged()
        shutil.rmtree(self.bundle)
        self.bundle.mkdir()
        self.make_release(self.bundle, "0.1.1", age=0)
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assert_current_unchanged()

    def test_feed_ancestor_and_artifact_symlinks_are_rejected(self):
        alias = self.root / "feed-alias"
        alias.symlink_to(self.feed, target_is_directory=True)
        self.args.feed_dir = str(alias)
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.args.feed_dir = str(self.feed)
        archive = next((self.bundle / "releases/0.1.2").glob("*.zip"))
        outside = self.root / "outside.zip"
        archive.rename(outside)
        archive.symlink_to(outside)
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assert_current_unchanged()

    def test_lock_history_symlinks_and_writable_destination_are_rejected(self):
        outside = self.root / "outside"
        outside.write_bytes(b"untouched")
        lock = self.feed / ".publication.lock"
        lock.symlink_to(outside)
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assertEqual(outside.read_bytes(), b"untouched")
        lock.unlink()
        (self.feed / "metadata-history").symlink_to(self.root, target_is_directory=True)
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        (self.feed / "metadata-history").unlink()
        self.feed.chmod(0o777)
        self.assertNotEqual(self.command(activate=True).returncode, 0)
        self.assert_current_unchanged()

    def test_existing_publisher_lock_blocks_activation(self):
        import fcntl
        with (self.feed / ".publication.lock").open("wb") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            result = self.command(activate=True)
            self.assertNotEqual(result.returncode, 0)
            self.assert_current_unchanged()

    def test_failure_before_pointer_swap_preserves_current_and_can_resume(self):
        self.args.activate = True
        with patch.object(activation.os, "replace", side_effect=OSError("controlled pointer failure")):
            with self.assertRaisesRegex(OSError, "controlled pointer failure"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertTrue((self.feed / "releases/0.1.2").is_dir())
        self.assertEqual(activation.activate(self.args)["status"], "activated")

    def test_current_changed_during_staging_is_not_overwritten(self):
        self.args.activate = True
        original = activation.artifact
        concurrent = self.current + b"\n"
        def copy_and_change_current(parent, name, expected, destination=None):
            original(parent, name, expected, destination)
            if destination is not None:
                (self.feed / activation.MANIFEST).write_bytes(concurrent)
        with patch.object(activation, "artifact", side_effect=copy_and_change_current):
            with self.assertRaisesRegex(ValueError, "Stale current CAS"):
                activation.activate(self.args)
        self.assertEqual((self.feed / activation.MANIFEST).read_bytes(), concurrent)

    def test_source_changed_after_initial_hash_is_rechecked_during_copy(self):
        self.args.activate = True
        original = activation.artifact
        changed = False
        def hash_and_change_source(parent, name, expected, destination=None):
            nonlocal changed
            original(parent, name, expected, destination)
            if destination is None and "0.1.2" in name and not changed:
                changed = True
                archive = self.bundle / "releases/0.1.2" / name
                data = archive.read_bytes()
                archive.write_bytes(b"!" + data[1:])
        with patch.object(activation, "artifact", side_effect=hash_and_change_source):
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertFalse((self.feed / "releases/0.1.2").exists())

    def test_immutable_directory_appearing_at_rename_is_never_replaced(self):
        self.args.activate = True
        original = activation.rename_new
        def collide(parent, stage, version):
            os.mkdir(version, dir_fd=parent)
            original(parent, stage, version)
        with patch.object(activation, "rename_new", side_effect=collide):
            with self.assertRaisesRegex(OSError, "Immutable destination appeared"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertEqual(list((self.feed / "releases/0.1.2").iterdir()), [])

    def assert_pinned_verifier_survives_replacement(self, symlink):
        marker = self.root / "attacker-executed"
        attacker = self.root / "attacker"
        attacker.write_text("#!/usr/bin/env python3\nfrom pathlib import Path\nPath(" + repr(str(marker)) + ").write_text('executed')\n")
        attacker.chmod(0o700)
        original = activation.verify
        changed = False
        def replace_path(verifier, config, scratch, data, label):
            nonlocal changed
            if not changed:
                changed = True
                self.verifier.rename(self.root / "original-verifier")
                if symlink:
                    self.verifier.symlink_to(attacker)
                else:
                    shutil.copyfile(attacker, self.verifier)
                    self.verifier.chmod(0o700)
            return original(verifier, config, scratch, data, label)
        with patch.object(activation, "verify", side_effect=replace_path):
            self.assertEqual(activation.activate(self.args)["status"], "dry-run")
        self.assertFalse(marker.exists(), "replacement verifier was executed")

    def test_verifier_path_replacement_after_preflight_cannot_execute_attacker(self):
        self.assert_pinned_verifier_survives_replacement(False)

    def test_verifier_symlink_replacement_after_preflight_cannot_execute_attacker(self):
        self.assert_pinned_verifier_survives_replacement(True)

    def test_nonsticky_writable_verifier_ancestor_is_rejected(self):
        unsafe = self.root / "unsafe-parent"
        unsafe.mkdir(mode=0o777)
        unsafe.chmod(0o777)
        copied = unsafe / "verifier"
        shutil.copyfile(self.verifier, copied)
        copied.chmod(0o555)
        self.args.verifier = str(copied)
        with self.assertRaisesRegex(ValueError, "ancestor"):
            activation.activate(self.args)
        self.assert_current_unchanged()

    def test_root_rejects_attacker_owned_readonly_verifier_and_config(self):
        original = activation.os.fstat
        for target in [self.verifier, self.public]:
            with self.subTest(target=target.name):
                def foreign_owner(fd):
                    result = original(fd)
                    if os.readlink(f"/proc/self/fd/{fd}") == str(target):
                        fields = list(result)
                        fields[4] = 12345
                        return os.stat_result(fields)
                    return result
                with patch.object(activation.os, "geteuid", return_value=0), patch.object(activation.os, "fstat", side_effect=foreign_owner):
                    with self.assertRaisesRegex(ValueError, "owned"):
                        activation.activate(self.args)
                self.assert_current_unchanged()

    def assert_expiry_during_staging_preserves_metadata(self, target):
        now = datetime.now(timezone.utc)
        expiry = (now + timedelta(hours=1)).isoformat()
        if target == "current":
            value = json.loads(self.current)
            value["payload"]["expiresAt"] = expiry
            self.current = json.dumps(value).encode()
            (self.feed / activation.MANIFEST).write_bytes(self.current)
            (self.feed / "releases/0.1.1" / activation.MANIFEST).write_bytes(self.current)
            self.args.expected_current_sha256 = hashlib.sha256(self.current).hexdigest()
        elif target == "candidate":
            self.replace_candidate(lambda value: value["payload"].update(expiresAt=expiry))
        self.renewal(lambda value: value["payload"].update(expiresAt=expiry) if target == "renewal" else None)
        self.verifier_clock.write_text(now.isoformat())
        self.args.activate = True
        retained = self.feed / "releases/0.1.1" / activation.MANIFEST
        before = retained.read_bytes()
        original = activation.artifact
        def copy_then_expire(parent, name, expected, destination=None):
            original(parent, name, expected, destination)
            if destination is not None:
                self.verifier_clock.write_text((now + timedelta(hours=2)).isoformat())
        with patch.object(activation, "artifact", side_effect=copy_then_expire):
            with self.assertRaisesRegex(ValueError, "manifest verification failed"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertEqual(retained.read_bytes(), before)
        self.assertTrue((self.feed / "releases/0.1.2").is_dir(), "failure must occur after staging")

    def test_candidate_expiring_during_copy_preserves_current_and_rollback(self):
        self.assert_expiry_during_staging_preserves_metadata("candidate")

    def test_current_expiring_during_copy_preserves_current_and_rollback(self):
        self.assert_expiry_during_staging_preserves_metadata("current")

    def test_renewal_expiring_during_copy_preserves_current_and_rollback(self):
        self.assert_expiry_during_staging_preserves_metadata("renewal")

    def test_expiry_during_current_pointer_fsync_is_rechecked_before_replace(self):
        now = datetime.now(timezone.utc)
        self.replace_candidate(lambda value: value["payload"].update(expiresAt=(now + timedelta(hours=1)).isoformat()))
        self.verifier_clock.write_text(now.isoformat())
        self.args.activate = True
        original = activation.write_new
        def write_then_expire(parent, name, data):
            original(parent, name, data)
            if name.startswith(".manifest-"):
                self.verifier_clock.write_text((now + timedelta(hours=2)).isoformat())
        with patch.object(activation, "write_new", side_effect=write_then_expire):
            with self.assertRaisesRegex(ValueError, "candidate-pointer-commit manifest verification failed"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertEqual((self.feed / "releases/0.1.1" / activation.MANIFEST).read_bytes(), self.current)
        self.assertTrue((self.feed / "releases/0.1.2").is_dir())

    def test_expiry_during_rollback_fsync_is_rechecked_before_either_replace(self):
        now = datetime.now(timezone.utc)
        self.renewal(lambda value: value["payload"].update(expiresAt=(now + timedelta(hours=1)).isoformat()))
        self.verifier_clock.write_text(now.isoformat())
        self.args.activate = True
        original = activation.write_new
        def write_then_expire(parent, name, data):
            original(parent, name, data)
            if name.startswith(".manifest-"):
                self.verifier_clock.write_text((now + timedelta(hours=2)).isoformat())
        with patch.object(activation, "write_new", side_effect=write_then_expire):
            with self.assertRaisesRegex(ValueError, "rollback-renewal-commit manifest verification failed"):
                activation.activate(self.args)
        self.assert_current_unchanged()
        self.assertEqual((self.feed / "releases/0.1.1" / activation.MANIFEST).read_bytes(), self.current)
        self.assertTrue((self.feed / "releases/0.1.2").is_dir())


if __name__ == "__main__":
    unittest.main()
