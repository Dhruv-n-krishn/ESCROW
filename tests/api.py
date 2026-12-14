"""Run after cargo build. Each test uses an isolated file and ephemeral port."""
import json
import os
import subprocess
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
SAMPLE = json.loads((ROOT / "body.json").read_text())


class Api(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.db = directory.name + "/test.sqlite3"
        self.start()

    def start(self):
        server = subprocess.Popen(
            [ROOT / "target/debug/escrow-backend"],
            env=dict(os.environ, ESCROW_PORT="0", ESCROW_DB=self.db),
            stdout=subprocess.PIPE, text=True,
        )
        self.addCleanup(self.stop, server)
        self.server = server
        self.url = server.stdout.readline().strip().split()[-1] + "/lockbox"

    @staticmethod
    def stop(server):
        if server.poll() is None:
            server.terminate()
            server.wait(timeout=5)
        server.stdout.close()

    def call(self, suffix="", token=None, data=None, method="GET"):
        headers = {"Content-Type": "application/json"}
        if token:
            headers["Authorization"] = "Bearer " + token
        body = json.dumps(data).encode() if data else None
        try:
            response = urlopen(Request(self.url + suffix, body, headers, method=method), timeout=10)
        except HTTPError as error:
            response = error
        with response:
            return response.status, json.load(response)

    def create(self, **fields):
        status, box = self.call(data={**SAMPLE, **fields}, method="POST")
        self.assertEqual(status, 201)
        return "/" + box["id"], box["buyer_token"], box["seller_token"]

    def test_validation(self):
        for fields in [{"amount": 0}, {"amount": -1}, {"buyer_id": SAMPLE["seller_id"]},
                       {"deadline": "2001-01-01T00:00:00Z"}]:
            self.assertEqual(self.call(data={**SAMPLE, **fields}, method="POST")[0], 400)

    def test_roles(self):
        path, buyer, seller = self.create()
        self.assertEqual(self.call(path)[0], 403)
        self.assertEqual(self.call(path + "/history", "incorrect")[0], 403)
        self.assertEqual(self.call(path + "/buyer-sign", seller, method="POST")[0], 403)
        self.assertEqual(self.call(path + "/seller-sign", buyer, method="POST")[0], 403)
        self.assertEqual(self.call(path, self.create()[1])[0], 403)

    def test_order_and_restart(self):
        for first, second in [("seller", "buyer"), ("buyer", "seller")]:
            path, buyer, seller = self.create()
            tokens = dict(buyer=buyer, seller=seller)
            for role, expected in [(first, "LOCKED"), (second, "UNLOCKED")]:
                result = self.call(path + "/" + role + "-sign", tokens[role], method="POST")[1]
                self.assertEqual(result["status"], expected)
                self.assertNotIn("buyer_token", result)
            self.stop(self.server)
            self.start()
            self.assertEqual(self.call(path, buyer)[1]["status"], "UNLOCKED")
            events = self.call(path + "/history", seller)[1]
            self.assertEqual([e["sequence"] for e in events], [1, 2, 3])
            self.assertEqual([e["action"] for e in events],
                             ["CREATED", first.upper()+"_APPROVED", second.upper()+"_APPROVED"])

    def test_racing_approvals(self):
        path, buyer, _ = self.create()
        with ThreadPoolExecutor(2) as pool:
            responses = pool.map(lambda _: self.call(path+"/buyer-sign", buyer, method="POST")[0], range(2))
            self.assertEqual(sorted(responses), [200, 409])
        self.assertEqual(len(self.call(path + "/history", buyer)[1]), 2)

    def test_deadline(self):
        deadline = datetime.now(timezone.utc) + timedelta(seconds=1)
        path, buyer, _ = self.create(deadline=deadline.isoformat())
        time.sleep(1.1)
        self.assertEqual(self.call(path, buyer)[1]["status"], "EXPIRED")
        self.assertEqual(self.call(path+"/buyer-sign", buyer, method="POST")[0], 410)


if __name__ == "__main__":
    unittest.main(verbosity=2)
