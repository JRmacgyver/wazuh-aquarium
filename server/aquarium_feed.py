#!/usr/bin/python3 -I
"""The aquarium's data feed: a small read-only status page for one server.

    aquarium_feed.py collect CONFIG OUT   write the status file again and again
    aquarium_feed.py serve CONFIG FILE    answer HTTP requests with that file
    aquarium_feed.py once CONFIG          print the status once, for a test

Collecting and serving are separate on purpose. On the Wazuh server collecting needs root, but the
part that listens on the network runs as a user without any rights and can only hand out this one
file: names of machines, whether they are online, counts of alerts, names of scripts.
"""

import http.server
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

FIGURES = ("diver", "turtle", "mermaid")
LEVELS = ("critical", "high", "medium", "low")
MAX_AGE = 60  # seconds; an older file is not handed out as if it were current
AGENT_DB = "/var/wazuh-manager/queue/db/global.db"
CERTS = "/etc/wazuh-indexer/certs"


def clean(text):
    return " ".join(str(text or "").split())[:80] or "-"


# --- scripts -----------------------------------------------------------------


def parse_units(text):
    """The answer of `systemctl show` for several units: {name: {property: value}}."""
    units = {}
    for block in text.split("\n\n"):
        props = dict(line.split("=", 1) for line in block.splitlines() if "=" in line)
        if props.get("Id"):
            units[props["Id"]] = props
    return units


def job_lines(cfg, units, uptime):
    lines = []
    for unit, title, figure in cfg.get("jobs", []):
        p = units.get(unit)
        if not p or figure not in FIGURES:
            continue
        running = p.get("ActiveState") in ("activating", "active", "deactivating", "reloading")
        failed = p.get("Result", "success") != "success"
        # The moment it last left "inactive", in microseconds since the computer started.
        began = int(p.get("InactiveExitTimestampMonotonic") or 0) / 1e6
        age = max(0, int(uptime - began)) if began > 0 else ""
        name = unit.rsplit(".", 1)[0]
        lines.append("\t".join(["job", clean(cfg["host"]), clean(name), clean(title), figure, str(int(running)), str(int(failed)), str(age)]))
    return lines


def read_jobs(cfg):
    names = [j[0] for j in cfg.get("jobs", [])]
    if not names:
        return []
    cmd = ["systemctl", "show", "--property=Id,ActiveState,Result,InactiveExitTimestampMonotonic", "--", *names]
    out = subprocess.run(cmd, capture_output=True, text=True, timeout=10, check=True).stdout
    return job_lines(cfg, parse_units(out), time.clock_gettime(time.CLOCK_MONOTONIC))


# --- Wazuh ---------------------------------------------------------------------


def agent_rows():
    # Work on a copy, so the manager never waits for us. Only these columns: the table also holds keys.
    with tempfile.TemporaryDirectory() as tmp:
        shutil.copyfile(AGENT_DB, tmp + "/agents.db")
        db = sqlite3.connect(tmp + "/agents.db")
        try:
            return db.execute('SELECT id, name, "group", connection_status, last_keepalive, os_name, os_version FROM agent WHERE id > 0').fetchall()
        finally:
            db.close()


def alert_query():
    count = {"agents": {"terms": {"field": "wazuh.agent.id", "size": 100}, "aggs": {"levels": {"terms": {"field": "wazuh.rule.level", "size": 10}}}}}
    since = lambda t: {"range": {"@timestamp": {"gte": t}}}
    return {"size": 0, "query": since("now-24h"), "aggs": {"day": {"filter": since("now-24h"), "aggs": count}, "hour": {"filter": since("now-1h"), "aggs": count}}}


def ask_indexer(cfg):
    # The name in the indexer's certificate; the connection itself never leaves this computer.
    name = cfg.get("indexer", "127.0.0.1")
    if not re.fullmatch(r"[A-Za-z0-9.-]+", name):
        raise ValueError("indexer: a plain host name is expected")
    cmd = ["curl", "-sS", "-f", "-m", "15", "--cacert", CERTS + "/root-ca.pem", "--cert", CERTS + "/admin.pem", "--key", CERTS + "/admin-key.pem",
           "--resolve", f"{name}:9200:127.0.0.1", "-H", "Content-Type: application/json", "--data-binary", "@-",
           f"https://{name}:9200/wazuh-findings-v5-*/_search"]
    out = subprocess.run(cmd, input=json.dumps(alert_query()), capture_output=True, text=True, timeout=20, check=True).stdout
    answer = json.loads(out)
    if answer.get("timed_out") or "aggregations" not in answer:
        raise ValueError("the indexer gave no complete answer")
    return answer["aggregations"]


def counts(part):
    """{agent number: {level: count}}"""
    return {int(a["key"]): {l["key"]: l["doc_count"] for l in a["levels"]["buckets"]} for a in part["agents"]["buckets"]}


def agent_lines(rows, found, now):
    day, hour = counts(found["day"]), counts(found["hour"])
    lines = []
    for number, name, group, status, seen, os_name, os_version in rows:
        d, h = day.get(number, {}), hour.get(number, {})
        system = clean(f"{os_name or ''} {os_version or ''}".replace("Microsoft ", ""))
        if system.startswith("Windows"):
            system = " ".join(system.split()[:3])
        values = [f"{number:03}", clean(name), clean((group or "default").split(",")[0]), int(status == "active"), max(0, int(now - (seen or 0))), system]
        values += [d.get(l, 0) for l in LEVELS] + [h.get("critical", 0), h.get("high", 0), sum(h.values())]
        lines.append("\t".join(["agent", *map(str, values)]))
    return lines


# --- the two halves ------------------------------------------------------------------


def status(cfg, wazuh):
    return "\n".join(["aquarium 1", *wazuh, *read_jobs(cfg)]) + "\n"


def wazuh_lines(cfg):
    return agent_lines(agent_rows(), ask_indexer(cfg), time.time()) if cfg.get("wazuh") else []


def collect(cfg, out):
    wazuh, asked = [], 0.0
    while True:
        try:
            if time.monotonic() - asked >= 20 or not asked:
                wazuh = wazuh_lines(cfg)
                asked = time.monotonic()
            text = status(cfg, wazuh)
            with open(out + ".new", "w", encoding="utf-8") as f:
                f.write(text)
            os.chmod(out + ".new", 0o644)
            os.replace(out + ".new", out)
        except (OSError, ValueError, KeyError, sqlite3.Error, subprocess.SubprocessError) as e:
            # The old file stays and soon counts as too old: the aquarium then says so.
            print(f"could not collect: {type(e).__name__}", file=sys.stderr, flush=True)
        time.sleep(5)


class Handler(http.server.BaseHTTPRequestHandler):
    timeout = 3
    allowed = frozenset()
    path_out = ""

    def do_GET(self):
        if self.client_address[0] not in self.allowed:
            return self.answer(403, b"")
        try:
            with open(self.path_out, "rb") as f:
                fresh = time.time() - os.fstat(f.fileno()).st_mtime < MAX_AGE
                body = f.read()
        except OSError:
            fresh, body = False, b""
        return self.answer(200, body) if fresh else self.answer(503, b"")

    def answer(self, code, body):
        self.send_response(code)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def version_string(self):
        return "aquarium"

    def log_message(self, *args):
        pass


def serve(cfg, path):
    Handler.allowed, Handler.path_out = frozenset(cfg["allow"]), path
    http.server.HTTPServer((cfg.get("bind", "0.0.0.0"), cfg.get("port", 8787)), Handler).serve_forever()


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ("collect", "serve", "once"):
        sys.exit(__doc__)
    with open(sys.argv[2], encoding="utf-8") as f:
        cfg = json.load(f)
    if sys.argv[1] == "once":
        print(status(cfg, wazuh_lines(cfg)), end="")
    else:
        {"collect": collect, "serve": serve}[sys.argv[1]](cfg, sys.argv[3])


if __name__ == "__main__":
    main()
