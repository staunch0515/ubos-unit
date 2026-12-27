#!/usr/bin/env python3
"""What the scripts of the PH-4 acceptance kit share (PH-4 step 5, DEC-137).

The kit of PH-4 is built on the kit of PH-3 (`verify/acceptance/ph3/`): the checks, the
signed reports, the Server over HTTPS and the host facts are those of its `kit.py`, which
is imported here, not copied. This module adds

- the report of the PH-4 kit (`"kit": "ph4-acceptance"`, written to `verify/reports/ph4-5/`);
- `LeaveWatch`: everything the `leave` Buk holds on a Server, read before and after a
  step and compared — the comparison of PH-4 step 4 (`verify/ops/ph4-4/run.py`, whose
  `leave_state`, `differences`, `State` and `Buk` are used), on the people of the PH-3
  acceptance instead of the sample organisation;
- the date table of the acceptance by people.

As a command:

    python3 verify/acceptance/ph4/kit4.py dates 2027-02-01 [people.json]
    python3 verify/acceptance/ph4/kit4.py check FILE... [--key <public key, hex>]

`dates DAY1` prints the days D1 … D4, every slot of the rooms checklists (UTC as the pages
show it, and Beijing time) and the leave periods of the leave scenarios that are run again;
`people.json` is the people file of PH-3, for its holidays. `check` verifies the signature
of reports of this kit and of the PH-3 kit.

Standard library only, plus `openssl`. Python 3.11 or later.
"""

import datetime
import importlib.util
import json
import os
import sys
import types

HERE = os.path.dirname(os.path.abspath(__file__))
PH3 = os.path.join(os.path.dirname(HERE), "ph3")
sys.path.insert(0, PH3)
import kit  # noqa: E402  (the kit of PH-3)

sys.path.insert(0, os.path.join(kit.ROOT, "verify", "scenarios", "server"))   # scn_packages (Ubtp)

ROOT = kit.ROOT
REPORTS = os.path.join(ROOT, "verify", "reports", "ph4-5")
LEAVE_DIST = kit.DIST
ROOMS_DIST = os.path.join(ROOT, "buks", "rooms", "dist")
NAME = "ph4-acceptance"
check = kit.check

# what of `leave` is data of the organisation: it stays equal across every step of the upgrade
DATA = ("objects", "ledger", "balances", "pending", "inbox_items")
# what the Buk shipped and how it is installed: equal unless the Buk itself is upgraded
PACKAGE = ("shipped", "record")
# what the build of the node and of the web client decide: equal unless the release changes
SERVED = ("classes", "inbox")


def load(name, *path):
    """A script of the repository as a module (its directory is not a package)."""
    if name in sys.modules:
        return sys.modules[name]
    spec = importlib.util.spec_from_file_location(name, os.path.join(ROOT, *path))
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def ops44():
    """The step-4 operations harness (`verify/ops/ph4-4/run.py`): the comparison of `leave`."""
    return load("ops_ph4_4", "verify", "ops", "ph4-4", "run.py")


def ph3(name):
    """A script of the PH-3 kit as a module (`admin_setup`, `run_host`)."""
    return load("ph3_" + name, "verify", "acceptance", "ph3", name + ".py")


def report(part, title, exits, started, simulated=None, **more):
    """A report of the PH-4 kit: the report of the PH-3 kit under the name of this one."""
    rep = kit.report(part, title, exits, started, simulated=simulated, **more)
    rep.update({"kit": NAME, "phase": "PH-4", "step": "5", "decision": "DEC-137", "item": "VER-SCN-4540"})
    return rep


def relabel(rep, part, exits, **more):
    """A report made by a runner of the PH-3 kit, as a report of this kit (before it is signed)."""
    rep.update({"kit": NAME, "phase": "PH-4", "step": "5", "decision": "DEC-137", "item": "VER-SCN-4540",
                "part": part, "exit": exits, "runner_of": "verify/acceptance/ph3"})
    rep.update(more)
    return rep


# ---- leave before and after --------------------------------------------------------------------

class _Leave:
    """What `leave_state` of the step-4 harness asks of the leave organisation, for the people
    of the PH-3 acceptance (`~/ubos-acceptance/state.json`): every read as the person."""

    def __init__(self, api, people, hr_password=None):
        import scn_packages as sp
        self.emp = {p["code"]: p for p in people}
        hr = next(p for p in people if p["role"] == "hr")
        self.info = {"hr_approver": hr["code"]}
        self.tokens, self.sessions, self.not_signed_in = {}, {}, []
        for p in people:
            try:
                self.tokens[p["code"]] = api.sign_in(p["username"], hr_password if p is hr and hr_password else p["password"])
            except SystemExit:
                # the person changed the initial password: their inbox is not read
                self.tokens[p["code"]] = None
                self.not_signed_in.append(p["code"])
        if self.tokens[hr["code"]] is None:
            raise SystemExit("the HR approver %s does not sign in with the password of the state directory: "
                             "--ask-hr-password" % hr["username"])
        self.sessions[hr["code"]] = sp.Ubtp(api, self.tokens[hr["code"]])

    def port(self, who, target, name, params=None):
        r = self.sessions[who].mutate({"port": {"target": target, "name": name, "params": params or {}}})
        return (r["body"]["result"], None) if r["type"] == "result" else (None, r["body"])


class LeaveWatch:
    """Everything `leave` holds on the Server, for a comparison before and after a step."""

    def __init__(self, api, admin, people, hr_password=None):
        self.api, self.admin, self.people, self.hr_password = api, admin, people, hr_password

    def snapshot(self):
        import scn_packages as sp
        ops = ops44()
        token = self.api.sign_in(*self.admin)
        h = types.SimpleNamespace(http=self.api.http, admin_token=token)
        state = ops.State(h, sp.Ubtp(self.api, token))
        version = state.record("leave").get("version")
        if not version:
            raise SystemExit("the leave Buk is not installed on %s" % self.api.base)
        buk = ops.Buk(LEAVE_DIST, "leave", version)
        leave = _Leave(self.api, self.people, self.hr_password)
        snap, platform = ops.leave_state(h, state, leave, buk)
        items = {}
        for code, text in snap["inbox"].items():
            try:
                box = json.loads(text)
                items[code] = json.dumps({k: sorted(x.get("pending_change_id", "") for x in box.get(k, []))
                                          for k in ("approvals", "requested")}, sort_keys=True)
            except ValueError:
                items[code] = text
        snap["inbox_items"] = items
        return {"version": version, "archive_root": buk.archive["root"], "state": snap, "platform": platform,
                "inbox_not_read": leave.not_signed_in}

    @staticmethod
    def counts(snap):
        s = snap["state"]
        return {"objects": len(s["objects"]), "shipped": len(s["shipped"]), "classes": len(s["classes"]),
                "ledger_accounts": len(s["ledger"]), "balances": len(s["balances"]),
                "pending_changes": len([x for x in s["pending"].values() if x == "pending"]),
                "inboxes": len(s["inbox"]) - len(snap["inbox_not_read"])}

    @staticmethod
    def compare(before, after, parts):
        """The differences of the named parts (empty when they are equal)."""
        b = {k: before["state"][k] for k in parts}
        a = {k: after["state"][k] for k in parts}
        return ops44().differences(b, a)

    @staticmethod
    def digest(snap, parts=DATA):
        """A hash per part, for the report."""
        return {k: kit.hashlib.sha256(kit.canonical(snap["state"][k]).encode()).hexdigest() for k in parts}


# ---- the date table ----------------------------------------------------------------------------

def dates(day1, people_file=None):
    """The date table of the PH-4 acceptance by people (checklists/00-overview-zh.md)."""
    holidays = set()
    if people_file:
        with open(people_file, encoding="utf-8") as fh:
            holidays = set(json.load(fh).get("holidays", []))
    one = datetime.timedelta(days=1)

    def business(d):
        return d.weekday() < 5 and d.isoformat() not in holidays

    def after(d, n):
        while n:
            d += one
            n -= business(d)
        return d

    d1 = datetime.date.fromisoformat(day1)
    if not business(d1):
        sys.exit("%s is not a business day" % day1)
    d = [d1, after(d1, 1), after(d1, 2), after(d1, 3)]
    m = d[2]                                    # the day of the meetings: D3

    def slot(day, lo, hi):
        bj = lambda t: "%02d:%s" % (int(t[:2]) + 8, t[3:])  # noqa: E731
        return "%s %s-%s UTC (Beijing %s-%s)" % (day.isoformat(), lo, hi, bj(lo), bj(hi))

    rooms = [
        ("B1", "D1", "R1", "Atlas", slot(m, "02:00", "03:00"), "Design review", "SCN-701: confirmed at once"),
        ("X1", "D1", "R1", "Atlas", slot(m, "02:05", "03:00"), "X", "SCN-701 A1: refused, invalid_slot"),
        ("X2", "D1", "R1", "Atlas", slot(d[0], "00:00", "00:15"), "X", "SCN-701 A2: refused, slot_in_past"),
        ("X3", "D1", "R4", "Atlas", slot(m, "02:30", "03:30"), "Planning", "SCN-702: refused, room_occupied (02:00-03:00)"),
        ("B2", "D1", "R4", "Atlas", slot(m, "03:00", "04:00"), "Planning", "SCN-702: confirmed (touching slot)"),
        ("B3", "D1", "R4", "Birch", slot(m, "02:00", "03:00"), "Interviews", "SCN-702: confirmed (another room)"),
        ("B4", "D1", "R1", "Boardroom", slot(m, "05:00", "07:00"), "Offsite", "SCN-703: pending, R2 approves"),
        ("X4", "D1", "R4", "Boardroom", slot(m, "06:00", "08:00"), "Workshop", "SCN-703: refused, room_occupied"),
        ("B5", "D1", "R4", "Boardroom", slot(m, "08:00", "09:00"), "Workshop", "SCN-703 A1: pending, R2 rejects (Board meeting)"),
        ("B6", "D1", "R2", "Boardroom", slot(m, "09:00", "10:00"), "Managers", "SCN-703 A3: pending with R3, who approves"),
        ("B7", "D1", "R1", "Boardroom", slot(d[1], "01:00", "01:30"), "Expiry test", "SCN-705 A1: nobody decides; expired at D2 01:00 UTC"),
        ("B9", "D1", "R1", "Atlas", slot(d[1], "01:00", "01:15"), "Stand-up", "SCN-704 A3: confirmed; on D2 its slot has ended"),
        ("B8", "D2", "R4", "Atlas", slot(m, "02:00", "03:00"), "Retro", "SCN-704: confirmed after R1 cancelled B1"),
        ("M2", "D2", "R4", "Atlas", slot(m, "02:30", "03:30"), "(move of B2)", "SCN-704 A4: refused, room_occupied"),
        ("M2", "D2", "R4", "Atlas", slot(m, "04:00", "05:00"), "(move of B2)", "SCN-704 A4: accepted"),
        ("M6", "D2", "R2", "Boardroom", slot(m, "10:00", "11:00"), "(move of B6)", "SCN-704 A5: pending again, R3 approves again"),
        ("B10", "D2", "R1", "Boardroom", slot(m, "11:00", "12:00"), "Review", "SCN-705: pending; R2 rejects the decision by the API"),
        ("B11", "D2", "R4", "Boardroom", slot(m, "11:00", "12:00"), "Review 2", "SCN-705: pending; R4 withdraws from the inbox"),
        ("B12", "D2", "R1", "Atlas", slot(m, "06:00", "07:00"), "Sync", "SCN-706: a free slot of the calendar, confirmed"),
        ("B13", "D2", "R1", "Boardroom", slot(m, "12:00", "13:00"), "Quarter review", "SCN-707: pending; R2 approves beside a leave approval"),
        ("B14", "D2", "R4", "Birch", slot(m, "04:00", "05:00"), "Onboarding", "SCN-707: confirmed, in the session of the leave request L9"),
    ]
    # the leave periods: business days from the Monday two weeks after D4 on
    start = d[3] + datetime.timedelta(days=14)
    while start.weekday() != 0:
        start += one
    pool, x = [], start
    while len(pool) < 34:
        if business(x):
            pool.append(x)
        x += one
    saturday = pool[20] + one
    while saturday.weekday() != 5:
        saturday += one
    leave = [
        ("L0", "D1", "A1", "annual", pool[0], pool[0], "SCN-608 (2.0 -> 2.1): submitted before the upgrade, pending across it, approved after"),
        ("L1", "D1", "A1", "sick", pool[2], pool[3], "SCN-601: 2 days, the manager approves"),
        ("L2", "D1", "A1", "sick", pool[5], pool[5], "SCN-601 A2: 1 day, the manager rejects"),
        ("L3", "D1", "A1", "annual", pool[21], pool[31], "SCN-602: 11 business days, refused (insufficient_balance)"),
        ("L4", "D1", "A1", "annual", saturday, saturday + one, "SCN-602 A4: refused (no_business_days)"),
        ("L5", "D1", "A1", "sick", pool[7], pool[10], "SCN-603: 4 days, manager then department head"),
        ("L6", "D1", "A2", "sick", pool[2], pool[4], "SCN-604: the manager's own request, 3 days, the head approves"),
        ("L7", "D1", "A1", "annual", pool[12], pool[12], "SCN-605: 1 day, the manager does not act; escalates on D4"),
        ("L8", "D2", "A1", "sick", pool[14], pool[15], "SCN-606: 2 days, approved, then withdrawn"),
        ("L9", "D2", "A1", "annual", pool[17], pool[17], "SCN-707: 1 day, approved by A2 (= R2) in the inbox that also holds B13"),
    ]
    for n, x in enumerate(d, 1):
        print("D%d  %s  %s%s" % (n, x.isoformat(), x.strftime("%A"), {3: "   (the day of the meetings)",
              4: "   (only the end of SCN-605 of leave, after 08:00 Beijing)"}.get(n, "")))
    print("rooms: every time is UTC, as the pages show and take it; Beijing time is UTC + 8")
    for code, day, who, room, when, title, what in rooms:
        print("%-3s %s %s %-9s %s  %-14s %s" % (code, day, who, room, when, title, what))
    print("SCN-705 A1: B7 is submitted on D1 and expires at %sT01:00Z (09:00 in Beijing on D2); nobody decides it" % d[1].isoformat())
    print("leave (run again on the PH-4 release; the steps are those of the PH-3 checklists):")
    for code, day, who, kind, first, last, what in leave:
        print("%-3s %s %s %-6s %s .. %s  %s" % (code, day, who, kind, first.isoformat(), last.isoformat(), what))
    print("SCN-605: L7 is submitted on D1, is due at the end of D3 (%s) and escalates at %sT00:00Z "
          "(08:00 in Beijing on D4)" % (d[2].isoformat(), d[3].isoformat()))
    last = max(r[5] for r in leave)
    if last.year != d1.year or (d[3].month, d[3].day) >= (12, 30):
        print("WARNING: the table crosses the end of the year %d: every leave request must lie in the leave year of the "
              "acceptance, and the window must not touch 31 December — choose another D1" % d1.year)
        return 1
    return 0


def main():
    args = [x for x in sys.argv[1:] if not x.startswith("--")]
    key = sys.argv[sys.argv.index("--key") + 1] if "--key" in sys.argv else None
    if key in args:
        args.remove(key)
    if args and args[0] == "dates" and len(args) >= 2:
        return dates(args[1], args[2] if len(args) > 2 else None)
    if not args or args[0] != "check" or len(args) < 2:
        sys.exit(__doc__)
    bad = 0
    for path in args[1:]:
        try:
            rep = json.load(open(path, encoding="utf-8"))
        except (OSError, ValueError) as e:
            print("%-60s unreadable: %s" % (path, e))
            bad += 1
            continue
        if not isinstance(rep, dict) or rep.get("kit") not in (NAME, "ph3-acceptance"):
            print("%-60s not a report of the kit (an evidence file named by one)" % path)
            continue
        ok = kit.verified(rep, key)
        bad += not ok
        note = "" if rep.get("acceptance_evidence", True) else "  [dry run: not acceptance evidence]"
        print("%-60s signature %s  key %s  pass %s%s" % (
            path, "valid" if ok else "INVALID", (rep.get("signature") or {}).get("key", "?")[:16] + "…",
            rep.get("pass", rep.get("result")), note))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
