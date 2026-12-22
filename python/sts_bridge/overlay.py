"""The agent's end of the bridge mod's overlay: one UDP socket to the port on 127.0.0.1 that ``launch`` picked and passed to
the game's JVM (``-Dselfsts.hud.port``: the name is the mod's, from the HUD, the overlay's first panel, removed 2026-12-17).
The win-probability panel (`sts_bridge.wtrack`), the advisor with its log and deck panels (`sts_bridge.advisor`) and the
recovery's requests for the game's state (`sts_bridge.recover`) each send their own JSON datagrams through a `Sender`; the
mod's ``HudOverlay`` (``java/bridge-mod``) reads them and draws.
"""

from __future__ import annotations

import json
import socket


class Sender:
    """One UDP socket sending to 127.0.0.1:``port``. `send` never raises: with nobody listening
    (an older mod jar, the game gone) the datagram is dropped."""

    def __init__(self, port: int):
        self.addr = ("127.0.0.1", int(port))
        self.sock = None
        try:
            self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        except OSError:
            pass
        self.errors = 0

    def send(self, obj: dict) -> bool:
        try:
            data = json.dumps(obj, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
            self.sock.sendto(data, self.addr)
            return True
        except Exception:  # noqa: BLE001 - OSError (refused, unreachable), or no socket at all
            self.errors += 1
            return False

    def close(self) -> None:
        try:
            if self.sock is not None:
                self.sock.close()
        except OSError:
            pass
