"""Offline decision tests. No Docker socket, real DNS or service access."""

import unittest
from unittest.mock import patch, Mock

import watch


class RefreshTests(unittest.TestCase):
    def setUp(self):
        self.state = {}
        self.now = 5000
        self.clock = Mock()
        self.clock.time.side_effect = lambda: self.now
        patches = patch.multiple(
            watch,
            live=Mock(return_value="boot"),
            resolve=Mock(return_value="dns"),
            address=Mock(return_value="old"),
            idle=Mock(return_value=True),
            docker=Mock(),
            time=self.clock,
            check_endpoint=Mock(),
            persist=Mock(),
        )
        patches.start()
        self.addCleanup(patches.stop)

    def check(self, seconds=120):
        self.now += seconds
        watch.with_lock(self.state, True)

    def test_change_needs_two_observations_and_idle(self):
        self.check()
        self.check(10)
        watch.docker.assert_not_called()
        watch.idle.return_value = False
        self.check()
        watch.docker.assert_not_called()
        watch.idle.return_value = True
        watch.live.side_effect = ["boot", "boot", "fresh"]
        watch.address.return_value = "dns"
        self.check()
        watch.live.side_effect = None
        watch.live.return_value = "fresh"
        self.check()
        watch.docker.assert_called_once_with(
            "restart", "--timeout", "30", watch.CONTAINER, timeout=50
        )

    def test_transient_and_second_change(self):
        self.check()
        watch.resolve.return_value = "old"
        self.check()
        watch.resolve.return_value = "third"
        self.check()
        watch.docker.assert_not_called()

    def test_cooldown(self):
        self.check()
        self.state["attempt"] = self.now
        self.check()
        watch.docker.assert_not_called()

    def test_probe_failure(self):
        self.check()
        watch.check_endpoint.side_effect = OSError
        with self.assertRaises(OSError):
            self.check()
        watch.docker.assert_not_called()

    def test_check_only(self):
        self.check()
        self.now += 300
        watch.with_lock(self.state, False)
        watch.docker.assert_not_called()

    def test_race_with_container_restart(self):
        self.check()
        watch.live.side_effect = ["boot", "changed"]
        self.check()
        watch.docker.assert_not_called()

    def test_missing_dns(self):
        watch.resolve.side_effect = OSError
        with self.assertRaises(OSError):
            self.check()
        watch.docker.assert_not_called()
