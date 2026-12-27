#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The moment the demo shows, for screenshots.sh and run.sh:

    tools/demo/moment.py [--hour H] [--plain]
    tools/demo/moment.py --self-test

prints the time and the time zone to run Sioul in, "2026-10-07T14:05:00+02:00
DEMO-02", or "none none" when no weekday is close enough.

A weekday at 14:xx, else another hour of work (15, 10, 9, 11, 16), or the
hour asked (`--hour 19`: after the demo's work hours), whatever the day it
is: in a zone a whole number of hours from UTC (the day view draws its hours
on UTC's) and at most a day away; the minutes are the clock's. Sioul runs in
that zone (TZ=DEMO-hh, a fixed offset), which it reads as the system does,
and the demo profile is made for that moment (make-demo.py --now). From
Saturday 16:00 to Sunday 10:00 (UTC) no weekday is close enough at 14:00.

Sioul's clock is the computer's, so a weekend reaches a weekday only through
a far zone (a Sunday afternoon's Monday is at UTC+23:00), and Settings ▸ Hours
shows it. `--plain`, for the guide's pictures (screenshots.sh), takes only
the offsets real zones have, UTC-12:00 to UTC+14:00: then no hour of work is
close enough from Saturday 05:00 to Sunday 19:00 (UTC), and the pictures wait.
"""

import argparse
from datetime import datetime, timedelta, timezone


# The offsets real zones have (Baker Island's UTC-12:00 to Line Islands' UTC+14:00).
PLAIN = (-12, 14)


def moment(real: datetime, hours: tuple[int, ...], plain: bool = False) -> str:
    """`real`, a UTC time to the minute, seen at the first of `hours` that a weekday within a day has;
    with `plain`, only in a zone whose offset real zones have."""
    west, east = PLAIN if plain else (-23, 23)
    for hour in hours:
        found = []
        for days in (-1, 0, 1):
            offset = hour - real.hour + 24 * days
            # A fixed offset stays within a day (Python's limit, and POSIX's).
            if west <= offset <= east and (real + timedelta(hours=offset)).weekday() < 5:
                found.append(offset)
        if found:
            offset = min(found, key=abs)
            local = real.astimezone(timezone(timedelta(hours=offset)))
            # POSIX writes the offset the other way round: DEMO-02 is two hours east.
            return f"{local.isoformat()} DEMO{'-' if offset >= 0 else '+'}{abs(offset):02d}"
    return "none none"


def hour(text: str) -> int:
    """An hour of the day, as --hour takes it."""
    if not text.isdigit() or int(text) > 23:
        raise argparse.ArgumentTypeError(f"an hour, 0 to 23, not {text!r}")
    return int(text)


WORK = (14, 15, 10, 9, 11, 16)


def self_test() -> None:
    utc = timezone.utc
    # Wednesday 23 December 2026, 12:05 UTC: 14:05 two hours east.
    assert moment(datetime(2026, 12, 23, 12, 5, tzinfo=utc), WORK) == "2026-12-23T14:05:00+02:00 DEMO-02"
    assert moment(datetime(2026, 12, 23, 12, 5, tzinfo=utc), WORK, plain=True) == "2026-12-23T14:05:00+02:00 DEMO-02"
    # Sunday 27 December 2026, 15:00 UTC: Monday 14:00 only through UTC+23:00, which no zone has.
    sunday = datetime(2026, 12, 27, 15, 0, tzinfo=utc)
    assert moment(sunday, WORK) == "2026-12-28T14:00:00+23:00 DEMO-23", moment(sunday, WORK)
    assert moment(sunday, WORK, plain=True) == "none none"
    # Sunday 20:00 UTC: Monday 10:00 at UTC+14:00, the farthest east a zone is.
    assert moment(datetime(2026, 12, 27, 20, 0, tzinfo=utc), WORK, plain=True) == "2026-12-28T10:00:00+14:00 DEMO-14"
    # Saturday 04:30 UTC: Friday 16:30 at UTC-12:00, the farthest west.
    assert moment(datetime(2026, 12, 26, 4, 30, tzinfo=utc), WORK, plain=True) == "2026-12-25T16:30:00-12:00 DEMO+12"
    # Every minute of a week, plain: a weekday's hour of work in a real zone, or none only from
    # Saturday 05:00 to Sunday 19:00 UTC, the window the docstring and screenshots.sh say.
    start = datetime(2026, 12, 21, 0, 0, tzinfo=utc)
    for step in range(7 * 24 * 4):
        real = start + timedelta(minutes=15 * step)
        said = moment(real, WORK, plain=True)
        waits = (real.weekday() == 5 and real.hour >= 5) or (real.weekday() == 6 and real.hour < 19)
        if said == "none none":
            assert waits, real
            continue
        assert not waits, (real, said)
        local = datetime.fromisoformat(said.split()[0])
        assert local.weekday() < 5 and local.hour in WORK and -12 * 3600 <= local.utcoffset().total_seconds() <= 14 * 3600, (real, said)
    print("moment.py: self-test passed")


def main() -> None:
    parser = argparse.ArgumentParser(description="The moment the demo shows: its time and its time zone.")
    parser.add_argument("--hour", type=hour, metavar="H", help="this hour of a weekday, rather than one of work")
    parser.add_argument("--plain", action="store_true", help="only in a zone whose offset real zones have (UTC-12:00 to UTC+14:00)")
    parser.add_argument("--self-test", action="store_true", help="check the choice on known moments")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    hours = (args.hour,) if args.hour is not None else WORK
    print(moment(datetime.now(timezone.utc).replace(second=0, microsecond=0), hours, args.plain))


if __name__ == "__main__":
    main()
