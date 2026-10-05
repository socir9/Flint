import json
import unittest
from fixture_networks import release_empty_networks


class FixtureNetworks(unittest.TestCase):
    def simulate(self, owner, endpoints):
        calls = []
        def read(command, **_):
            if command[2] == "ls": return "123456789abc\n"
            return json.dumps([{"Labels": {"com.docker.compose.project": owner}, "Containers": endpoints}])
        def run(command, **_): calls.append(command)
        return calls, read, run

    def test_empty_exact_fixture_network_is_released_without_storage_cleanup(self):
        project = "orbitchat-rust-0123456789"
        calls, read, run = self.simulate(project, {})
        self.assertEqual(release_empty_networks(project, read, run), ["123456789abc"])
        self.assertEqual(calls, [["docker", "network", "rm", "123456789abc"]])

    def test_active_or_foreign_network_is_preserved(self):
        project = "orbitchat-rust-0123456789"
        for owner, endpoints in [(project, {"live": {}}), ("production", {})]:
            calls, read, run = self.simulate(owner, endpoints)
            with self.assertRaises((ValueError, RuntimeError)):
                release_empty_networks(project, read, run)
            self.assertEqual(calls, [])

    def test_nonfixture_project_never_calls_docker(self):
        def unexpected(*_, **__): raise AssertionError("Docker must not be called")
        with self.assertRaises(ValueError): release_empty_networks("production", unexpected, unexpected)


if __name__ == "__main__": unittest.main()
