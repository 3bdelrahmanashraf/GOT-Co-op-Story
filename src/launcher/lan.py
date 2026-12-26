"""LAN room discovery and host-authoritative lobby/session control channel.

Protocol: newline-delimited UTF-8 JSON over TCP (control), UDP broadcast for discovery.
Messages carry a "type" field; host is the sole authority for roster, ready, moderation,
and session start. Later game-state sync can reuse this transport or a companion channel.
"""
from __future__ import annotations

import ipaddress
import json
import queue
import socket
import threading
import time
import uuid
from typing import Any, Callable, Dict, List, Optional, Tuple

PROTOCOL_VERSION = 1
DISCOVER_MAGIC = "GOTCOOP_DISCOVER"
LINE_MAX = 65536


def local_ipv4_addresses() -> List[str]:
    """Return candidate LAN IPv4 addresses, preferring private RFC1918 ranges."""
    ips: set[str] = set()
    try:
        for info in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET):
            ip = info[4][0]
            if not ip.startswith("127."):
                ips.add(ip)
    except OSError:
        pass
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("8.8.8.8", 80))
        ips.add(s.getsockname()[0])
        s.close()
    except OSError:
        pass

    def rank(ip: str):
        try:
            a = ipaddress.IPv4Address(ip)
            if ip.startswith("192.168."):
                return (0, str(a))
            if ip.startswith("10."):
                return (1, str(a))
            if a.is_private:
                return (2, str(a))  # 172.16/12 often virtual adapters (Docker/WSL)
            if a.is_loopback or a.is_link_local:
                return (4, str(a))
            return (3, str(a))
        except ValueError:
            return (5, ip)
    return sorted(ips, key=rank)


def _send_json(sock: socket.socket, msg: Dict[str, Any]) -> None:
    data = (json.dumps(msg, separators=(",", ":")) + "\n").encode("utf-8")
    sock.sendall(data)


def _recv_lines(sock: socket.socket):
    buf = b""
    while True:
        chunk = sock.recv(4096)
        if not chunk:
            return
        buf += chunk
        while b"\n" in buf:
            line, buf = buf.split(b"\n", 1)
            if not line:
                continue
            if len(line) > LINE_MAX:
                return
            try:
                yield json.loads(line.decode("utf-8"))
            except (UnicodeDecodeError, ValueError):
                continue


class HostRoom:
    """Host-side LAN room: UDP discovery responder + TCP lobby server."""

    def __init__(self, config, room_name: str, password: str, events: queue.Queue):
        self.config = config
        self.room_name = room_name.strip() or "Co-op Room"
        self.password = password
        self.events = events
        self.players: Dict[str, Dict[str, Any]] = {}  # id -> {name, key, ready, muted, conn}
        self._lock = threading.RLock()
        self._stop = threading.Event()
        self._server: Optional[socket.socket] = None
        self._discovery: Optional[socket.socket] = None
        self._threads: List[threading.Thread] = []

    def _emit(self, typ: str, **kw) -> None:
        self.events.put({"type": typ, **kw})

    def start(self) -> None:
        self._server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self._server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self._server.bind(("0.0.0.0", self.config.port))
        self._server.listen(8)
        self._server.settimeout(0.5)

        self._discovery = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self._discovery.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            self._discovery.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        except OSError:
            pass
        self._discovery.bind(("", self.config.discovery_port))
        self._discovery.settimeout(0.5)

        for fn in (self._accept_loop, self._discover_loop):
            t = threading.Thread(target=fn, daemon=True)
            t.start()
            self._threads.append(t)
        self._emit("room_created", name=self.room_name, port=self.config.port)
        self._emit_roster()

    def close(self) -> None:
        self._stop.set()
        for s in (self._server, self._discovery):
            if s:
                try:
                    s.close()
                except OSError:
                    pass
        with self._lock:
            for p in list(self.players.values()):
                try:
                    p["conn"].close()
                except OSError:
                    pass
            self.players.clear()
        self._emit("room_closed")

    def _accept_loop(self) -> None:
        while not self._stop.is_set():
            try:
                conn, addr = self._server.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            t = threading.Thread(target=self._client_loop, args=(conn, addr), daemon=True)
            t.start()
            self._threads.append(t)

    def _discover_loop(self) -> None:
        while not self._stop.is_set():
            try:
                data, addr = self._discovery.recvfrom(1024)
            except socket.timeout:
                continue
            except OSError:
                break
            if DISCOVER_MAGIC.encode() not in data:
                continue
            with self._lock:
                info = {
                    "type": "room",
                    "version": PROTOCOL_VERSION,
                    "name": self.room_name,
                    "host": self.config.username.strip() or "Host",
                    "port": self.config.port,
                    "players": len(self.players) + 1,
                    "locked": bool(self.password),
                    "addresses": local_ipv4_addresses(),
                }
            try:
                self._discovery.sendto(json.dumps(info).encode("utf-8"), addr)
            except OSError:
                pass

    def _client_loop(self, conn: socket.socket, addr: Tuple[str, int]) -> None:
        pid = uuid.uuid4().hex[:8]
        key = f"{addr[0]}"
        name = "Guest"
        try:
            conn.settimeout(300)
            it = _recv_lines(conn)
            first = next(it, None)
            if not first or first.get("type") != "join":
                return
            name = str(first.get("username", "Guest")).strip()[:24] or "Guest"
            passwd = str(first.get("password", ""))
            with self._lock:
                banned = self.config.is_banned(key) or self.config.is_banned(name.lower())
            if banned:
                _send_json(conn, {"type": "error", "message": "You are banned from this host"})
                return
            if self.password and passwd != self.password:
                _send_json(conn, {"type": "error", "message": "Incorrect room password"})
                return
            with self._lock:
                self.players[pid] = {"id": pid, "name": name, "key": key,
                                     "ready": False, "muted": False, "conn": conn}
            _send_json(conn, {"type": "welcome", "id": pid, "room": self.room_name})
            self._emit_roster()
            self._broadcast_chat(f"{name} joined the room", system=True)
            for msg in it:
                self._handle(pid, msg)
        except (OSError, StopIteration):
            pass
        finally:
            with self._lock:
                removed = self.players.pop(pid, None)
            try:
                conn.close()
            except OSError:
                pass
            if removed:
                self._emit_roster()
                self._broadcast_chat(f"{removed['name']} left the room", system=True)

    def _handle(self, pid: str, msg: Dict[str, Any]) -> None:
        typ = msg.get("type")
        with self._lock:
            p = self.players.get(pid)
            if not p:
                return
            if typ == "ready":
                p["ready"] = bool(msg.get("ready"))
                self._emit_roster()
            elif typ == "chat":
                text = str(msg.get("text", "")).strip()[:500]
                if text and not p["muted"]:
                    self._broadcast_chat(text, sender=p["name"], exclude=pid)
                    self._emit("chat", sender=p["name"], text=text)
            elif typ == "leave":
                try:
                    p["conn"].close()
                except OSError:
                    pass

    def _send_to(self, pid: str, msg: Dict[str, Any]) -> None:
        with self._lock:
            p = self.players.get(pid)
        if p:
            try:
                _send_json(p["conn"], msg)
            except OSError:
                pass

    def _broadcast(self, msg: Dict[str, Any], exclude: Optional[str] = None) -> None:
        with self._lock:
            conns = [(pid, p["conn"]) for pid, p in self.players.items() if pid != exclude]
        for pid, conn in conns:
            try:
                _send_json(conn, msg)
            except OSError:
                pass

    def _broadcast_chat(self, text: str, sender: str = "", system: bool = False,
                        exclude: Optional[str] = None) -> None:
        self._broadcast({"type": "chat", "sender": "[system]" if system else sender,
                         "text": text}, exclude=exclude)
        if system:
            self._emit("chat", sender="[system]", text=text)

    def roster(self) -> List[Dict[str, Any]]:
        with self._lock:
            host_ready = bool(getattr(self, "host_ready", True))
            out = [{"id": "host", "name": self.config.username.strip() or "Host",
                    "ready": host_ready, "muted": False, "is_host": True}]
            for p in self.players.values():
                out.append({"id": p["id"], "name": p["name"], "ready": p["ready"],
                            "muted": p["muted"], "is_host": False})
            return out

    def _emit_roster(self) -> None:
        self._emit("roster", players=self.roster())
        self._broadcast({"type": "roster", "players": self.roster()})

    def set_host_ready(self, ready: bool) -> None:
        self.host_ready = bool(ready)
        self._emit_roster()

    def send_chat(self, text: str) -> None:
        text = text.strip()[:500]
        if text:
            self._emit("chat", sender=self.config.username.strip() or "Host", text=text)
            self._broadcast_chat(text, sender=self.config.username.strip() or "Host")

    def kick(self, pid: str) -> None:
        with self._lock:
            p = self.players.pop(pid, None)
        if p:
            try:
                _send_json(p["conn"], {"type": "kicked", "reason": "Kicked by host"})
                p["conn"].close()
            except OSError:
                pass
            self._emit_roster()
            self._broadcast_chat(f"{p['name']} was kicked", system=True)

    def mute(self, pid: str, muted: bool) -> None:
        with self._lock:
            p = self.players.get(pid)
            if p:
                p["muted"] = bool(muted)
        if p:
            self._emit_roster()
            self._broadcast_chat(f"{p['name']} {'muted' if muted else 'unmuted'}", system=True)

    def ban(self, pid: str) -> None:
        with self._lock:
            p = self.players.get(pid)
        if p:
            self.config.add_ban(p["key"])
            self.config.add_ban(p["name"].lower())
            self.kick(pid)
            self._broadcast_chat(f"{p['name']} was banned", system=True)

    def start_session(self) -> List[Dict[str, Any]]:
        roster = self.roster()
        self._broadcast({"type": "start", "room": self.room_name,
                         "host": self.config.username, "players": roster,
                         "host_port": self.config.port})
        self._emit("start", players=roster)
        return roster


def discover_rooms(port: int, timeout: float = 1.2) -> List[Dict[str, Any]]:
    """Broadcast a LAN discovery request and collect host responses."""
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    sock.settimeout(0.2)
    try:
        sock.sendto(DISCOVER_MAGIC.encode(), ("255.255.255.255", port))
    except OSError:
        return []
    rooms: Dict[Tuple[str, int], Dict[str, Any]] = {}
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            data, addr = sock.recvfrom(4096)
            info = json.loads(data.decode("utf-8"))
            if info.get("type") == "room" and info.get("version") == PROTOCOL_VERSION:
                addrs = [str(a) for a in info.get("addresses", []) if a]
                info["address"] = addrs[0] if addrs else addr[0]
                rooms[(info["address"], int(info.get("port", 0)))] = info
        except (socket.timeout, OSError, ValueError, UnicodeDecodeError):
            continue
    sock.close()
    return list(rooms.values())


class ClientConnection:
    """Guest-side TCP connection to a host room."""

    def __init__(self, events: queue.Queue):
        self.events = events
        self.sock: Optional[socket.socket] = None
        self.id: Optional[str] = None
        self.room_name = ""
        self.players: List[Dict[str, Any]] = []
        self._stop = threading.Event()
        self._thread: Optional[threading.Thread] = None

    def connect(self, address: str, port: int, username: str, password: str) -> None:
        self.close()
        self.sock = socket.create_connection((address, port), timeout=5)
        self.sock.settimeout(300)
        _send_json(self.sock, {"type": "join", "username": username, "password": password})
        self._stop.clear()
        self._thread = threading.Thread(target=self._read_loop, daemon=True)
        self._thread.start()

    def _read_loop(self) -> None:
        assert self.sock is not None
        try:
            for msg in _recv_lines(self.sock):
                typ = msg.get("type")
                if typ == "welcome":
                    self.id = msg.get("id")
                    self.room_name = msg.get("room", "")
                    self.events.put({"type": "connected", "room": self.room_name})
                elif typ == "roster":
                    self.players = msg.get("players", [])
                    self.events.put({"type": "roster", "players": self.players})
                elif typ == "chat":
                    self.events.put({"type": "chat", "sender": msg.get("sender", ""),
                                     "text": msg.get("text", "")})
                elif typ == "start":
                    self.events.put({"type": "start", "host": msg.get("host", ""),
                                     "host_port": msg.get("host_port"),
                                     "players": msg.get("players", [])})
                elif typ == "error":
                    self.events.put({"type": "error", "message": msg.get("message", "Room error")})
                elif typ == "kicked":
                    self.events.put({"type": "error", "message": msg.get("reason", "Kicked")})
                    break
        except OSError:
            pass
        finally:
            self.close()
            self.events.put({"type": "disconnected"})

    def send(self, msg: Dict[str, Any]) -> None:
        if self.sock:
            try:
                _send_json(self.sock, msg)
            except OSError:
                pass

    def set_ready(self, ready: bool) -> None:
        self.send({"type": "ready", "ready": bool(ready)})

    def send_chat(self, text: str) -> None:
        text = text.strip()[:500]
        if text:
            self.send({"type": "chat", "text": text})
            self.events.put({"type": "chat", "sender": "[you]", "text": text})

    def close(self) -> None:
        self._stop.set()
        s, self.sock = self.sock, None
        if s:
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            try:
                s.close()
            except OSError:
                pass
        self.id = None
