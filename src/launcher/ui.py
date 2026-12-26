"""Tkinter launcher UI for Ghost of Tsushima Co-op Story."""
from __future__ import annotations

import queue
import threading
import tkinter as tk
from tkinter import filedialog, messagebox, ttk
from typing import Optional

from config import Config, default_exe_candidates
from inject import launch_game
from lan import ClientConnection, HostRoom, discover_rooms

BG = "#14181d"
PANEL = "#1c2229"
LINE = "#2c3540"
TEXT = "#e6edf3"
MUTED = "#8b98a5"
ACCENT = "#c8a45c"
OK = "#6fbf73"
BAD = "#e06c75"


class LauncherApp:
    def __init__(self, root: tk.Tk):
        self.root = root
        self.root.title("Ghost of Tsushima - Co-op Story")
        self.root.geometry("960x620")
        self.root.minsize(860, 560)
        self.root.configure(bg=BG)
        self.cfg = Config.load()
        self.events: queue.Queue = queue.Queue()
        self.room: Optional[HostRoom] = None
        self.client = ClientConnection(self.events)
        self.host_ready = True
        self.guest_ready = False
        self.connected = False
        self.guest_chat: list[str] = []
        self.host_chat: list[str] = []

        self._build_ui()
        self._refresh_settings_status()
        self.root.after(100, self._poll_events)

    # ---------- UI construction ----------
    def _build_ui(self):
        style = ttk.Style(self.root)
        try:
            style.theme_use("clam")
        except tk.TclError:
            pass
        for name, opts in {
            "TFrame": {"background": BG},
            "TLabel": {"background": BG, "foreground": TEXT},
            "TEntry": {"fieldbackground": PANEL, "foreground": TEXT,
                       "bordercolor": LINE, "insertcolor": TEXT},
            "TButton": {"background": PANEL, "foreground": TEXT, "bordercolor": LINE},
            "TNotebook": {"background": BG, "bordercolor": LINE},
            "TNotebook.Tab": {"background": PANEL, "foreground": MUTED,
                              "padding": (14, 6)},
        }.items():
            style.configure(name, **opts)
        style.map("TNotebook.Tab", background=[("selected", BG)], foreground=[("selected", TEXT)])
        style.map("TButton", background=[("active", "#2b333d")])

        head = tk.Frame(self.root, bg=BG)
        head.pack(fill="x", padx=18, pady=(14, 6))
        tk.Label(head, text="GHOST OF TSUSHIMA  /  CO-OP STORY", bg=BG, fg=ACCENT,
                 font=("Segoe UI", 13, "bold")).pack(side="left")
        self.status_var = tk.StringVar(value="")
        tk.Label(head, textvariable=self.status_var, bg=BG, fg=MUTED,
                 font=("Segoe UI", 9)).pack(side="right")

        self.tabs = ttk.Notebook(self.root)
        self.tabs.pack(fill="both", expand=True, padx=18, pady=6)
        self.tab_host = ttk.Frame(self.tabs)
        self.tab_join = ttk.Frame(self.tabs)
        self.tab_settings = ttk.Frame(self.tabs)
        self.tabs.add(self.tab_host, text="Host")
        self.tabs.add(self.tab_join, text="Join")
        self.tabs.add(self.tab_settings, text="Settings")
        self.tabs.bind("<<NotebookTabChanged>>", lambda _e: self._update_action())

        self._build_host_tab()
        self._build_join_tab()
        self._build_settings_tab()

        footer = tk.Frame(self.root, bg=BG)
        footer.pack(fill="x", padx=18, pady=(6, 14))
        self.footer_hint = tk.Label(footer, text="", bg=BG, fg=MUTED,
                                    font=("Segoe UI", 9), anchor="w", justify="left")
        self.footer_hint.pack(side="left", fill="x", expand=True)
        self.action_btn = tk.Button(footer, text="Play", width=14, height=2,
                                    bg=ACCENT, fg="#14181d", font=("Segoe UI", 10, "bold"),
                                    relief="flat", cursor="hand2", command=self._on_action)
        self.action_btn.pack(side="right")
        self._update_action()

    def _panel(self, parent, title: str):
        box = tk.LabelFrame(parent, text=title, bg=PANEL, fg=MUTED,
                            font=("Segoe UI", 9, "bold"), bd=1, highlightbackground=LINE)
        return box

    def _build_host_tab(self):
        top = tk.Frame(self.tab_host, bg=BG)
        top.pack(fill="x", pady=(10, 8))
        tk.Label(top, text="Room name", bg=BG, fg=TEXT).pack(side="left")
        self.host_room_name = tk.StringVar(value="Tsushima Co-op")
        ttk.Entry(top, textvariable=self.host_room_name, width=22).pack(side="left", padx=(6, 18))
        tk.Label(top, text="Password (optional)", bg=BG, fg=TEXT).pack(side="left")
        self.host_password = tk.StringVar()
        ttk.Entry(top, textvariable=self.host_password, show="*", width=18).pack(side="left", padx=6)
        self.host_create_btn = ttk.Button(top, text="Create Room", command=self._host_create)
        self.host_create_btn.pack(side="left", padx=6)
        self.host_close_btn = ttk.Button(top, text="Close Room", command=self._host_close,
                                         state="disabled")
        self.host_close_btn.pack(side="left")

        body = tk.Frame(self.tab_host, bg=BG)
        body.pack(fill="both", expand=True)
        left = self._panel(body, "Players")
        left.pack(side="left", fill="both", expand=True, padx=(0, 8))
        hdr = tk.Frame(left, bg=PANEL)
        hdr.pack(fill="x", padx=8, pady=(6, 2))
        tk.Label(hdr, text="Player", bg=PANEL, fg=MUTED, width=18, anchor="w").pack(side="left")
        tk.Label(hdr, text="Ready", bg=PANEL, fg=MUTED, width=10, anchor="w").pack(side="left")
        tk.Label(hdr, text="Moderation", bg=PANEL, fg=MUTED, anchor="e").pack(side="right")
        self._host_players = tk.Frame(left, bg=PANEL)
        self._host_players.pack(fill="both", expand=True, padx=8, pady=(0, 6))

        right = self._panel(body, "Room Chat")
        right.pack(side="right", fill="both", expand=True)
        self.host_chat_box = tk.Text(right, bg=PANEL, fg=TEXT, font=("Segoe UI", 9),
                                     height=10, state="disabled", wrap="word",
                                     highlightbackground=LINE)
        self.host_chat_box.pack(fill="both", expand=True, padx=6, pady=(6, 4))
        hr = tk.Frame(right, bg=PANEL)
        hr.pack(fill="x", padx=6, pady=(0, 6))
        self.host_chat_entry = ttk.Entry(hr)
        self.host_chat_entry.pack(side="left", fill="x", expand=True)
        ttk.Button(hr, text="Send", width=7, command=self._host_send_chat).pack(side="left", padx=6)
        self.host_chat_entry.bind("<Return>", lambda _e: self._host_send_chat())

    def _build_join_tab(self):
        top = tk.Frame(self.tab_join, bg=BG)
        top.pack(fill="x", pady=(10, 8))
        tk.Label(top, text="LAN Rooms", bg=BG, fg=TEXT).pack(side="left")
        ttk.Button(top, text="Refresh", command=self._join_refresh).pack(side="left", padx=8)
        self.join_rooms = ttk.Treeview(self.tab_join, columns=("host", "players", "locked", "address"),
                                       show="headings", height=6)
        for col, label, w in (("#0", "Room", 180), ("host", "Host", 120),
                              ("players", "Players", 70), ("locked", "Password", 80),
                              ("address", "Address", 130)):
            self.join_rooms.heading(col, text=label)
            self.join_rooms.column(col, width=w, anchor="w")
        self.join_rooms.pack(fill="x", padx=0, pady=(0, 8))
        self.join_rooms.bind("<<TreeviewSelect>>", lambda _e: self._fill_manual_from_selection())

        manual = tk.Frame(self.tab_join, bg=BG)
        manual.pack(fill="x", pady=(0, 8))
        tk.Label(manual, text="Address", bg=BG, fg=TEXT).pack(side="left")
        self.join_addr = tk.StringVar()
        ttk.Entry(manual, textvariable=self.join_addr, width=22).pack(side="left", padx=6)
        tk.Label(manual, text="Port", bg=BG, fg=TEXT).pack(side="left")
        self.join_port = tk.StringVar(value=str(self.cfg.port))
        ttk.Entry(manual, textvariable=self.join_port, width=7).pack(side="left", padx=6)
        tk.Label(manual, text="Password", bg=BG, fg=TEXT).pack(side="left", padx=(10, 0))
        self.join_password = tk.StringVar()
        ttk.Entry(manual, textvariable=self.join_password, show="*", width=14).pack(side="left", padx=6)
        self.join_connect_btn = ttk.Button(manual, text="Join Room", command=self._join_connect)
        self.join_connect_btn.pack(side="left", padx=6)
        self.join_leave_btn = ttk.Button(manual, text="Leave", command=self._join_leave,
                                         state="disabled")
        self.join_leave_btn.pack(side="left")

        body = tk.Frame(self.tab_join, bg=BG)
        body.pack(fill="both", expand=True)
        right = self._panel(body, "Room Chat")
        right.pack(fill="both", expand=True)
        self.join_chat_box = tk.Text(right, bg=PANEL, fg=TEXT, font=("Segoe UI", 9),
                                     height=10, state="disabled", wrap="word",
                                     highlightbackground=LINE)
        self.join_chat_box.pack(fill="both", expand=True, padx=6, pady=(6, 4))
        jr = tk.Frame(right, bg=PANEL)
        jr.pack(fill="x", padx=6, pady=(0, 6))
        self.join_chat_entry = ttk.Entry(jr)
        self.join_chat_entry.pack(side="left", fill="x", expand=True)
        ttk.Button(jr, text="Send", width=7, command=self._join_send_chat).pack(side="left", padx=6)
        self.join_chat_entry.bind("<Return>", lambda _e: self._join_send_chat())

    def _build_settings_tab(self):
        f = self.tab_settings
        box = self._panel(f, "Identity & Paths")
        box.pack(fill="x", pady=(10, 8), padx=2)
        rows = [
            ("Username", "username", "file"),
            ("Save location", "save_path", "save"),
            ("Game executable (.exe)", "exe_path", "exe"),
        ]
        self.settings_vars = {}
        self.settings_status = {}
        for i, (label, key, kind) in enumerate(rows):
            tk.Label(box, text=label, bg=PANEL, fg=TEXT, width=22, anchor="w").grid(
                row=i, column=0, padx=10, pady=8, sticky="w")
            var = tk.StringVar(value=getattr(self.cfg, key))
            self.settings_vars[key] = var
            entry = ttk.Entry(box, textvariable=var, width=62)
            entry.grid(row=i, column=1, padx=4, pady=8, sticky="ew")
            var.trace_add("write", lambda *_a, k=key: self._on_setting_changed(k))
            if kind == "save":
                ttk.Button(box, text="Browse...", width=11,
                           command=self._browse_save).grid(row=i, column=2, padx=6, pady=8)
            elif kind == "exe":
                ttk.Button(box, text="Browse...", width=11,
                           command=self._browse_exe).grid(row=i, column=2, padx=6, pady=8)
            st = tk.Label(box, text="", bg=PANEL, fg=MUTED, anchor="w")
            st.grid(row=i, column=3, padx=10, pady=8, sticky="w")
            self.settings_status[key] = st
        box.columnconfigure(1, weight=1)

        net = self._panel(f, "Network (reserved)")
        net.pack(fill="x", padx=2)
        nf = tk.Frame(net, bg=PANEL)
        nf.pack(fill="x", padx=10, pady=8)
        tk.Label(nf, text="Room TCP port", bg=PANEL, fg=TEXT).pack(side="left")
        self.cfg_port = tk.StringVar(value=str(self.cfg.port))
        ttk.Entry(nf, textvariable=self.cfg_port, width=8).pack(side="left", padx=6)
        tk.Label(nf, text="Discovery UDP port", bg=PANEL, fg=TEXT).pack(side="left", padx=(14, 0))
        self.cfg_disc_port = tk.StringVar(value=str(self.cfg.discovery_port))
        ttk.Entry(nf, textvariable=self.cfg_disc_port, width=8).pack(side="left", padx=6)
        ttk.Button(nf, text="Save Settings", command=self._save_settings).pack(side="right")

        bans = self._panel(f, "Banned players (persistent per host)")
        bans.pack(fill="both", expand=True, pady=(8, 0), padx=2)
        bf = tk.Frame(bans, bg=PANEL)
        bf.pack(fill="both", expand=True, padx=8, pady=8)
        self.ban_list = tk.Listbox(bf, bg=PANEL, fg=TEXT, height=4,
                                   highlightbackground=LINE, selectbackground="#2b333d")
        self.ban_list.pack(side="left", fill="both", expand=True)
        ttk.Button(bf, text="Unban", command=self._unban).pack(side="left", padx=8)
        self._refresh_bans()

    # ---------- settings ----------
    def _on_setting_changed(self, key: str):
        setattr(self.cfg, key, self.settings_vars[key].get())
        self._refresh_settings_status()

    def _refresh_settings_status(self):
        checks = {
            "username": self.cfg.identity_ok(),
            "save_path": self.cfg.save_ok(),
            "exe_path": self.cfg.exe_ok(),
        }
        for key, (ok, msg) in checks.items():
            lbl = self.settings_status[key]
            lbl.config(text=("OK: " if ok else "INVALID: ") + msg,
                       fg=OK if ok else BAD)
        self._update_action()

    def _save_settings(self):
        try:
            self.cfg.port = int(self.cfg_port.get())
            self.cfg.discovery_port = int(self.cfg_disc_port.get())
        except ValueError:
            messagebox.showerror("Settings", "Ports must be numbers")
            return
        self.cfg.username = self.settings_vars["username"].get().strip()
        self.cfg.save_path = self.settings_vars["save_path"].get().strip()
        self.cfg.exe_path = self.settings_vars["exe_path"].get().strip()
        self.cfg.save()
        self._refresh_settings_status()
        self.status_var.set("Settings saved")

    def _browse_save(self):
        path = filedialog.askdirectory(title="Select save folder",
                                       initialdir=self.cfg.save_path or None)
        if path:
            self.settings_vars["save_path"].set(path)

    def _browse_exe(self):
        path = filedialog.askopenfilename(title="Select GhostOfTsushima.exe",
                                          defaultextension=".exe",
                                          filetypes=[("Executable", "*.exe")])
        if path:
            self.settings_vars["exe_path"].set(path)

    def _refresh_bans(self):
        self.ban_list.delete(0, "end")
        for b in self.cfg.bans:
            self.ban_list.insert("end", b)

    def _unban(self):
        sel = self.ban_list.curselection()
        if sel:
            self.cfg.remove_ban(self.ban_list.get(sel[0]))
            self._refresh_bans()

    # ---------- host ----------
    def _host_create(self):
        ok, msg = self.cfg.settings_ok()
        if not ok:
            messagebox.showerror("Cannot host", msg)
            return
        self.cfg.save()
        self.room = HostRoom(self.cfg, self.host_room_name.get(), self.host_password.get(),
                             self.events)
        self.room.host_ready = self.host_ready
        self.room.start()
        self.host_create_btn.config(state="disabled")
        self.host_close_btn.config(state="normal")
        self._update_action()

    def _host_close(self):
        if self.room:
            self.room.close()
            self.room = None
        self.host_create_btn.config(state="normal")
        self.host_close_btn.config(state="disabled")
        for w in self._host_players.winfo_children():
            w.destroy()
        self._update_action()

    def _host_render_roster(self, players):
        for w in self._host_players.winfo_children():
            w.destroy()
        for p in players:
            pid = p["id"]
            row = tk.Frame(self._host_players, bg=PANEL)
            row.pack(fill="x", pady=3)
            tk.Label(row, text=p["name"], bg=PANEL, fg=TEXT, width=18,
                     anchor="w").pack(side="left")
            tk.Label(row, text="Ready" if p["ready"] else "Not Ready", bg=PANEL,
                     fg=OK if p["ready"] else MUTED, width=10, anchor="w").pack(side="left")
            if p.get("is_host"):
                tk.Label(row, text="(you)", bg=PANEL, fg=MUTED, anchor="e").pack(side="right")
                continue
            btns = tk.Frame(row, bg=PANEL)
            btns.pack(side="right")
            for label, cmd in (("Kick", lambda i=pid: self.room and self.room.kick(i)),
                               ("Mute" if not p["muted"] else "Unmute",
                                lambda i=pid, m=not p["muted"]: self.room and self.room.mute(i, m)),
                               ("Ban", lambda i=pid: self.room and self.room.ban(i))):
                tk.Button(btns, text=label, bg="#2b333d", fg=TEXT, bd=0, padx=6,
                          activebackground="#3a4552", command=cmd).pack(side="left", padx=2)

    def _append_chat(self, widget, lines, sender, text):
        lines.append(f"{sender}: {text}")
        widget.config(state="normal")
        widget.insert("end", f"{sender}: {text}\n")
        widget.see("end")
        widget.config(state="disabled")

    def _host_send_chat(self):
        text = self.host_chat_entry.get().strip()
        if text and self.room:
            self.host_chat_entry.delete(0, "end")
            self.room.send_chat(text)

    def _host_toggle_ready(self):
        self.host_ready = not self.host_ready
        if self.room:
            self.room.set_host_ready(self.host_ready)
        self._update_action()

    # ---------- join ----------
    def _join_refresh(self):
        def worker():
            rooms = discover_rooms(self.cfg.discovery_port)
            self.events.put({"type": "rooms", "rooms": rooms})
        threading.Thread(target=worker, daemon=True).start()

    def _fill_manual_from_selection(self):
        sel = self.join_rooms.selection()
        if not sel:
            return
        vals = self.join_rooms.item(sel[0], "values")
        if len(vals) >= 4:
            self.join_addr.set(vals[3])
            self.join_port.set(str(self.cfg.port))
            self.join_password.set("" if vals[2] == "No" else self.join_password.get())

    def _join_connect(self):
        ok, msg = self.cfg.identity_ok()
        if not ok:
            messagebox.showerror("Cannot join", msg)
            return
        ok, msg = self.cfg.save_ok()
        if not ok:
            messagebox.showerror("Cannot join", msg)
            return
        addr = self.join_addr.get().strip()
        if not addr:
            messagebox.showerror("Cannot join", "Select a LAN room or enter an address")
            return
        try:
            port = int(self.join_port.get().strip() or self.cfg.port)
            self.cfg.save()
            self.client.connect(addr, port, self.cfg.username.strip(), self.join_password.get())
            self.join_connect_btn.config(state="disabled")
            self.join_leave_btn.config(state="normal")
        except (ValueError, OSError) as e:
            messagebox.showerror("Connection failed", str(e))

    def _join_leave(self):
        self.client.close()
        self.connected = False
        self.guest_ready = False
        self.join_connect_btn.config(state="normal")
        self.join_leave_btn.config(state="disabled")
        self._update_action()

    def _join_send_chat(self):
        text = self.join_chat_entry.get().strip()
        if text and self.connected:
            self.join_chat_entry.delete(0, "end")
            self.client.send_chat(text)

    def _join_toggle_ready(self):
        self.guest_ready = not self.guest_ready
        self.client.set_ready(self.guest_ready)
        self._update_action()

    # ---------- bottom-right action ----------
    def _update_action(self):
        tab = self.tabs.index(self.tabs.select())
        ok, msg = self.cfg.settings_ok()
        if tab == 0:  # Host
            players = self.room.roster() if self.room else []
            all_ready = bool(players) and all(p["ready"] for p in players)
            enabled = ok and self.room is not None and all_ready
            self.action_btn.config(text="Play", state="normal" if enabled else "disabled")
            hint = ("Room active - all players ready" if enabled else
                    "Play requires: valid settings, an active room, and every player Ready")
        elif tab == 1:  # Join
            id_ok, id_msg = self.cfg.identity_ok()
            save_ok, save_msg = self.cfg.save_ok()
            enabled = self.connected and id_ok and save_ok
            self.action_btn.config(text="Not Ready" if self.guest_ready else "Ready",
                                   state="normal" if enabled else "disabled")
            hint = ("Ready to join when host presses Play" if self.guest_ready else
                    "Connect to a room with valid username and save to toggle Ready")
        else:
            self.action_btn.config(text="Play", state="disabled")
            hint = "Configure username, save location, and game executable"
        self.footer_hint.config(text=hint)
        self.status_var.set("" if ok else msg)

    def _on_action(self):
        tab = self.tabs.index(self.tabs.select())
        if tab == 0:
            if not self.room:
                return
            self.room.start_session()
            launch_game(self.cfg.exe_path, "host", self.status_var.set)
        elif tab == 1:
            self._join_toggle_ready()

    # ---------- event pump ----------
    def _poll_events(self):
        try:
            while True:
                ev = self.events.get_nowait()
                self._handle_event(ev)
        except queue.Empty:
            pass
        self.root.after(100, self._poll_events)

    def _handle_event(self, ev):
        typ = ev.get("type")
        if typ == "roster":
            if self.room:
                self._host_render_roster(ev["players"])
            self._update_action()
        elif typ == "chat":
            if self.tabs.index(self.tabs.select()) == 0:
                self._append_chat(self.host_chat_box, self.host_chat,
                                  ev.get("sender", ""), ev.get("text", ""))
            else:
                self._append_chat(self.join_chat_box, self.guest_chat,
                                  ev.get("sender", ""), ev.get("text", ""))
        elif typ == "rooms":
            self.join_rooms.delete(*self.join_rooms.get_children())
            for r in ev.get("rooms", []):
                self.join_rooms.insert("", "end", text=r["name"],
                                       values=(r.get("host", ""), r.get("players", "?"),
                                               "Yes" if r.get("locked") else "No",
                                               r.get("address", "")))
        elif typ == "connected":
            self.connected = True
            self.status_var.set(f"Connected to {ev.get('room', '')}")
            self._update_action()
        elif typ == "disconnected":
            self.connected = False
            self.guest_ready = False
            self.join_connect_btn.config(state="normal")
            self.join_leave_btn.config(state="disabled")
            self.status_var.set("Disconnected from room")
            self._update_action()
        elif typ == "error":
            self.status_var.set(ev.get("message", "Error"))
            if "banned" in ev.get("message", "").lower() or "password" in ev.get("message", "").lower():
                messagebox.showerror("Room", ev["message"])
        elif typ == "start":
            self.status_var.set("Host started the session - launching game...")
            if self.tabs.index(self.tabs.select()) == 1:
                launch_game(self.cfg.exe_path, "guest", self.status_var.set)


def main():
    root = tk.Tk()
    LauncherApp(root)
    root.mainloop()


if __name__ == "__main__":
    main()
