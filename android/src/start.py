import sys


def play(root):
    import base64
    import binascii
    import gc
    import json
    import socket
    import threading
    import time
    from functools import lru_cache

    import mobile_advisor
    from sts_bridge import agent, net, overlay
    from sts_bridge.compare import PLAYER_CLASS
    from sts_bridge.networks import load
    from sts_bridge.seeds import get_string

    networks = load()
    out = root / "latest"
    out.mkdir(exist_ok=True)
    for name in ("steps.ndjson", "messages.ndjson", "agent.log", "result.json",
                 "divergence.json", "w.ndjson", "recover.ndjson", "advisor.ndjson"):
        (out / name).unlink(missing_ok=True)

    port = int((root / "port").read_text())
    with socket.create_connection(("127.0.0.1", port), timeout=30) as client:
        client.settimeout(None)
        client.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        lock = threading.Lock()

        def send(line):
            with lock:
                client.sendall((line + "\n").encode("utf8"))

        class Overlay:
            def __init__(self, port):
                self.errors = 0

            def send(self, data):
                try:
                    send("@hud " + json.dumps(data, ensure_ascii=True, separators=(",", ":")))
                    return True
                except OSError:
                    self.errors += 1
                    return False

            def close(self):
                pass

        # The desktop bridge uses UDP for panels and state requests. Amethyst routes
        # both through the same loopback stream as the game's commands.
        overlay.Sender = Overlay
        mobile_advisor.install(Overlay)
        # Keep only the current character's immutable exports across reloads.
        net.Net.load = staticmethod(lru_cache(maxsize=3)(net.Net.load))

        class RunPaused(BaseException):
            """Leave the current shadow from either recv() or drain(), keeping the socket open."""

        class LocalLink(agent.Link):
            initial_state = None

            def _take(self, item):
                state = super()._take(item)
                if state is not None and state.get("apotheosis_pause"):
                    raise RunPaused()
                return state

            def recv(self):
                if self.initial_state is not None:
                    state = self.initial_state
                    self.initial_state = None
                    return state
                return super().recv()

            def log(self, message):
                super().log(message)
                print(message)

            def send(self, command):
                self.messages.command(round(time.monotonic() - self.t0, 3), command)
                send(command)

        class FrameReader:
            def __init__(self, stream):
                self.stream = stream

            def readline(self):
                for attempt in range(3):
                    data = self.stream.readline()
                    if not data:
                        return ""
                    try:
                        checksum, encoded = data.rstrip(b"\r\n").split(b" ", 1)
                        raw = base64.b64decode(encoded, validate=True)
                        if binascii.crc32(raw) != int(checksum, 16):
                            raise ValueError("frame checksum mismatch")
                        text = raw.decode("ascii")
                        json.loads(text)
                        return text + "\n"
                    except ValueError as exc:
                        print("Invalid game state", attempt + 1, exc)
                        if attempt == 2:
                            raise
                        # Refresh the snapshot without repeating any game action.
                        send("state")

        def attach(link, first):
            current = first["game_state"]
            character = next((name for name, value in PLAYER_CLASS.items()
                              if value == current["class"]), None)
            network = networks.of_class(character)
            if network is None:
                raise ValueError(f"No Android network for {current['class']}")
            seed = int(current["seed"])
            job = dict(mode="shadow", seed=get_string(seed), seed_long=seed,
                       ascension=int(current["ascension_level"]),
                       character=character, caps=network.caps,
                       policy="net", model=str(root / network.model),
                       w_model=str(root / network.w) if network.w else None,
                       v_model=str(root / network.v) if network.v else None,
                       final_act=bool(current["selfsts"]["final_act"]), stop="none",
                       search="off", predict=False, fps=15, pause=0.05, delay=0.5,
                       out=str(out), attach=True, advisor=True, advisor_win={"local": True},
                       mobile_root=str(root),
                       advisor_port=1, w_port=1, canon_port=1, recover="always")
            link.initial_state = first
            print("Start", character, network.name, job["seed"], job["ascension"],
                  current.get("floor"), current.get("screen_type"))
            result = agent.run_shadow(job, link)
            print("Session result", result.get("ok"), result.get("why"))
            (out / "result.json").write_text(json.dumps(result, indent=2))
            return result

        with client.makefile("rb") as stream:
            sys.stdin = FrameReader(stream)
            link = LocalLink(out)
            send("ready")
            last_class = None
            while True:
                try:
                    first = link.recv()
                    if first is None:
                        break
                    if not first.get("in_game"):
                        continue
                    character = first["game_state"]["class"]
                    if character != last_class:
                        net.Net.load.cache_clear()
                        last_class = character
                    result = attach(link, first)
                    if not result.get("ok"):
                        client.shutdown(socket.SHUT_RDWR)
                        break
                    # A terminal run can still send end-screen frames before the menu.
                    while link.recv() is not None:
                        pass
                    break
                except RunPaused:
                    # run_shadow's finally closes its advisor, W display and pending search.
                    link.initial_state = link.kept = None
                    link.canons.clear()
                    link.messages.flush()
                # The exception's traceback no longer holds the previous combat state.
                gc.collect()
                print("Waiting for Continue")
                send("@paused")


def main(root, mode):
    print("Python", sys.version)

    import numpy as np
    from sts_env._native import canonical_fields_json

    print("NumPy", np.__version__)
    fields = canonical_fields_json()[0]
    (root / "canonical_fields.json").write_text(fields, encoding="utf8")
    if mode == "local":
        play(root)
    else:
        import json

        from sts_bridge.networks import load
        from sts_bridge.seeds import get_long
        from sts_bridge.tests.fake_game import _end_to_end

        character = mode if mode in ("ironclad", "silent") else "ironclad"
        policy = "biased" if mode == "biased" else "net"
        network = load().of_class(character)
        model = root / network.model
        result = _end_to_end(model, policy, character, 20, get_long("12345"),
                             "act_end", True, 600)
        print(result)
        (root / "result.json").write_text(json.dumps(result))
        if not result["ok"]:
            raise RuntimeError(result["why"])


if __name__ == "__main__":
    directory = sys.argv[2]
    sys.stdout = sys.stderr = open(f"{directory}/python.log", "w", encoding="utf8", buffering=1)
    sys.path[:0] = [f"{directory}/dyn", f"{directory}/site"]

    import traceback
    from pathlib import Path

    try:
        main(Path(directory), sys.argv[1])
    except (BrokenPipeError, ConnectionResetError):
        print("Game closed the local link")
    except BaseException:
        traceback.print_exc()
        raise
