"""Brickloft's picture generator: a small HTTP service on this computer's
loopback that draws stained-glass pictures for the editor's Generated
stained glass (docs/generator.md).

The protocol is phase 9's (docs/plan/trellis.md, section 2.1), its picture
stage alone:

    GET  /v1/health                 the service's state
    POST /v1/pictures               {"prompt", "seed", "width", "height"[, "image", "keep"]} -> 202 {"job"}
    GET  /v1/jobs/<id>              {"state", "stage", "done", "of", "error"}
    POST /v1/jobs/<id>/cancel       202
    GET  /v1/jobs/<id>/picture      image/png

Every request carries `Authorization: Bearer <token>` (the token is made at
first start and written where the editor reads it, see start.sh) and a
`Host` of 127.0.0.1 or localhost on the port; a request with an `Origin`
header is refused, as no web page has reason to call this service. Bodies
are held to 8 MB (a picture to extend is sent in one). Answers are sent
chunked, for the reason mcp.rs gives (a virus scanner's web shield removed
Content-Length from local answers).

Nothing leaves the computer: the service binds 127.0.0.1 only, sets the
Hugging Face libraries offline before importing them, and after the model
loads refuses any outgoing connection but to the loopback (trellis.md 3.7).

Run `python3 service.py --fake` for a stand-in that draws a test pattern
with no model, for testing the editor's side; see docs/generator.md.
"""

import argparse
import base64
import http.server
import json
import logging
import os
import secrets
import socket
import struct
import sys
import threading
import time
import zlib

# (before any library that could reach the network is imported: trellis.md 3.7)
os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("HF_HUB_DISABLE_TELEMETRY", "1")
os.environ.setdefault("DO_NOT_TRACK", "1")
os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")

PORT = 7879
PROTOCOL = 1
VERSION = "0.1.0"
MOST_BODY = 8 << 20
MOST_PROMPT = 2000
RESULT_KEEP_SECONDS = 600

log = logging.getLogger("generator")


def png_bytes(width, height, rows):
    """A PNG of `rows` (each a bytes of width * 3 RGB) with the standard library alone."""
    raw = b"".join(b"\x00" + r for r in rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")


class Cancelled(Exception):
    pass


class Fake:
    """A stand-in for the model: a stained-glass test pattern (coloured
    wedges about the middle, black lead between them and round a disc),
    drawn in steps so that progress and cancelling can be seen. For
    testing the editor's side with no model installed."""

    missing = []
    gpu = None

    def draw(self, job, prompt, seed, width, height, image=None, keep=None):
        palette = [(40, 80, 200), (190, 30, 50), (30, 150, 80), (240, 170, 40), (120, 50, 160), (242, 232, 200)]
        steps = 8
        job.stage, job.of = "picture", steps
        for step in range(steps):
            job.check()
            time.sleep(0.15)
            job.done = step + 1
        import math

        rows = []
        cx, cy = width / 2, height / 2
        r = min(width, height) * 0.33
        for y in range(height):
            row = bytearray()
            for x in range(width):
                dx, dy = x - cx, y - cy
                d = math.hypot(dx, dy)
                a = (math.atan2(dy, dx) + math.pi) / (2 * math.pi) * 12 + seed % 3
                lead = abs(d - r) < 3 or (d < r and abs(a - round(a)) * 2 * math.pi * d / 12 < 2.5) or (d >= r and (x % 96 < 5 or y % 96 < 5))
                c = (12, 12, 14) if lead else palette[(int(a) + (0 if d < r else 3)) % len(palette)]
                row += bytes(c)
            rows.append(bytes(row))
        job.stage = "decode"
        return png_bytes(width, height, rows)


class Job:
    def __init__(self):
        self.id = secrets.token_hex(16)
        self.state = "running"
        self.stage = "load"
        self.done = 0
        self.of = 1
        self.error = None
        self.picture = None
        self.cancel = threading.Event()
        self.ended = None

    def check(self):
        if self.cancel.is_set():
            raise Cancelled()

    def told(self):
        return {"state": self.state, "stage": self.stage, "done": self.done, "of": self.of, "error": {"code": self.error} if self.error else None}


class Service:
    def __init__(self, backend, token, host):
        self.backend = backend
        self.token = token
        self.hosts = {f"127.0.0.1:{PORT}", f"localhost:{PORT}"} if host is None else {host}
        self.jobs = {}
        self.lock = threading.Lock()

    def busy(self):
        return any(j.state == "running" for j in self.jobs.values())

    def health(self):
        state = "busy" if self.busy() else "idle"
        return {"service": "brickloft-generator", "protocol": PROTOCOL, "version": VERSION, "state": state, "missing": list(self.backend.missing), "gpu": self.backend.gpu}

    def submit(self, body):
        """A job from a request's body, checked by allowlist: (status, answer)."""
        allowed = {"prompt", "seed", "width", "height", "image", "keep"}
        if not isinstance(body, dict) or set(body) - allowed:
            return 400, {"error": "bad_request"}
        prompt = body.get("prompt")
        if not isinstance(prompt, str) or not prompt.strip():
            return 400, {"error": "prompt_empty"}
        if len(prompt) > MOST_PROMPT or any(ord(c) < 32 for c in prompt):
            return 400, {"error": "prompt_too_long"}
        seed, width, height = body.get("seed", 0), body.get("width", 1024), body.get("height", 1024)
        if not all(isinstance(v, int) and not isinstance(v, bool) for v in (seed, width, height)) or not 0 <= seed <= 0xFFFFFFFF:
            return 400, {"error": "bad_request"}
        if not (256 <= width <= 2048 and 256 <= height <= 2048 and width % 16 == 0 and height % 16 == 0 and width * height <= 1600 * 1600):
            return 400, {"error": "bad_request"}
        image, keep = None, None
        if "image" in body:
            try:
                image = base64.b64decode(body["image"], validate=True)
            except Exception:
                return 400, {"error": "bad_request"}
            keep = body.get("keep")
            if not image.startswith(b"\x89PNG") or not (isinstance(keep, list) and len(keep) == 2 and all(isinstance(k, (int, float)) and 0.2 <= k <= 1.0 for k in keep)):
                return 400, {"error": "bad_request"}
        if self.backend.missing:
            return 503, {"error": "models_missing"}
        with self.lock:
            if self.busy():
                return 409, {"error": "busy"}
            job = Job()
            self.jobs[job.id] = job
            # (old results go: kept ten minutes, or until there are more than eight)
            now = time.time()
            for old in [j for j in self.jobs.values() if j.ended and (now - j.ended > RESULT_KEEP_SECONDS)][:]:
                self.jobs.pop(old.id, None)
        log.info("job %s: prompt of %d characters, seed %d, %dx%d%s", job.id, len(prompt), seed, width, height, ", extending" if image else "")
        threading.Thread(target=self.run, args=(job, prompt, seed, width, height, image, keep), daemon=True).start()
        return 202, {"job": job.id}

    def run(self, job, prompt, seed, width, height, image, keep):
        started = time.time()
        try:
            job.picture = self.backend.draw(job, prompt, seed, width, height, image, keep)
            job.state = "done"
            log.info("job %s: done in %.1f s", job.id, time.time() - started)
        except Cancelled:
            job.state = "cancelled"
            log.info("job %s: cancelled", job.id)
        except MemoryError:
            job.state, job.error = "failed", "not_enough_memory"
            log.error("job %s: out of memory; close other programs using the graphics card", job.id)
        except Exception as e:  # noqa: BLE001 (every failure is logged with what to do, and the job ends)
            out_of_memory = "out of memory" in str(e).lower()
            job.state, job.error = "failed", "not_enough_memory" if out_of_memory else "model_failed"
            log.error("job %s: failed at %s: %s: %s. %s", job.id, job.stage, type(e).__name__, e, "Close other programs using the graphics card." if out_of_memory else "See the lines above; run with --verbose for more.")
        finally:
            job.ended = time.time()


class Handler(http.server.BaseHTTPRequestHandler):
    server_version = "brickloft-generator"
    protocol_version = "HTTP/1.1"

    def log_message(self, format, *args):  # noqa: A002 (the base class's name)
        log.debug("%s %s", self.address_string(), format % args)

    def answer(self, status, body, kind="application/json"):
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Transfer-Encoding", "chunked")
        self.send_header("Connection", "close")
        self.end_headers()
        for at in range(0, len(data), 1 << 16):
            part = data[at:at + (1 << 16)]
            self.wfile.write(b"%x\r\n" % len(part) + part + b"\r\n")
        self.wfile.write(b"0\r\n\r\n")
        self.close_connection = True

    def refused(self):
        """Why the request is refused before its body is read, or None."""
        service = self.server.service
        if self.headers.get("Origin") is not None:
            return 403, {"error": "unauthorised"}
        if self.headers.get("Host") not in service.hosts:
            return 403, {"error": "unauthorised"}
        given = self.headers.get("Authorization", "")
        if not secrets.compare_digest(given.encode(), f"Bearer {service.token}".encode()):
            return 401, {"error": "unauthorised"}
        return None

    def do_GET(self):  # noqa: N802 (the base class's name)
        refusal = self.refused()
        if refusal:
            return self.answer(*refusal)
        service = self.server.service
        parts = self.path.split("/")
        if self.path == "/v1/health":
            return self.answer(200, service.health())
        if len(parts) in (4, 5) and parts[1:3] == ["v1", "jobs"]:
            job = service.jobs.get(parts[3])
            if job is None:
                return self.answer(404, {"error": "bad_request"})
            if len(parts) == 4:
                return self.answer(200, job.told())
            if parts[4] == "picture":
                return self.answer(200, job.picture, "image/png") if job.picture else self.answer(409, {"error": "bad_request"})
        self.answer(404, {"error": "bad_request"})

    def do_POST(self):  # noqa: N802
        refusal = self.refused()
        if refusal:
            return self.answer(*refusal)
        try:
            length = int(self.headers.get("Content-Length", ""))
        except ValueError:
            return self.answer(400, {"error": "bad_request"})
        if length > MOST_BODY or length < 0:
            return self.answer(413, {"error": "bad_request"})
        raw = self.rfile.read(length)
        service = self.server.service
        parts = self.path.split("/")
        if self.path == "/v1/pictures":
            try:
                body = json.loads(raw)
            except ValueError:
                return self.answer(400, {"error": "bad_request"})
            return self.answer(*service.submit(body))
        if len(parts) == 5 and parts[1:3] == ["v1", "jobs"] and parts[4] == "cancel":
            job = service.jobs.get(parts[3])
            if job is None:
                return self.answer(404, {"error": "bad_request"})
            job.cancel.set()
            return self.answer(202, {})
        self.answer(404, {"error": "bad_request"})


def guard_network():
    """After the model is loaded: any connection but to the loopback fails loudly (trellis.md 3.7)."""
    connect = socket.socket.connect

    def loopback_only(self, address):
        host = address[0] if isinstance(address, tuple) else address
        if host not in ("127.0.0.1", "::1", "localhost") and self.family in (socket.AF_INET, socket.AF_INET6):
            raise ConnectionRefusedError(f"the generator makes no network connection (to {host})")
        return connect(self, address)

    socket.socket.connect = loopback_only


def token_at(folder):
    """The service's token: read from `folder`/token, made there at first start (mode 0600)."""
    path = os.path.join(folder, "token")
    if os.path.exists(path):
        with open(path) as f:
            token = f.read().strip()
        if len(token) >= 32:
            return token
    token = secrets.token_hex(24)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(token)
    return token


def main():
    parser = argparse.ArgumentParser(description="Brickloft's picture generator (docs/generator.md)")
    parser.add_argument("--fake", action="store_true", help="draw a test pattern with no model, for testing the editor")
    parser.add_argument("--data", default=os.path.expanduser("~/brickloft-generator/data"), help="the folder of the token, the logs and the models")
    parser.add_argument("--port", type=int, default=PORT)
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args()
    os.makedirs(os.path.join(args.data, "logs"), exist_ok=True)
    logging.basicConfig(level=logging.DEBUG if args.verbose else logging.INFO, format="%(asctime)s %(levelname)s %(message)s", handlers=[logging.StreamHandler(sys.stdout), logging.FileHandler(os.path.join(args.data, "logs", "service.log"))])
    token = token_at(args.data)
    if args.fake:
        backend = Fake()
    else:
        from model import ZImage  # (imported only here: torch and diffusers take seconds, and the fake needs neither)

        backend = ZImage(os.path.join(args.data, "models"))
    guard_network()
    global PORT
    PORT = args.port
    server = http.server.ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    server.service = Service(backend, token, None if args.port == 7879 else f"127.0.0.1:{args.port}")
    log.info("listening on 127.0.0.1:%d%s; Ctrl+C to stop", args.port, " (fake: a test pattern, no model)" if args.fake else "")
    if backend.missing:
        log.warning("the model is not downloaded (%s): run ./install.sh --models", ", ".join(backend.missing))
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        log.info("stopped")


if __name__ == "__main__":
    main()
