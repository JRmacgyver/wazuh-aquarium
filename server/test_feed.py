"""python3 -I server/test_feed.py"""
import importlib.util
import os
import pathlib
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.request

spec = importlib.util.spec_from_file_location("feed", pathlib.Path(__file__).with_name("aquarium_feed.py"))
feed = importlib.util.module_from_spec(spec)
spec.loader.exec_module(feed)

SHOW = """Result=success
Id=a.service
ActiveState=inactive
InactiveExitTimestampMonotonic=90000000

Result=exit-code
Id=b.service
ActiveState=activating
InactiveExitTimestampMonotonic=0
"""


class Feed(unittest.TestCase):
    def test_jobs(self):
        cfg = {"host": "box", "jobs": [["a.service", "A\tb", "diver"], ["b.service", "B", "turtle"], ["gone.service", "C", "diver"], ["a.service", "D", "shark"]]}
        self.assertEqual(feed.job_lines(cfg, feed.parse_units(SHOW), 100.0), ["job\tbox\ta\tA b\tdiver\t0\t0\t10", "job\tbox\tb\tB\tturtle\t1\t1\t"])

    def test_agents(self):
        part = lambda **n: {"agents": {"buckets": [{"key": "004", "levels": {"buckets": [{"key": k, "doc_count": v} for k, v in n.items()]}}]}}
        rows = [(4, "reef-pc", "Workstations", "active", 990, "Linux Mint", "22.3 (Zena)"), (5, "lap", None, "disconnected", None, "Microsoft Windows 11 Pro", "10.0.1")]
        got = feed.agent_lines(rows, {"day": part(high=7, informational=20), "hour": part(high=1, low=2)}, 1000)
        self.assertEqual(got[0], "agent\t004\treef-pc\tWorkstations\t1\t10\tLinux Mint 22.3 (Zena)\t0\t7\t0\t0\t0\t1\t3")
        self.assertEqual(got[1].split("\t")[3:7], ["default", "0", "1000", "Windows 11 Pro"])
        self.assertEqual(len(got[1].split("\t")), 14)

    def test_a_strange_indexer_name_is_refused(self):
        for name in ("a b", "x/../y", "h:1", ""):
            with self.assertRaises(ValueError):
                feed.ask_indexer({"indexer": name})

    def test_the_examples_are_valid(self):
        for f in pathlib.Path(__file__).parent.glob("example-*.json"):
            cfg = feed.json.loads(f.read_text())
            self.assertTrue(cfg["host"] and cfg["allow"])
            self.assertTrue(all(len(j) == 3 and j[2] in feed.FIGURES for j in cfg["jobs"]))

    def test_serving(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = tmp + "/s"
            pathlib.Path(path).write_text("aquarium 1\n")
            feed.Handler.path_out = path
            srv = feed.http.server.HTTPServer(("127.0.0.1", 0), feed.Handler)
            threading.Thread(target=srv.serve_forever, daemon=True).start()
            url = f"http://127.0.0.1:{srv.server_port}/"

            def code():
                try:
                    return urllib.request.urlopen(url, timeout=5).status
                except urllib.error.HTTPError as e:
                    return e.code

            self.assertEqual(code(), 403)
            feed.Handler.allowed = {"127.0.0.1"}
            self.assertEqual(code(), 200)
            os.utime(path, (time.time() - 300,) * 2)
            self.assertEqual(code(), 503)
            srv.shutdown()


unittest.main()
