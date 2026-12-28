#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""A demo profile for Sioul: an invented, calm and lived-in life, in English
or in French, for trying Sioul and for the documentation's screenshots.

    make-demo.py --into DIR [--now 2026-10-05T14:00+02:00] [--language en|fr] [--no-hours] [--notes-at PATH] [--no-spam] [--calls] [--scenario NAME]
                 [--bulk N [--bulk-shape light|full]] [--bulk-tasks N] [--bulk-contacts N] [--bulk-notes N] [--bulk-events N]

Writes DIR/config, DIR/data, DIR/state and DIR/cache (the four XDG folders:
run Sioul with XDG_CONFIG_HOME=DIR/config, XDG_DATA_HOME=DIR/data,
XDG_STATE_HOME=DIR/state, XDG_CACHE_HOME=DIR/cache and SIOUL_DEMO=1, which
keeps it off the network), and DIR/notes, the notes folder.

Everything is invented: the people, the companies, the messages. Addresses are
on example.org, example.com, .example, .test and .invalid hosts (RFC 2606), phone numbers in the
ranges the French regulator keeps for fiction (04 65 71, and 06 39 98,
which is Mayotte's: +262 6 39 98). Nothing is
random: the same --now gives the same files. Dates are laid around --now (by
default, now): mail of the last two weeks, a one-time code from two minutes
ago, this week's events, two months of bank movements.

--language fr writes the same life in French, thing for thing (the same
people, under French names where theirs were English; the same messages,
tasks, notes and money), with Sioul in French.
--no-hours leaves the working hours out, so the Porch asks for them.
--notes-at says where Sioul will find DIR/notes when it runs in a sandbox that
mounts it elsewhere (tools/demo/screenshots.sh mounts it at /home/demo/Notes).
Sioul's own spam filter is on, as in use: a table made by hand, two
strangers' messages it flags and one it moved into the Junk folder, waiting in
the Porch's review queue (docs/spam-filter.md). --no-spam (or SIOUL_DEMO_SPAM=0
in the environment) leaves it out.
--leave-spam (or SIOUL_DEMO_LEAVE_SPAM=1) adds two letters from proven senders
offering one click, in the Junk folder, that you said are spam, with the label
log that says it: Mail's ⚙ offers to leave their lists (docs/client.md, "Unsubscribing").
--calls (or SIOUL_DEMO_CALLS=1) adds the calls a phone of yours screened, as
the sharing brings its log to a computer: the Porch lists those it declined,
and the doctor's sheet her calls of the month (docs/porch.md, "Calls declined").
--extension (or SIOUL_DEMO_EXTENSION=1) adds an extension enabled on this
device whose sign-in was refused, with its record and the last lines of its
log: Settings ▸ Extensions shows its problem's detail and its Details…
(docs/extensions.md).
--phone-messages (or SIOUL_DEMO_PHONE_MESSAGES=1) adds the messages a phone's
notifications brought, as the sharing brings its log to a computer, with the
part "Messages from your phone" on here: the Porch's "From your phone" says
them, and the doctor's sheet her messages of the week (docs/porch.md, "From
your phone").
--stars (or SIOUL_DEMO_STARS=1) turns starred people both ways on, with three
people on the Always through list saying where each is starred (`phones`).
--texts (or SIOUL_DEMO_TEXTS=1) adds the texts a phone read and those written
here for it to send, as the sharing's part "Texts" brings them, written plain
and marked as the demo's stand-ins (crates/sioul-app/src/texts.rs, `Seal`):
the Texts page lists their conversations and says each text's state
(docs/texts.md).
--compose (or SIOUL_DEMO_COMPOSE=1) adds a message to answer on a phone's
width: a subject of more than sixty characters, replies asked to two
addresses, a copy to a third (SIOUL_GRAB_STEPS=compose, docs/building.md).
--doses-asked (or SIOUL_DEMO_DOSES_ASKED=1) leaves today's two first doses
unanswered: the morning's as due while Sioul was closed, the noon's as due
while Sioul ran but its reminder could not be shown; the Porch and the Health
page ask about each under its own question (docs/health.md).
--conflict (or SIOUL_DEMO_CONFLICT=1) adds a meeting with others that its
organizer moved onto an event of yours this afternoon, after this device
last looked: a conflict someone else's change made, which the Porch's Agenda
says once (docs/porch.md, "Agenda").
--shortfall (or SIOUL_DEMO_SHORTFALL=1) has the bank account keep more than
it holds, so that its next payment falls short: the Porch's Money says it
first (`ahead::shortfall_notices`).
--household (or SIOUL_DEMO_HOUSEHOLD=1) adds two of your people for What
reaches you's pictures: Hugo, your brother, whose card you put on Restricted
by hand, and Noé, whose card linked is on no address book of this device;
Who is in which circle says what holds each of them out (docs/attention.md).
--scenario NAME (or SIOUL_DEMO_SCENARIO=NAME) writes a scenario of tests/life/
at its start into the list Home, its dates moved by whole days so that it
starts today, and prints what to do moment by moment and what to look at
(docs/building.md, "Scenarios of a life"). NAME is a part of its file's name.
--first-day (or SIOUL_DEMO_FIRST_DAY=1) leaves the Porch's two cards of the
first days unanswered: "Join your other devices" and the topics Sioul started
from the senders it knows. Without it, the person has answered both with
"Leave as is", as on a Porch lived with.
--bulk N (or SIOUL_DEMO_BULK=N) adds N invented messages over twenty folders
of the two addresses, light ones (some 250 bytes) unless --bulk-shape full
(or SIOUL_DEMO_BULK_SHAPE=full): each as a provider delivers one, with its
servers' headers, a text and an HTML body, a PDF on one in twenty, some 15 kB.
--bulk-tasks N, --bulk-contacts N, --bulk-notes N and --bulk-events N (or
SIOUL_DEMO_BULK_TASKS and the others) add as many invented tasks, contacts,
notes and past events: a profile the size of years of use, for the
benchmarks (tools/bench/, docs/benchmarks.md). Each is made the same way at
every run: no random draw.

This computer is named "Study laptop" ("Portable du bureau" in French), as
Settings ▸ Devices ▸ Rename… names it, under a fixed id in the sharing
(share/here.toml, tied to the machine it is made on, as Sioul ties it).

DIR must be new, empty, or a demo profile made by this script: it is then
emptied first."""

import argparse
import base64
import email.header
import email.utils
import hashlib
import json
import os
import shutil
import struct
import sys
import zlib
from datetime import date, datetime, time, timedelta, timezone
from html import escape as html_escape
from pathlib import Path

# What comes before a Maildir message's flags: "!" on Windows, where ":" would
# make the rest of the name a stream of an empty file (sioul_core::maildir::INFO).
INFO = "!" if os.name == "nt" else ":"

MARK = ".sioul-demo-profile"

ME = "Noa Ferrand"
WORK = "noa@example.com"
HOME = "noa.ferrand@example.org"
# The authserv-id of the mail provider, and Sioul's own for this profile: Sioul
# writes its checks at arrival under its own name; the messages carry them
# already, so nothing is checked again (nor asked of a DNS server) when it starts.
PROVIDER = "mx.example.invalid"
SIOUL = "sioul-demo.invalid"
# Each folder's UIDVALIDITY: the inbox's, then Sent's and Archive's after it.
VALIDITY = {"work": 1712040001, "personal": 1698003302}
DAV = "cloud"
DAV_URL = "https://dav.example.invalid/"
KIND = "tag:aurelienpierre.com,2026:sioul/task-type/"
OFFICE = "tag:aurelienpierre.com,2026:sioul/needs/office-hours"

# The language of the life written: "en" or "fr" (set by --language).
LANG = "en"
# --ongoing: events over several days, as the agenda draws them once (the ongoing round);
# "quiet": the warnings for two events at once that they make set aside, for pictures of
# the agenda under them.
ONGOING = ""
# --days-off: a leave of three days from tomorrow, which the agenda draws once (the leftovers round).
DAYS_OFF = False
# --conflict: a meeting its organizer moved onto an event of yours this afternoon, said on the Porch.
CONFLICT = False
# --shortfall: the bank account keeping more than it holds, so that its next payment falls short.
SHORTFALL = False


def typo(text: str) -> str:
    """French typography, as Sioul's French strings write it: ’ for the
    apostrophe, a narrow no-break space before : ; ? ! and inside « », a
    no-break space before € and after n°."""
    text = text.replace("'", "\u2019")
    for mark in ":;?!":
        text = text.replace(" " + mark, "\u202f" + mark)
    text = text.replace("« ", "«\u202f").replace(" »", "\u202f»")
    return text.replace(" €", "\u00a0€").replace("n° ", "n°\u00a0")


def t(en: str, fr: str) -> str:
    """The text in the language of the profile."""
    return typo(fr) if LANG == "fr" else en


def street(address: str) -> str:
    """A street as each language writes it: "2 Rue de l'Exemple", "2 rue de l’Exemple"."""
    if LANG != "fr":
        return address
    number, kind, rest = address.split(" ", 2)
    return typo(f"{number} {kind.lower()} {rest}")


MONTHS_FR = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"]


def long_date(day: date, year: bool = False) -> str:
    """"25 September" or "25 septembre", "1er" for the first in French."""
    if LANG == "fr":
        text = f"{'1er' if day.day == 1 else day.day} {MONTHS_FR[day.month - 1]}"
    else:
        text = f"{day.day} {day.strftime('%B')}"
    return f"{text} {day.year}" if year else text


# --- Time -------------------------------------------------------------------

class Clock:
    """The moment the profile is made for, and the dates around it."""

    def __init__(self, now: datetime):
        self.now = now.replace(microsecond=0)
        self.zone = self.now.tzinfo
        self.today = self.now.date()
        self.monday = self.today - timedelta(days=self.today.weekday())

    def day(self, offset: int) -> date:
        return self.today + timedelta(days=offset)

    def at(self, day: date, hhmm: str) -> datetime:
        hour, minute = (int(x) for x in hhmm.split(":"))
        return datetime.combine(day, time(hour, minute), tzinfo=self.zone)

    def ago(self, hours: float = 0, minutes: float = 0) -> datetime:
        return self.now - timedelta(hours=hours, minutes=minutes)

    def weekday_before(self, offset: int) -> date:
        """`offset` days from today, moved back to the Friday when it falls on a weekend."""
        d = self.day(offset)
        while d.weekday() >= 5:
            d -= timedelta(days=1)
        return d

    def weekday_after(self, offset: int) -> date:
        d = self.day(offset)
        while d.weekday() >= 5:
            d += timedelta(days=1)
        return d

    def this_week(self, weekday: int) -> date:
        """This week's day: 0 Monday … 6 Sunday."""
        return self.monday + timedelta(days=weekday)


def unix(moment: datetime) -> int:
    return int(moment.timestamp())


def utc(moment: datetime) -> str:
    return moment.astimezone(timezone.utc).strftime("%Y%m%dT%H%M%SZ")


def mail_date(moment: datetime) -> str:
    # Senders write their own offset; the instant is what counts.
    return email.utils.format_datetime(moment.astimezone(timezone(timedelta(hours=2))))


def ics_date(day: date) -> str:
    return day.strftime("%Y%m%d")


# --- Small files: PNG and PDF, drawn here --------------------------------------

def png(width: int, height: int, pixel) -> bytes:
    """An RGB PNG; `pixel(x, y)` gives each pixel's (r, g, b)."""
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            rows.extend(pixel(x, y))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")


def sketch_png() -> bytes:
    """A homepage wireframe, pencil on paper: header, hero, three columns, footer."""
    paper, line, fill = (247, 244, 236), (120, 116, 108), (226, 221, 209)
    boxes = [(20, 16, 460, 44, False), (20, 56, 460, 150, True), (20, 162, 160, 250, False), (170, 162, 310, 250, False), (320, 162, 460, 250, False), (20, 262, 460, 284, True)]

    def pixel(x, y):
        for (x0, y0, x1, y1, shaded) in boxes:
            if x0 <= x <= x1 and y0 <= y <= y1:
                edge = x in (x0, x1) or y in (y0, y1)
                if edge:
                    return line
                if shaded and (x + y) % 6 == 0:
                    return fill
                # Text lines in the columns.
                if not shaded and y0 + 14 < y < y1 - 10 and (y - y0) % 14 in (0, 1) and x0 + 8 < x < x1 - 8 - ((y // 14) % 3) * 12:
                    return fill
                return paper
        return paper

    return png(480, 300, pixel)


def pdf(lines: list[str]) -> bytes:
    """A one-page A4 PDF with a title and a few lines, in Helvetica (Windows-1252 text)."""
    def escape(text: str) -> str:
        return text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")

    parts = ["BT", "/F1 20 Tf", "60 770 Td", f"({escape(lines[0])}) Tj", "/F1 12 Tf"]
    for text in lines[1:]:
        parts += ["0 -22 Td", f"({escape(text)}) Tj"]
    parts += ["ET", "0.75 G", "50 700 m 545 700 l S"]
    stream = "\n".join(parts).replace("\u202f", "\u00a0").encode("cp1252")
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream",
    ]
    out = bytearray(b"%PDF-1.4\n")
    offsets = []
    for number, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        out += f"{offset:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    return bytes(out)


# --- Writing ------------------------------------------------------------------

class Profile:
    def __init__(self, root: Path, clock: Clock, notes_at: str, hours: bool):
        self.root = root
        self.clock = clock
        self.notes_at = notes_at
        self.hours = hours
        self.config = root / "config" / "sioul"
        self.data = root / "data" / "sioul"
        self.state = root / "state" / "sioul"
        self.cache = root / "cache" / "sioul"
        self.notes = root / "notes"

    def write(self, path: Path, content, moment: datetime | None = None):
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, str):
            path.write_text(content, encoding="utf-8")
        else:
            path.write_bytes(content)
        if moment is not None:
            os.utime(path, (unix(moment), unix(moment)))


def toml_string(text: str) -> str:
    return json.dumps(text, ensure_ascii=False)


def toml_list(items) -> str:
    return "[" + ", ".join(toml_string(i) for i in items) + "]"


# --- The world ----------------------------------------------------------------

class World:
    """Who and what, in the language of the profile: names, domains, places."""

    def __init__(self):
        fr = LANG == "fr"
        pick = lambda en, f: typo(f) if fr else en
        # Domains of the people and companies.
        self.library = pick("fernhill.example.com", "fougeres.example.com")
        self.inkwell = pick("inkwell.example.com", "encrier.example.com")
        self.coop = pick("greenfield-coop.example.com", "champs-verts.example.com")
        self.foundry = pick("foundrynorth.example.com", "fonderienord.example.com")
        self.letter = pick("typeandpixels.example.com", "lettresetpixels.example.com")
        self.prizes = pick("lucky-prizes.example.com", "gros-lots.example.com")
        self.paper = pick("paperandink.example.org", "papierencre.example.org")
        self.parcels = pick("parcels.example.org", "colis.example.org")
        self.choir = pick("choir.example.org", "choeur.example.org")
        self.bank = pick("riversidebank.example.org", "banquedesberges.example.org")
        self.energy = pick("brightwatt.example.org", "clairwatt.example.org")
        self.club = pick("climbing-club.example.org", "club-escalade.example.org")
        self.phone = pick("wavecell.example.org", "ondea.example.org")
        self.health = pick("healthcover.example.org", "caisse-sante.example.org")
        self.tax = pick("tax-office.example.org", "impots.example.org")
        self.accounts = pick("duval-accounts.example.org", "cabinet-duval.example.org")
        self.deals = pick("deals-today.example.com", "bonnes-affaires.example.com")
        self.gadgets = pick("shiny-gadgets.example.com", "gadgets-brillants.example.com")
        # Names.
        self.library_name = pick("Fernhill Library", "Médiathèque des Fougères")
        self.project_title = pick("Fernhill Library — website", "Médiathèque des Fougères — site web")
        self.repository = pick("fernhill-site", "site-fougeres")
        self.iris = (pick("Iris Calloway", "Iris Calvet"), f"iris@{self.library}")
        self.oskar = (pick("Oskar Lind", "Oscar Lindet"), f"{pick('oskar', 'oscar')}@{self.library}")
        self.tom = (pick("Tom Achebe", "Tom Achard"), f"tom@{self.inkwell}")
        self.jonas = (pick("Jonas Bell", "Jonas Belin"), pick("jonas.bell@example.org", "jonas.belin@example.org"))
        self.marc = ("Marc Duval", f"marc@{self.accounts}")
        self.nimbus = pick("Nimbus Hosting", "Nimbus Hébergement")
        self.bank_name = pick("Riverside Bank", "Banque des Berges")
        # An online wallet of invented name, of the kind Sioul reads as PayPal's (its exports, its fees).
        self.wallet_name = "Kestrel Pay"
        self.energy_name = pick("Brightwatt", "Clairwatt")
        self.phone_name = pick("Wavecell", "Ondéa Mobile")
        self.health_name = pick("Health cover office", "Caisse santé")
        self.tax_name = pick("Tax office", "Centre des impôts")
        self.choir_name = pick("Two Rivers Voices", "Chœur des Deux Rivières")
        self.lets = pick("Hillside Lets", "Agence des Coteaux")
        self.insurer = pick("Keystone Insurance", "Assurances Clé de Voûte")
        self.gym = pick("Bloc & Boulder", "Bloc et Prise")
        self.silk = pick("Silkworks Studio", "Studio La Soierie")
        self.paper_name = pick("Paper & Ink", "Papier & Encre")
        # The notes of the library's project, by their place in the folder of notes.
        self.project_note = pick("Projects/Fernhill Library.md", "Projets/Médiathèque des Fougères.md")
        self.meeting_note = pick("Projects/Fernhill meeting 2026-09-29.md", "Projets/Réunion Fougères 2026-09-29.md")
        self.sketch = pick("Projects/homepage-sketch.png", "Projets/croquis-accueil.png")
        self.tax_note = pick("Admin/Income tax 2026.md", "Administratif/Impôt sur le revenu 2026.md")
        self.choir_note = pick("Choir/Winter concert.md", "Chorale/Concert d'hiver.md")


W: World = World()


# People and offices, by key: name, addresses, phones, organisation, title,
# postal address (street, code, town), birthday, notes, categories, place (lat, lon).
def contacts() -> dict:
    return {
        "iris": dict(name=W.iris[0], first="Iris", last=W.iris[0].split()[1], email=[("work", W.iris[1])], phone=[("work", "+33 4 65 71 20 14")],
                     org=W.library_name, title=t("Head librarian", "Directrice de la médiathèque"), adr=(street("2 Rue de l'Exemple"), "99006", "Exempleville"), place=(45.7765, 4.8540),
                     note=t("The library's new website: Iris decides; Oskar does the technical side.",
                            "Le nouveau site de la médiathèque : Iris décide ; Oscar s'occupe de la technique."),
                     url=f"https://{W.library}", cats=["clients"]),
        "oskar": dict(name=W.oskar[0], first=W.oskar[0].split()[0], last=W.oskar[0].split()[1], email=[("work", W.oskar[1])], phone=[("work", "+33 4 65 71 20 15")],
                      org=W.library_name, title=t("IT and digital services", "Informatique et services numériques"), adr=(street("2 Rue de l'Exemple"), "99006", "Exempleville"),
                      place=(45.7765, 4.8540), cats=["clients"]),
        "tom": dict(name=W.tom[0], first="Tom", last=W.tom[0].split()[1], email=[("work", W.tom[1])], phone=[("cell", "+262 6 39 98 41 07")],
                    org=t("Inkwell Studio", "Atelier L'Encrier"), title=t("Illustrator", "Illustrateur"), adr=(street("9 Quai des Exemples"), "99001", "Exempleville"), place=(45.7675, 4.8337),
                    cats=[t("colleagues", "collègues")], note=t("Shares the stand at the December craft fair.", "Partage le stand du salon des créateurs en décembre.")),
        "maud": dict(name="Maud Ferrand", first="Maud", last="Ferrand", email=[("home", "maud.ferrand@example.org")], phone=[("cell", "+262 6 39 98 12 30")],
                     adr=(street("14 Allée Fictive"), "99100", "Exemplebourg"), place=(45.7676, 4.8800), bday="--03-21", cats=[t("family", "famille")], note=t("Mum.", "Maman.")),
        "camille": dict(name="Camille Ferrand", first="Camille", last="Ferrand", email=[("home", "camille.ferrand@example.org")], phone=[("cell", "+262 6 39 98 55 02")],
                        adr=(street("31 Rue Imaginaire"), "99380", "Montexemple"), place=(45.1916, 5.7281), bday="--07-02", cats=[t("family", "famille")]),
        "hugo": dict(name="Hugo Ferrand", first="Hugo", last="Ferrand", email=[("home", "hugo.ferrand@example.org")], phone=[("cell", "+262 6 39 98 70 19")],
                     adr=(street("6 Passage Inventé"), "99420", "Saint-Exemple"), place=(45.4397, 4.3872), bday="--10-14", cats=[t("family", "famille")]),
        "jonas": dict(name=W.jonas[0], first="Jonas", last=W.jonas[0].split()[1], email=[("home", W.jonas[1])], phone=[("cell", "+262 6 39 98 33 84")],
                      adr=(street("18 Rue de l'Exemple"), "99007", "Exempleville"), place=(45.7457, 4.8423), cats=[t("friends", "amis")],
                      note=t("Climbing on Saturdays.", "Escalade le samedi.")),
        "varga": dict(name="Dr Elena Varga", first="Elena", last="Varga", email=[], phone=[("work", "+33 4 65 71 47 70")],
                      org=t("Riverside Health Centre", "Centre de santé des Berges"), title=t("General practitioner", "Médecin généraliste"),
                      adr=(street("5 Rue Imaginaire"), "99003", "Exempleville"), place=(45.7606, 4.8590),
                      note=t("Appointments by phone, mornings.", "Rendez-vous par téléphone, le matin.")),
        "marc": dict(name="Marc Duval", first="Marc", last="Duval", email=[("work", W.marc[1])], phone=[("work", "+33 4 65 71 63 25")],
                     org=t("Duval Accounts", "Cabinet Duval"), title=t("Accountant", "Expert-comptable"), adr=(street("11 Place des Exemples"), "99400", "Exemple-sur-Rive"),
                     place=(45.9900, 4.7180)),
        "priya": dict(name="Priya Nair", first="Priya", last="Nair", email=[("home", f"priya@{W.choir}")], phone=[("cell", "+262 6 39 98 90 46")],
                      org=t("Two Rivers Voices choir", "Chœur des Deux Rivières"), title=t("Choir director", "Cheffe de chœur"), adr=(street("3 Impasse Fictive"), "99004", "Exempleville"),
                      place=(45.7745, 4.8320), cats=[t("friends", "amis")]),
        "healthcover": dict(name=W.health_name, email=[("work", f"members@{W.health}")], phone=[("work", "+33 4 65 71 80 00")],
                            org=W.health_name, adr=(street("20 Boulevard de l'Exemple"), "99003", "Exempleville"), place=(45.7608, 4.8458),
                            note=t("Open Monday to Friday, 9:00 to 12:00 and 14:00 to 16:30.", "Ouvert du lundi au vendredi, de 9 h à 12 h et de 14 h à 16 h 30."),
                            # Its opening hours on its card, typed (docs/tasks.md, "Offices' hours"): its call follows them.
                            hours=dict(open="Mo-Fr 09:00-12:00,14:00-16:30; PH off", phone="Mo-Th 09:00-12:00", checked="2026-09-14",
                                       note=t("Closed between Christmas and New Year.", "Fermé entre Noël et le jour de l'An."))),
        # An office with no hours yet, no number, typed as a card that says neither that it is an
        # organisation's nor a person's: "This is an office…" then "Look them up…" fill it (its
        # answers in the demo are examples). An invented town, as the tests' fixtures name it.
        "townhall": dict(name=t("Exempleville town hall", "Mairie d’Exempleville"), email=[], phone=[],
                         adr=(street("6 Place de l'Exemple"), "99999", "Exempleville"), place=(45.7740, 4.8050)),
        "sophie": dict(name="Sophie Marchand", first="Sophie", last="Marchand", email=[("work", f"sophie.marchand@{W.bank}")], phone=[("work", "+33 4 65 71 30 52")],
                       org=W.bank_name, title=t("Account adviser", "Conseillère clientèle"), adr=(street("1 Cours Imaginaire"), "99002", "Exempleville"), place=(45.7578, 4.8320)),
    }


def vcard(key: str, c: dict) -> str:
    lines = ["BEGIN:VCARD", "VERSION:3.0", f"UID:demo-contact-{key}", f"FN:{c['name']}"]
    if c.get("last"):
        lines.append(f"N:{c['last']};{c['first']};;;")
    else:
        lines.append(f"N:{c['name']};;;;")
    if c.get("org"):
        lines.append(f"ORG:{c['org']}")
    if c.get("title"):
        lines.append(f"TITLE:{c['title']}")
    for label, value in c.get("email", []):
        lines.append(f"EMAIL;TYPE={label}:{value}")
    for label, value in c.get("phone", []):
        lines.append(f"TEL;TYPE={label}:{value}")
    if c.get("adr"):
        street, code, town = c["adr"]
        kind = "home" if not c.get("org") else "work"
        lines.append(f"ADR;TYPE={kind}:;;{street};{town};;{code};France")
    if c.get("bday"):
        lines.append(f"BDAY:{c['bday']}")
    if c.get("url"):
        lines.append(f"URL:{c['url']}")
    if c.get("note"):
        lines.append("NOTE:" + c["note"].replace(",", "\\,").replace(";", "\\;"))
    if c.get("cats"):
        lines.append("CATEGORIES:" + ",".join(c["cats"]))
    hours = c.get("hours")
    if hours:
        text = lambda v: v.replace("\\", "\\\\").replace(",", "\\,").replace(";", "\\;")
        lines.append(f"X-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=typed;X-SIOUL-CHECKED={hours['checked']}:{text(hours['open'])}")
        if hours.get("phone"):
            lines.append(f"X-SIOUL-PHONE-HOURS;X-SIOUL-SOURCE=typed;X-SIOUL-CHECKED={hours['checked']}:{text(hours['phone'])}")
        if hours.get("note"):
            lines.append(f"X-SIOUL-HOURS-NOTE:{text(hours['note'])}")
    lines.append("END:VCARD")
    return "\r\n".join(lines) + "\r\n"


def address_key(c: dict) -> str:
    """The address as Sioul keeps it in its places: its lines joined."""
    street, code, town = c["adr"]
    return f"{street}, {code} {town}, France"


# --- Mail ---------------------------------------------------------------------

class Mail:
    def __init__(self, account, when, sender, subject, body, *, to=None, folder="", flags="", auth="pass", kind=None,
                 attachments=(), reply_to_id=None, extra=(), key=None, cc=()):
        self.account = account
        self.when = when
        self.sender = sender  # (name, address)
        self.to = to or [(ME, WORK if account == "work" else HOME)]
        self.cc = list(cc)
        self.subject = subject
        self.body = body
        self.folder = folder
        self.flags = flags
        self.auth = auth  # "pass", "dkim", "none", "spam", "forged"
        self.kind = kind  # "list" for a newsletter
        self.attachments = list(attachments)
        self.reply_to_id = reply_to_id
        self.extra = list(extra)
        self.key = key
        self.message_id = None


def header_text(text: str) -> str:
    try:
        text.encode("ascii")
        return text
    except UnicodeEncodeError:
        return email.header.Header(text, "utf-8").encode()


def address(name: str, addr: str) -> str:
    return email.utils.formataddr((name, addr), charset="utf-8") if name else addr


def domain_of(addr: str) -> str:
    return addr.rsplit("@", 1)[1]


def raw_message(m: Mail, number: int) -> bytes:
    domain = domain_of(m.sender[1])
    m.message_id = m.message_id or f"<{m.when.strftime('%Y%m%d%H%M')}.{number}.{m.key or 'm'}@{domain}>"
    head = []
    if m.folder in ("", ".Archive"):
        if m.auth == "pass":
            checks = f"dkim=pass header.d={domain}; spf=pass smtp.mailfrom={domain}; dmarc=pass header.from={domain}"
        elif m.auth == "forged":
            checks = f"dkim=fail header.d={domain}; spf=fail smtp.mailfrom={domain}; dmarc=fail policy.dmarc=reject header.from={domain}"
        else:
            checks = f"dkim=none; spf=softfail smtp.mailfrom={domain}; dmarc=none header.from={domain}"
        # Sioul's own checks at arrival, then the provider's, as both write them.
        head.append(f"Authentication-Results: {SIOUL}; {checks}")
        head.append(f"Authentication-Results: {PROVIDER}; {checks}")
        if m.auth == "spam":
            head.append("X-Spam-Flag: YES")
            head.append("X-Spam-Status: Yes, score=9.4 required=5.0 tests=FREEMAIL_FORGED_REPLYTO,LOTS_OF_MONEY,URIBL_BLOCKED")
        head.append(f"Return-Path: <{m.sender[1]}>")
        head.append(f"Received: from mail.{domain} (mail.{domain} [192.0.2.{20 + number % 200}]) by {PROVIDER} with ESMTPS; {mail_date(m.when + timedelta(seconds=4))}")
    head.append(f"From: {address(*m.sender)}")
    head.append("To: " + ", ".join(address(n, a) for n, a in m.to))
    if m.cc:
        head.append("Cc: " + ", ".join(address(n, a) for n, a in m.cc))
    head.append(f"Subject: {header_text(m.subject)}")
    head.append(f"Date: {mail_date(m.when)}")
    head.append(f"Message-ID: {m.message_id}")
    if m.reply_to_id:
        head.append(f"In-Reply-To: {m.reply_to_id}")
        head.append(f"References: {m.reply_to_id}")
    if m.kind == "list":
        list_domain = domain
        head.append(f"List-Id: <letter.{list_domain}>")
        head.append(f"List-Unsubscribe: <mailto:unsubscribe@{list_domain}>")
    head.extend(m.extra)
    head.append("MIME-Version: 1.0")
    text = m.body.strip("\n") + "\n"
    if not m.attachments:
        head.append("Content-Type: text/plain; charset=UTF-8")
        head.append("Content-Transfer-Encoding: 8bit")
        return ("\n".join(head) + "\n\n" + text).encode("utf-8")
    boundary = f"=_sioul_demo_{number:04d}"
    head.append(f'Content-Type: multipart/mixed; boundary="{boundary}"')
    parts = [f"--{boundary}", "Content-Type: text/plain; charset=UTF-8", "Content-Transfer-Encoding: 8bit", "", text]
    for name, mime, content in m.attachments:
        encoded = base64.encodebytes(content).decode("ascii")
        parts += [f"--{boundary}", f'Content-Type: {mime}; name="{name}"', f'Content-Disposition: attachment; filename="{name}"', "Content-Transfer-Encoding: base64", "", encoded]
    parts.append(f"--{boundary}--")
    return ("\n".join(head) + "\n\n" + "\n".join(parts) + "\n").encode("utf-8")


def the_mail(clock: Clock) -> list[Mail]:
    c = clock
    iris, oskar, tom, jonas, marc = W.iris, W.oskar, W.tom, W.jonas, W.marc
    me_work = (ME, WORK)
    me_home = (ME, HOME)
    after_review = c.ago(minutes=55) >= c.at(c.today, "11:15")
    mails = [
        # Work: noa@example.com.
        Mail("work", c.ago(minutes=2), (W.nimbus, "no-reply@nimbus.example.com"), t("Your sign-in code", "Votre code de connexion"), t(
            """Hello Noa,

Your sign-in code is 482 913.

It is valid for 15 minutes. If you did not try to sign in to your Nimbus Hosting panel, you can ignore this message: nobody can sign in without the code.

Nimbus Hosting""",
            """Bonjour Noa,

Votre code de connexion est 482 913.

Il est valable 15 minutes. Si vous n'avez pas essayé de vous connecter à votre espace Nimbus Hébergement, ignorez ce message : personne ne peut se connecter sans ce code.

Nimbus Hébergement"""), key="code"),
        Mail("work", c.ago(minutes=55), iris, t("Homepage: two small changes", "Page d'accueil : deux petites modifications"), (t(
            """Hello Noa,

Thank you for this morning's review: the whole team likes the calm layout, the one with the large photo of the reading room.

The two small changes we spoke about, so that you have them in writing:
""",
            """Bonjour Noa,

Merci pour la revue de ce matin : toute l'équipe aime la mise en page calme, celle avec la grande photo de la salle de lecture.

Les deux petites modifications dont nous avons parlé, pour que vous les ayez par écrit :
""") if after_review else t(
            """Hello Noa,

The whole team likes the calm layout, the one with the large photo of the reading room. Before our review this morning, two small changes:
""",
            """Bonjour Noa,

Toute l'équipe aime la mise en page calme, celle avec la grande photo de la salle de lecture. Avant notre revue de ce matin, deux petites modifications :
""")) + t(
            """
1. The opening hours right under the photo, rather than at the bottom: most people come to the site for them.
2. The children's corner in the menu, as its own entry.

No hurry at all.

Best,
Iris

--
Iris Calloway
Head librarian, Fernhill Library
2 Rue de l'Exemple, 99006 Exempleville""",
            """
1. Les horaires juste sous la photo plutôt qu'en bas de page : la plupart des gens viennent sur le site pour eux.
2. Le coin des enfants dans le menu, comme une entrée à part.

Rien ne presse.

Bien à vous,
Iris

--
Iris Calvet
Directrice, Médiathèque des Fougères
2 rue de l'Exemple, 99006 Exempleville"""), key="homepage"),
        Mail("work", c.ago(hours=2, minutes=10), ("Hana Okafor", f"hana@{W.coop}"), t("A small website for our cooperative?", "Un petit site pour notre coopérative ?"), t(
            """Dear Noa,

Iris Calloway at Fernhill Library gave me your address. We are a small cooperative of market gardeners near Exempleville, and our website has not changed since 2014.

Would you have time this winter for a simple site: who we are, our market days, how to order a basket? Could you tell me roughly what it would cost?

With thanks,
Hana Okafor
Greenfield Cooperative""",
            """Bonjour Noa,

Iris Calvet, de la Médiathèque des Fougères, m'a donné votre adresse. Nous sommes une petite coopérative de maraîchers près d'Exempleville, et notre site n'a pas changé depuis 2014.

Auriez-vous du temps cet hiver pour un site simple : qui nous sommes, nos jours de marché, comment commander un panier ? Pourriez-vous me dire à peu près ce que cela coûterait ?

Merci d'avance,
Hana Okafor
Coopérative des Champs Verts"""), key="hana"),
        Mail("work", c.ago(hours=20), tom, t("Shared stand at the craft fair?", "Un stand partagé au salon des créateurs ?"), t(
            """Hi Noa,

The craft fair in December has a few double stands left. Shall we share one again? Your posters and my prints worked well side by side last year.

They want an answer by the end of the week. No pressure, just say yes or no when you can.

Tom""",
            """Salut Noa,

Il reste quelques stands doubles au salon des créateurs de décembre. On en partage un à nouveau ? Tes affiches et mes gravures allaient bien ensemble l'an dernier.

Ils veulent une réponse d'ici la fin de la semaine. Pas de pression, dis-moi oui ou non quand tu peux.

Tom"""), key="fair"),
        Mail("work", c.ago(hours=23, minutes=30), (t("Code forge", "Forge de code"), "notifications@forge.example.com"),
             t(f"[{W.repository}] Pull request merged: calmer footer", f"[{W.repository}] Demande de fusion acceptée : pied de page plus calme"), t(
            f"""Oskar Lind merged pull request #14 into main.

calmer footer: one line, the address and the opening hours

--
You receive this because you are watching {W.repository}.""",
            f"""Oscar Lindet a fusionné la demande n° 14 dans main.

pied de page plus calme : une ligne, l'adresse et les horaires

--
Vous recevez ce message parce que vous suivez {W.repository}."""), key="forge"),
        Mail("work", c.ago(hours=26), (t("Prize Department", "Service des gains"), f"{t('win', 'gagnant')}@{W.prizes}"),
             t("Congratulations! You have won a cruise", "Félicitations ! Vous avez gagné une croisière"), t(
            """CONGRATULATIONS!!!

You have been selected to receive a FREE cruise for two. Claim your prize within 24 hours by sending your bank details.""",
            """FÉLICITATIONS !!!

Vous avez été sélectionné(e) pour une croisière GRATUITE pour deux. Réclamez votre lot sous 24 heures en envoyant vos coordonnées bancaires."""),
             auth="spam", key="spam"),
        Mail("work", c.ago(hours=28), (t("Type & Pixels", "Lettres & Pixels"), f"{t('letter', 'lettre')}@{W.letter}"),
             t("Type & Pixels #112: quiet layouts", "Lettres & Pixels n° 112 : des mises en page calmes"), t(
            """This week: quiet layouts.

- Why white space is not empty space
- Three typefaces for public libraries
- A reader's question: how large should body text be on a phone?

You receive Type & Pixels because you subscribed on typeandpixels.example.com.""",
            """Cette semaine : des mises en page calmes.

- Pourquoi le blanc n'est pas du vide
- Trois polices pour les bibliothèques publiques
- La question d'une lectrice : quelle taille pour le texte sur un téléphone ?

Vous recevez Lettres & Pixels parce que vous vous êtes abonné(e) sur lettresetpixels.example.com."""), kind="list", key="news"),
        Mail("work", c.at(c.weekday_before(-2), "16:20"), oskar, t("Photos of the reading room", "Photos de la salle de lecture"), t(
            """Hi Noa,

Here are the photos of the reading room and of the children's corner, taken this morning while it was quiet. Use whichever you like; the library holds the rights.

Oskar""",
            """Bonjour Noa,

Voici les photos de la salle de lecture et du coin des enfants, prises ce matin au calme. Utilisez celles que vous voulez ; la médiathèque en détient les droits.

Oscar"""), attachments=[(t("reading-room-sketch.png", "salle-de-lecture-croquis.png"), "image/png", sketch_png())], flags="S", key="photos"),
        Mail("work", c.at(c.weekday_before(-3), "06:30"), (W.nimbus, "no-reply@nimbus.example.com"), t("Your invoice NH-2026-1009", "Votre facture NH-2026-1009"), t(
            """Hello Noa,

Your invoice NH-2026-1009 for October is available in your panel.

Plan: Studio S (web hosting)
Amount due: €12.00
It will be charged on 10 October to your card ending in 0042.

Nimbus Hosting""",
            """Bonjour Noa,

Votre facture NH-2026-1009 d'octobre est disponible dans votre espace.

Offre : Studio S (hébergement web)
Montant dû : 12,00 €
Il sera prélevé le 10 octobre sur votre carte se terminant par 0042.

Nimbus Hébergement"""), flags="S", key="nimbus-invoice"),
        Mail("work", c.at(c.weekday_before(-4), "11:12"), (t("Foundry North", "Fonderie du Nord"), f"noreply@{W.foundry}"),
             t("Your receipt for order #4471", "Reçu de votre paiement : commande n° 4471"), t(
            """Thank you for your order.

Order #4471
Lantern Serif, desktop and web licence (1 site)
Total: €48.00
Paid with Kestrel Pay.

Foundry North""",
            """Merci pour votre commande.

Commande n° 4471
Lanterne Serif, licence bureau et web (1 site)
Total : 48,00 €
Payé avec Kestrel Pay.

Fonderie du Nord"""), flags="S", key="fonts"),
        Mail("work", c.at(c.weekday_before(-6), "11:05"), iris, t("Re: Opening hours page", "Re : Page des horaires"), t(
            """Hello Noa,

Yes, the opening hours can come from our booking system: Oskar will send you the address of its calendar.

Iris""",
            """Bonjour Noa,

Oui, les horaires peuvent venir de notre système de réservation : Oscar vous enverra l'adresse de son calendrier.

Iris"""), flags="RS", key="hours"),
        Mail("work", c.at(c.weekday_before(-9), "10:40"), tom, t("Re: Poster series", "Re : Série d'affiches"), t(
            """Lovely. The blue one should go in your portfolio first.

Tom""",
            """Superbe. La bleue devrait entrer la première dans ton portfolio.

Tom"""), flags="S", key="posters"),
        Mail("work", c.at(c.weekday_before(-12), "09:30"), iris, t("The new website: our agreement", "Le nouveau site : notre accord"), t(
            """Hello Noa,

As agreed on the phone: the new website in three stages (mock-up, pages, launch), at €55 an hour, invoiced at the end of each stage. Our signed copy of the quote is attached.

We are glad to work with you again.

Iris""",
            """Bonjour Noa,

Comme convenu au téléphone : le nouveau site en trois étapes (maquette, pages, mise en ligne), à 55 € de l'heure, facturées à la fin de chaque étape. Vous trouverez ci-joint notre exemplaire signé du devis.

Nous sommes heureux de travailler à nouveau avec vous.

Iris"""), attachments=[(t("fernhill-quote-signed.pdf", "devis-fougeres-signe.pdf"), "application/pdf", pdf(
                [t("Fernhill Library - new website", "Médiathèque des Fougères - nouveau site"), t("Quote 2026-Q07, signed", "Devis 2026-Q07, signé"),
                 t("Three stages: mock-up, pages, launch", "Trois étapes : maquette, pages, mise en ligne"), t("Rate: 55 EUR an hour", "Tarif : 55 EUR de l'heure"),
                 t("Specimen: invented for Sioul's demo", "Spécimen : inventé pour la démo de Sioul")]))],
             folder=".Archive", flags="S", key="agreement"),
        # Sent from work.
        Mail("work", c.at(c.weekday_before(-6), "14:02"), me_work, t("Re: Opening hours page", "Re : Page des horaires"), t(
            """Thank you Iris, that is the best way: the page will never be out of date.

Noa""",
            """Merci Iris, c'est la meilleure façon : la page ne sera jamais périmée.

Noa"""), to=[iris], folder=".Sent", flags="S", key="sent-hours"),
        Mail("work", c.at(c.weekday_before(-3), "17:05"), me_work, t("Homepage mock-up, first draft", "Maquette de la page d'accueil, premier jet"), t(
            """Hello Iris,

Here is a first draft of the homepage, in two layouts. Tell me which feels closer to the library.

Noa""",
            """Bonjour Iris,

Voici un premier jet de la page d'accueil, en deux mises en page. Dites-moi laquelle vous semble la plus proche de la médiathèque.

Noa"""), to=[iris], cc=[oskar], folder=".Sent", flags="S", key="sent-draft"),
        Mail("work", c.at(c.weekday_before(-9), "09:15"), me_work, t("Poster series", "Série d'affiches"), t(
            """Tom, the poster series is finished: six bridges, one colour each. Which one would you show first?

Noa""",
            """Tom, la série d'affiches est finie : six ponts, une couleur chacun. Laquelle montrerais-tu en premier ?

Noa"""), to=[tom], folder=".Sent", flags="S", key="sent-posters"),

        # Personal: noa.ferrand@example.org.
        Mail("personal", c.ago(minutes=6), (W.paper_name, f"no-reply@{W.paper}"), t("Confirm your email address", "Confirmez votre adresse e-mail"), t(
            f"""Hello,

Please confirm your email address to finish creating your Paper & Ink account:

https://{W.paper}/confirm?token=7Q2-demo-41

This link is valid for 30 minutes. If you did not create an account, ignore this message.

Paper & Ink""",
            f"""Bonjour,

Confirmez votre adresse e-mail pour terminer la création de votre compte Papier & Encre :

https://{W.paper}/confirmer?jeton=7Q2-demo-41

Ce lien est valable 30 minutes. Si vous n'avez pas créé de compte, ignorez ce message.

Papier & Encre"""), key="confirm"),
        Mail("personal", c.ago(hours=3, minutes=5), (ME, WORK), t("Note to self: craft fair sizes", "Note pour moi : tailles pour le salon"), t(
            """Posters in A3 and A2; the frames are in the attic, the small table is at Mum's.""",
            """Affiches en A3 et A2 ; les cadres sont au grenier, la petite table est chez Maman."""), key="self"),
        Mail("personal", c.ago(hours=1, minutes=20), ("Maud Ferrand", "maud.ferrand@example.org"), t("Sunday lunch?", "Déjeuner dimanche ?"), t(
            """Hello my dear,

Would you come for lunch on Sunday? Hugo will be there, and I am making the apple cake.

Love,
Mum""",
            """Coucou,

Tu viens déjeuner dimanche ? Hugo sera là, et je fais le gâteau aux pommes.

Je t'embrasse,
Maman"""), key="lunch"),
        Mail("personal", c.ago(hours=18), jonas, t("Climbing on Saturday?", "Escalade samedi ?"), t(
            """Saturday morning at the gym, 10:00? The new routes on the left wall are lovely.

Jonas""",
            """Samedi matin à la salle, 10 h ? Les nouvelles voies du mur de gauche sont superbes.

Jonas"""), key="climbing"),
        Mail("personal", c.ago(hours=29), (t("Parcel service", "Service colis"), f"notification@{W.parcels}"),
             t("Your parcel arrives on Wednesday", "Votre colis arrive mercredi"), t(
            """Your parcel from Paper & Ink will arrive on Wednesday between 9:00 and 13:00. Nothing to do: if you are out, it waits at the Rue de l'Exemple relay.""",
            """Votre colis de Papier & Encre arrivera mercredi entre 9 h et 13 h. Rien à faire : si vous êtes absent(e), il vous attend au relais de la rue de l'Exemple."""),
             key="parcel"),
        Mail("personal", c.at(c.weekday_before(-2), "18:40"), ("Priya Nair", f"priya@{W.choir}"),
             t("Concert programme and an extra rehearsal", "Programme du concert et une répétition en plus"), t(
            """Dear all,

The winter concert programme is settled: Ave verum, two old carols and the Rutter. We add one rehearsal on the Thursday before the concert.

Altos: please learn the second page of the Ave verum by next week.

Priya""",
            """Bonjour à toutes et à tous,

Le programme du concert d'hiver est fixé : Ave verum, deux vieux noëls et le Rutter. Nous ajoutons une répétition le jeudi avant le concert.

Les altos : apprenez la deuxième page de l'Ave verum pour la semaine prochaine, s'il vous plaît.

Priya"""), flags="S", key="choir"),
        Mail("personal", c.at(c.day(-2), "11:30"), ("Agnès Morel", "agnes.morel@example.org"), t("Hello from the new neighbour", "Bonjour de la nouvelle voisine"), t(
            """Hello,

I have just moved into the flat on the third floor. If my boxes in the hall bother you, tell me: they will be gone by Friday.

Agnès""",
            """Bonjour,

Je viens d'emménager au troisième étage. Si mes cartons dans l'entrée vous gênent, dites-le-moi : ils seront partis vendredi.

Agnès"""), key="neighbour"),
        Mail("personal", c.at(c.weekday_before(-3), "08:10"), (W.bank_name, f"no-reply@{W.bank}"),
             t("A new document in your secure space", "Un nouveau document dans votre espace sécurisé"), t(
            """Hello,

A new document is waiting in your secure space: your September statement.

Riverside Bank""",
            """Bonjour,

Un nouveau document vous attend dans votre espace sécurisé : votre relevé de septembre.

Banque des Berges"""), flags="S", key="bank-doc"),
        Mail("personal", c.at(c.weekday_before(-5), "07:45"), (W.energy_name, f"no-reply@{W.energy}"),
             t("Your October bill: €64.20", "Votre facture d'octobre : 64,20 €"), t(
            """Hello,

Your October electricity bill is ready.

Amount: €64.20
It will be taken by direct debit on 15 October.

Your meter reading is due before the 20th.

Brightwatt""",
            """Bonjour,

Votre facture d'électricité d'octobre est disponible.

Montant : 64,20 €
Il sera prélevé le 15 octobre.

Votre relevé de compteur est à transmettre avant le 20.

Clairwatt"""), flags="S", key="energy"),
        Mail("personal", c.at(c.weekday_before(-6), "09:02"), (t("Exempleville Climbing Club", "Club d'escalade d'Exempleville"), f"{t('news', 'actus')}@{W.club}"),
             t("October news: new routes on the left wall", "Nouvelles d'octobre : de nouvelles voies sur le mur de gauche"), t(
            """Ten new routes on the left wall, from beginner to hard. The gym closes early on 31 October.""",
            """Dix nouvelles voies sur le mur de gauche, du débutant au difficile. La salle ferme plus tôt le 31 octobre."""), kind="list", flags="S", key="club"),
        Mail("personal", c.at(c.weekday_before(-7), "10:20"), (W.phone_name, f"noreply@{W.phone}"), t("Your receipt: €19.99", "Merci pour votre paiement : 19,99 €"), t(
            """Thank you for your payment.

Mobile plan, October
Amount paid: €19.99

Wavecell""",
            """Merci pour votre paiement.

Forfait mobile, octobre
Montant payé : 19,99 €

Ondéa Mobile"""), flags="S", key="phone"),
        Mail("personal", c.at(c.weekday_before(-8), "14:15"), (W.health_name, f"no-reply@{W.health}"),
             t("Your refund of €18.50 has been paid", "Votre remboursement de 18,50 € a été versé"), t(
            """Hello,

Your refund of €18.50 for the consultation of 22 September has been paid into your account.

Health cover office""",
            """Bonjour,

Votre remboursement de 18,50 € pour la consultation du 22 septembre a été versé sur votre compte.

Caisse santé"""), flags="S", key="refund"),
        Mail("personal", c.at(c.weekday_before(-10), "07:00"), (W.tax_name, f"no-reply@{W.tax}"),
             t("Your 2026 tax notice is available", "Votre avis d'impôt 2026 est disponible"), t(
            f"""Hello,

Your 2026 tax notice (2025 income) is available in your secure space on {W.tax}.

Tax office""",
            f"""Bonjour,

Votre avis d'impôt 2026 (revenus 2025) est disponible dans votre espace sécurisé sur {W.tax}.

Centre des impôts"""), flags="S", key="tax"),
        Mail("personal", c.at(c.day(-4), "19:30"), ("Camille Ferrand", "camille.ferrand@example.org"), t("Photos from the weekend", "Les photos du week-end"), t(
            """Here they are, the ones from the beach. The dog is in all of them.

Camille""",
            """Les voilà, celles de la plage. Le chien est sur toutes.

Camille"""), flags="S", key="camille"),
        Mail("personal", c.at(c.weekday_before(-7), "16:00"), marc, t("Receipts for 2025", "Justificatifs 2025"), t(
            """Hello Noa,

When you have a moment before the end of October, could you send me your 2025 receipts? A folder of scans is perfect.

Marc Duval""",
            """Bonjour Noa,

Quand vous aurez un moment avant la fin octobre, pourriez-vous m'envoyer vos justificatifs 2025 ? Un dossier de scans, c'est parfait.

Marc Duval"""), flags="RS", key="marc"),
        Mail("personal", c.at(c.day(-1), "21:40"), (W.tax_name, f"{t('refund', 'remboursement')}@{W.tax}"),
             t("Your tax refund is waiting", "Votre remboursement d'impôt vous attend"), t(
            """You are owed a refund of €312.40. Confirm your card details within 48 hours to receive it.""",
            """Un remboursement de 312,40 € vous est dû. Confirmez les données de votre carte sous 48 heures pour le recevoir."""), auth="forged", key="phishing"),
        # Sent from home.
        Mail("personal", c.at(c.weekday_before(-6), "18:20"), me_home, t("Re: Receipts for 2025", "Re : Justificatifs 2025"), t(
            """Hello Marc, I will gather them this month and send them by the 30th.

Noa""",
            """Bonjour Marc, je les rassemble ce mois-ci et vous les envoie d'ici le 30.

Noa"""), to=[marc], folder=".Sent", flags="S", key="sent-marc"),
        Mail("personal", c.at(c.day(-3), "20:05"), me_home, t("Gym hours", "Horaires de la salle"), t(
            """Jonas, the gym opens at 9:30 on Saturdays now, not 10:00.""",
            """Jonas, la salle ouvre à 9 h 30 le samedi maintenant, pas à 10 h."""), to=[jonas], folder=".Sent", flags="S", key="sent-jonas"),
    ]
    # Each message its id; replies point at what they answer.
    by_key = {m.key: m for m in mails}
    for m in mails:
        m.message_id = f"<{m.when.strftime('%Y%m%d%H%M')}.{m.key}@{domain_of(m.sender[1])}>"
    for reply, original in [("sent-hours", "hours"), ("homepage", "sent-draft"), ("sent-marc", "marc"), ("posters", "sent-posters")]:
        by_key[reply].reply_to_id = by_key[original].message_id
    return mails


def spam_mail(clock: Clock) -> list[Mail]:
    """Strangers' messages Sioul's own spam filter has a word for, with the
    demo's table (`spam_table`): one it is sure of ("probably spam"), one it
    doubts ("maybe spam"), both flagged, waiting in the review queue; and one
    it moved into the Junk folder (`moved_log`), listed there too. Their
    headers do it: replies going elsewhere, links elsewhere, a name that names
    another domain."""
    c = clock
    return [
        Mail("work", c.ago(hours=1), (t("Prize draws at winners.example", "Tirages au sort winners.example"), "draw@prize-draws.test"),
             t("You are this month's winner", "Vous êtes le gagnant du mois"), t(
            """Congratulations: your address was drawn. Claim your 500 EUR voucher today: https://claim.prize-draws.example/v/2210""",
            """Félicitations : votre adresse a été tirée au sort. Réclamez votre bon de 500 EUR aujourd'hui : https://claim.prize-draws.example/v/2210"""),
             auth="none", extra=["Reply-To: claims@claims-office.example"], key="moved", folder=".Junk"),
        Mail("work", c.ago(hours=2), (t("Parcel desk at deliveries.example", "Service colis livraisons.example"), "desk@quick-parcels.test"),
             t("Your parcel is waiting", "Votre colis vous attend"), t(
            """Hello,

Your parcel could not be delivered: customs fees of 1.99 EUR are unpaid.

Pay them today to receive it: https://pay.parcel-fees.example/r/7731
Follow it: https://track.parcel-fees.example/7731

Parcel desk""",
            """Bonjour,

Votre colis n'a pas pu être livré : des frais de douane de 1,99 EUR restent à payer.

Payez-les aujourd'hui pour le recevoir : https://pay.parcel-fees.example/r/7731
Suivez-le : https://track.parcel-fees.example/7731

Service colis"""), auth="none", extra=["Reply-To: claims@claims-office.example"], key="parcel"),
        Mail("work", c.ago(hours=4), (t("Print deals", "Bonnes affaires impression"), "offers@print-deals.example"),
             t("Business cards, this week only", "Cartes de visite, cette semaine seulement"), t(
            """Business cards from 9.90 EUR, this week only.

Order yours: https://print-orders.test/cards""",
            """Des cartes de visite à partir de 9,90 EUR, cette semaine seulement.

Commandez les vôtres : https://print-orders.test/cartes"""), auth="none", extra=["Reply-To: orders@print-orders.test"], key="print"),
    ]


def compose_mail(clock: Clock) -> list[Mail]:
    """A message to answer on a phone's width (SIOUL_GRAB_STEPS=compose): a
    subject of more than sixty characters, replies asked to two addresses
    (Reply-To), a copy to a third. Answered to all, the writing window holds a
    To of two addresses, a Cc and a long "Re: …"."""
    c = clock
    desk = (t("Fernhill Library front desk", "Accueil de la Médiathèque des Fougères"), f"{t('desk', 'accueil')}@{W.library}")
    return [
        Mail("work", c.ago(hours=3), W.iris,
             t("Fernhill Library website: the opening hours, the children's corner and the launch date",
               "Site de la Médiathèque des Fougères : les horaires, le coin des enfants et la date de mise en ligne"), t(
            """Hello Noa,

Could you tell us when the new site goes live? The front desk would like to announce it in the newsletter, with the opening hours and the children's corner.

Please answer us both: the front desk writes the newsletter.

Iris""",
            """Bonjour Noa,

Pourriez-vous nous dire quand le nouveau site sera en ligne ? L'accueil voudrait l'annoncer dans la lettre d'information, avec les horaires et le coin des enfants.

Répondez-nous à tous les deux : c'est l'accueil qui écrit la lettre.

Iris"""), cc=[W.oskar], flags="S", key="compose-long", extra=[f"Reply-To: {address(*W.iris)}, {address(*desk)}"]),
    ]


def spam_table(clock: Clock) -> bytes:
    """Sioul's own spam filter's table for the demo, written by hand in its
    file's format (crates/sioul-core/src/spam/table.rs): no fastText, no word of
    anyone's mail. Three header features weigh (replies going elsewhere, a name
    naming another domain, links elsewhere) and two placeholders (a price, a
    link), so that only `spam_mail`'s two messages get a word. Made for the
    format, the tokenizer and the header features Sioul reads now (format 2,
    tokenizer 2, header features 4, 35 of them: the centroid's kind, its
    header weights beside its words): with others, Sioul refuses it, and says so."""
    def fnv64(data: bytes) -> int:
        h = 0xCBF29CE484222325
        for byte in data:
            h = ((h ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
        return h

    features = 35  # spam::features::N
    weights = [0.0] * features
    # reply_to_elsewhere, name_names_domain, links_elsewhere: their places in features.rs's NAMES.
    for at, weight in ((10, 2.5), (13, 2.0), (31, 1.5)):
        weights[at] = weight
    words = sorted((fnv64(word.encode()), score) for word, score in (("_PRICE_", 2.0), ("_URL_", 1.0)))
    buckets = [0.0] * 8
    meta = json.dumps({
        "trained_at": unix(clock.ago(hours=26)), "ham": 4210, "spam": 655, "test_ham": 1052, "test_spam": 164,
        "metrics": {"threshold_spam": 0.95, "threshold_unsure": 0.5, "ham_called_spam": 0.0019, "spam_caught": 0.872,
                    "ham_called_unsure": 0.0124, "spam_caught_unsure": 0.951, "unsure": 0.031, "auc": 0.991},
        "device": t("noa-desk", "noa-bureau"),
    }, separators=(",", ":")).encode()
    # The format, the tokenizer's and the features' versions, the dimension, n-grams of 3 to 6, then the counts.
    out = b"SIOULSPM" + struct.pack("<12I", 2, 2, 4, 2, 3, 6, len(buckets), len(words), features, len(meta), 0, 0)
    # The bias, the mean message's text, Platt's A and B: p = 1 / (1 + exp(-f)).
    out += struct.pack("<4f", -2.5, 0.0, -1.0, 0.0)
    out += b"".join(struct.pack("<Q", h) for h, _ in words) + b"".join(struct.pack("<f", score) for _, score in words)
    out += b"".join(struct.pack("<f", x) for x in buckets + weights + [0.0] * features)
    out += meta
    return out + struct.pack("<Q", fnv64(out))


def leave_spam_mail(clock: Clock) -> list[Mail]:
    """Two letters you said are spam, from proven senders, offering one click
    (`leave_spam_log`): older than the mailbox's two weeks, in the Junk folder."""
    c = clock
    def letter(days, name, domain, key):
        signed = "from:to:subject:date:list-unsubscribe:list-unsubscribe-post"
        return Mail("work", c.ago(hours=24 * days), (name, f"news@{domain}"), t(f"{name}: this month", f"{name} : ce mois-ci"),
                    t("News you did not ask for.", "Des nouvelles que vous n'avez pas demandées."), folder=".Junk", key=key,
                    extra=[f"Authentication-Results: {SIOUL}; dkim=pass header.d={domain}; spf=pass smtp.mailfrom={domain}; dmarc=pass header.from={domain}",
                           f"DKIM-Signature: v=1; a=rsa-sha256; d={domain}; s=s1; h={signed}; bh=Zm9v; b=QUJDREVG", f"List-Id: {name} <letter.{domain}>",
                           f"List-Unsubscribe: <https://unsub.{domain}/u/{key}>", "List-Unsubscribe-Post: List-Unsubscribe=One-Click"])
    return [letter(30, "Solar Deals", "solar-deals.example", "leave-solar"), letter(32, "Garden Weekly", "garden-weekly.example", "leave-garden")]


def leave_spam_log(p: Profile, mails: list[Mail]):
    """What you said of those letters, as a device's label log keeps it
    (crates/sioul-core/src/spam/labels.rs, `Entry`): a line each."""
    lines = "".join(json.dumps({
        "at": unix(m.when) + 3600, "account": account_id(m.account), "folder": "INBOX", "uidvalidity": VALIDITY[m.account], "uid": 1,
        "message_id": m.message_id.strip("<>"), "label": "spam", "source": "junk",
    }, separators=(",", ":")) + "\n" for m in mails)
    p.write(p.state / "spam" / "labels" / "demo-device.jsonl", lines)


def moved_log(p: Profile, mails: list[Mail]):
    """What the demo's filter moved into the Junk folder, as a device's log of
    its moves keeps it (crates/sioul-core/src/spam/labels.rs, `Moved`): a
    line each, never a label; the review queue lists them while unreviewed."""
    lines = "".join(json.dumps({
        "at": unix(m.when) + 60, "account": account_id(m.account), "folder": "INBOX", "uidvalidity": VALIDITY[m.account], "uid": 1,
        "message_id": m.message_id.strip("<>"), "class": "spam",
    }, separators=(",", ":")) + "\n" for m in mails)
    p.write(p.state / "spam" / "moved" / "demo-device.jsonl", lines)


def write_bulk(p: Profile, count: int, shape: str = "light"):
    """A large mailbox to measure (--bulk N, the unified mailbox's part 4):
    N invented messages over 20 folders of the two addresses (the inbox,
    Sent, the archive, the junk and six folders of projects each), sent over
    the last eight weeks, three in four read. Made up: no real sender.
    `shape` "light": four headers and one line each, some 250 bytes;
    "full" (--bulk-shape full): each as a provider delivers one, its
    headers and a text and an HTML body (`bulk_full_message`)."""
    projects = [f"Project {n:02}" for n in range(1, 7)]
    folders = [("INBOX", "", "inbox"), ("Sent", ".Sent", "sent"), ("Archive", ".Archive", "archive"), ("Junk", ".Junk", "junk")] + [(name, "." + name, "other") for name in projects]
    per = max(1, count // (2 * len(folders)))
    now = p.clock.now
    for a, account in enumerate(("work", "personal")):
        mine = WORK if account == "work" else HOME
        for f, (name, local, role) in enumerate(folders):
            root = p.data / "mail" / account_id(account) / local if local else p.data / "mail" / account_id(account)
            for sub in ("tmp", "new", "cur"):
                (root / sub).mkdir(parents=True, exist_ok=True)
            for i in range(per):
                n = (a * len(folders) + f) * per + i
                when = now - timedelta(minutes=(n * 4021) % (56 * 24 * 60))
                if shape == "full":
                    raw = bulk_full_message(n, role, mine, when)
                else:
                    sender = f"Sender {n % 300} <s{n % 300}@bulk.example>" if role != "sent" else f"Noa Ferrand <{mine}>"
                    to = mine if role != "sent" else f"s{n % 300}@bulk.example"
                    raw = (f"Message-ID: <bulk-{n}@bulk.example>\r\nFrom: {sender}\r\nTo: {to}\r\nDate: {mail_date(when)}\r\n"
                           f"Subject: Message {n} about the matter {n % 50}\r\n\r\nA line of an invented message, about nothing in particular.\r\n")
                unique = f"{unix(when)}.U{VALIDITY[account] + 10 + f}-{90000 + i}.sioul"
                flags = "" if i % 4 == 0 and role in ("inbox", "other") else "S"
                path = root / "cur" / f"{unique}{INFO}2,{flags}" if flags else root / "new" / unique
                p.write(path, raw.encode(), when)
        extra = "".join(f"[[folder]]\nname = {toml_string(name)}\ndisplay = {toml_string(name)}\nrole = \"other\"\nlocal = {toml_string('.' + name)}\nspecial = false\n\n" for name in projects)
        listed = p.state / "sync" / f"{account_id(account)}.folders.toml"
        p.write(listed, listed.read_text(encoding="utf-8") + extra)


# --- Bulk: a profile the size of years of use (docs/benchmarks.md) -------------

def spread(key: str, n: int, size: int) -> int:
    """The `n`th pick of `key` among `size` choices, the same at every run: a
    hash, not a random draw, so that the same --now gives the same files."""
    return int.from_bytes(hashlib.blake2b(f"{key}:{n}".encode(), digest_size=8).digest(), "big") % size


# Invented sentences, for the bulk messages' and notes' texts.
SENTENCES = [
    ("Thank you for your message of last week.", "Merci pour votre message de la semaine dernière."),
    ("Please find below the details we spoke about.", "Vous trouverez ci-dessous les détails dont nous avons parlé."),
    ("The appointment can move to another day if needed.", "Le rendez-vous peut changer de jour si besoin."),
    ("Your file is complete and is being processed.", "Votre dossier est complet et en cours de traitement."),
    ("The next statement comes at the end of the month.", "Le prochain relevé arrive à la fin du mois."),
    ("The meeting room is booked for the morning.", "La salle de réunion est réservée pour la matinée."),
    ("Nothing needs to be done on your side for now.", "Rien n'est à faire de votre côté pour le moment."),
    ("The parcel left the warehouse this morning.", "Le colis a quitté l'entrepôt ce matin."),
    ("The form is due before the end of the quarter.", "Le formulaire est attendu avant la fin du trimestre."),
    ("The notes of the last meeting follow below.", "Le compte rendu de la dernière réunion suit."),
    ("Here is a summary of this month's news.", "Voici un résumé des nouvelles du mois."),
    ("Let us know if anything is missing.", "Dites-nous s'il manque quelque chose."),
    ("The opening hours change during the holidays.", "Les horaires changent pendant les vacances."),
    ("A new version of the document is ready.", "Une nouvelle version du document est prête."),
    ("We will call you back within two days.", "Nous vous rappellerons sous deux jours."),
    ("The payment was received, thank you.", "Le paiement a bien été reçu, merci."),
]


def sentences(key: str, n: int, count: int) -> list[str]:
    """`count` of the invented sentences, chosen for the `n`th of `key`."""
    return [t(*SENTENCES[spread(f"{key}-{i}", n, len(SENTENCES))]) for i in range(count)]


def folded(text: str, width: int = 76) -> str:
    """A long header value folded on continuation lines, as mail programs write it."""
    return "\r\n\t".join(text[i:i + width] for i in range(0, len(text), width))


def signature(key: str, n: int, length: int) -> str:
    """Invented base64 of `length` characters: a signature's look, signing nothing."""
    out = b""
    while len(out) * 4 // 3 < length + 4:
        out += hashlib.blake2b(f"{key}:{n}:{len(out)}".encode()).digest()
    return base64.b64encode(out).decode("ascii")[:length]


def bulk_full_message(n: int, role: str, mine: str, when: datetime) -> str:
    """One bulk message as a provider delivers one (--bulk-shape full): the
    servers' Received lines, a DKIM signature and ARC's, Sioul's and the
    provider's Authentication-Results (so that nothing is checked again, nor
    asked of a DNS server), a list's headers on one in three, a reply's on one
    in five; a text and an HTML body of a few to some twenty kilobytes; one in
    twenty with a PDF of a few pages. Some 15 kB on average. Invented: every
    signature is made-up base64, every host on a reserved domain."""
    k = n % 300
    sender = ("Noa Ferrand", mine) if role == "sent" else (f"Sender {k}", f"s{k}@bulk.example")
    to = f"s{k}@bulk.example" if role == "sent" else mine
    stamp = unix(when)
    date = mail_date(when)
    later = lambda seconds: mail_date(when + timedelta(seconds=seconds))
    head = []
    if role != "sent":
        checks = "dkim=pass header.d=bulk.example; spf=pass smtp.mailfrom=bulk.example; dmarc=pass header.from=bulk.example"
        head += [
            f"Return-Path: <{sender[1]}>",
            f"Delivered-To: {mine}",
            f"Received: from {PROVIDER} (localhost [127.0.0.1]) by {PROVIDER} with LMTP id {signature('lmtp', n, 16)}; {later(5)}",
            f"Received: from mail{k % 7}.bulk.example (mail{k % 7}.bulk.example [192.0.2.{10 + k % 200}])\r\n\tby {PROVIDER} with ESMTPS id {signature('smtp', n, 12)}\r\n\t(version=TLS1_3 cipher=TLS_AES_256_GCM_SHA384 bits=256 verify=NO); {later(4)}",
            f"Received: from [10.0.{k % 250}.{n % 250}] (unknown [198.51.100.{n % 250}])\r\n\tby mail{k % 7}.bulk.example with ESMTPSA id {signature('submit', n, 12)}; {later(1)}",
            f"Authentication-Results: {SIOUL}; {checks}",
            f"Authentication-Results: {PROVIDER};\r\n\tdkim=pass (2048-bit key) header.d=bulk.example header.i=@bulk.example header.b={signature('b', n, 8)};\r\n\tspf=pass smtp.mailfrom=s{k}@bulk.example; dmarc=pass (p=none dis=none) header.from=bulk.example",
            f"ARC-Seal: i=1; a=rsa-sha256; t={stamp}; cv=none; d={PROVIDER}; s=arc-2026;\r\n\tb={folded(signature('arc-seal', n, 344))}",
            f"ARC-Message-Signature: i=1; a=rsa-sha256; c=relaxed/relaxed; d={PROVIDER}; s=arc-2026; t={stamp};\r\n\th=from:to:subject:date:message-id; bh={signature('arc-bh', n, 43)}=;\r\n\tb={folded(signature('arc-ms', n, 344))}",
            f"ARC-Authentication-Results: i=1; {PROVIDER}; {checks}",
        ]
    head += [
        f"DKIM-Signature: v=1; a=rsa-sha256; c=relaxed/relaxed; d={domain_of(sender[1])}; s=mail2026; t={stamp};\r\n\th=from:to:subject:date:message-id:mime-version:content-type;\r\n\tbh={signature('bh', n, 43)}=;\r\n\tb={folded(signature('dkim', n, 344))}",
        f"From: {address(*sender)}",
        f"To: {to}",
        f"Subject: {header_text(t(f'Message {n} about the matter {n % 50}', f'Message {n} au sujet de l’affaire {n % 50}'))}",
        f"Date: {date}",
        f"Message-ID: <bulk-{n}@bulk.example>",
        "MIME-Version: 1.0",
        "X-Mailer: Exemple Mail 4.2",
    ]
    if n % 5 == 4 and n >= 7:
        head += [f"In-Reply-To: <bulk-{n - 7}@bulk.example>", f"References: <bulk-{n - 7}@bulk.example>"]
    if role != "sent" and k % 3 == 0:
        head += [f"List-Id: <news{k % 10}.bulk.example>", f"List-Unsubscribe: <mailto:leave-{k}@bulk.example>"]
    paragraphs = [" ".join(sentences("mail", n * 16 + j, 2 + spread("mail-length", n * 16 + j, 4))) for j in range(3 + spread("mail-paragraphs", n, 10))]
    text = "\r\n\r\n".join(paragraphs) + "\r\n"
    links = "".join(f'<p style="margin:0 0 8px 0"><a href="https://news.bulk.example/l/{n}/{i}" style="color:#2a5d84;text-decoration:underline">{html_escape(t("Read more", "Lire la suite"))} ({i})</a></p>\r\n'
                    for i in range(2 + spread("mail-links", n, 8)))
    html = ('<!DOCTYPE html>\r\n<html><head><meta charset="utf-8"><style>body{font-family:Arial,Helvetica,sans-serif;color:#222222;background:#f4f4f4}'
            '.box{max-width:600px;margin:0 auto;padding:16px;background:#ffffff}</style></head>\r\n<body><table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr><td class="box">\r\n'
            + "".join(f'<p style="margin:0 0 12px 0;line-height:1.5;font-size:15px">{html_escape(paragraph)}</p>\r\n' for paragraph in paragraphs)
            + links + '<p style="font-size:12px;color:#777777">bulk.example</p>\r\n</td></tr></table></body></html>\r\n')
    alternative = f"=_sioul_bulk_alt_{n}"
    body = [f"--{alternative}", "Content-Type: text/plain; charset=UTF-8", "Content-Transfer-Encoding: 8bit", "", text,
            f"--{alternative}", "Content-Type: text/html; charset=UTF-8", "Content-Transfer-Encoding: 8bit", "", html, f"--{alternative}--", ""]
    if n % 20 == 7:
        mixed = f"=_sioul_bulk_mix_{n}"
        lines = [t(f"Statement {n}", f"Relevé {n}")] + [" ".join(sentences("pdf", n * 1000 + j, 2)) for j in range(300 + spread("pdf", n, 900))]
        attached = base64.encodebytes(pdf(lines)).decode("ascii").replace("\n", "\r\n")
        head.append(f'Content-Type: multipart/mixed; boundary="{mixed}"')
        parts = [f"--{mixed}", f'Content-Type: multipart/alternative; boundary="{alternative}"', ""] + body + [
            f"--{mixed}", f'Content-Type: application/pdf; name="statement-{n}.pdf"', f'Content-Disposition: attachment; filename="statement-{n}.pdf"',
            "Content-Transfer-Encoding: base64", "", attached, f"--{mixed}--", ""]
    else:
        head.append(f'Content-Type: multipart/alternative; boundary="{alternative}"')
        parts = body
    return "\r\n".join(head) + "\r\n\r\n" + "\r\n".join(parts)


# Invented words for the bulk tasks' titles.
TASK_VERBS = [("Call", "Appeler"), ("Write to", "Écrire à"), ("Check with", "Vérifier avec"), ("Pay", "Payer"), ("Answer", "Répondre à"), ("Book", "Réserver"),
              ("Send the papers to", "Envoyer les papiers à"), ("Ask", "Demander à"), ("Thank", "Remercier"), ("Sort the mail of", "Trier le courrier de")]
TASK_OBJECTS = [("the insurer", "l'assureur"), ("the bank", "la banque"), ("the landlord", "le propriétaire"), ("the school", "l'école"), ("the plumber", "le plombier"),
                ("the tax office", "les impôts"), ("the garage", "le garage"), ("the dentist", "le dentiste"), ("the library", "la médiathèque"), ("the club", "le club"),
                ("the printer", "l'imprimeur"), ("the town hall", "la mairie")]


def write_bulk_tasks(p: Profile, count: int):
    """`count` invented tasks more (--bulk-tasks N, docs/benchmarks.md), in
    groups of ten over the two lists of tasks: three in ten done over the last
    year, the others open, one in three of those with a day it is due, one in
    five started, one in twenty under way, one in eight in a project of the
    demo; in each group one bigger task with three steps in order; a note
    with boxes to tick on one in four. Made up."""
    c = p.clock
    work, admin = t("work", "travail"), t("admin", "démarches")
    kinds = ["make", "online", "write", "call", "read", "out"]
    projects = ["fernhill", "taxes-2026", "choir"]
    estimates = [5, 10, 15, 20, 30, 45, 60, 90, 120]
    for n in range(count):
        group, place = divmod(n, 10)
        calendar = "work-tasks" if group % 2 == 0 else "home-tasks"
        verb, thing = TASK_VERBS[spread("task-verb", n, len(TASK_VERBS))], TASK_OBJECTS[spread("task-object", n, len(TASK_OBJECTS))]
        title = f"{t(*verb)} {t(*thing)} ({n})"
        made_ago = 1 + spread("task-made", n, 400)
        created = c.at(c.day(-made_ago), "09:00")
        done = place in (0, 1, 2)
        steps = place in (4, 5, 6)
        completed = c.at(c.day(-spread("task-done", n, made_ago)), "17:00") if done else None
        status = "COMPLETED" if done else ("IN-PROCESS" if spread("task-going", n, 20) == 0 else "NEEDS-ACTION")
        due = c.day(spread("task-due-day", n, 100) - 20) if not done and spread("task-due", n, 3) == 0 else None
        start = c.day(-spread("task-start-day", n, 30)) if not done and spread("task-start", n, 5) == 0 else None
        notes = t(f"What this needs ({n}).\n\n- [ ] Find the papers\n- [ ] Write the answer", f"Ce qu'il faut ({n}).\n\n- [ ] Trouver les papiers\n- [ ] Écrire la réponse") if spread("task-notes", n, 4) == 0 else ""
        categories = [work if calendar == "work-tasks" else admin] + (["someday"] if spread("task-someday", n, 15) == 0 else [])
        text = task(c, f"bulk-{n}", title, status=status, start=start, due=due, estimate=estimates[spread("task-estimate", n, len(estimates))],
                    kind=kinds[spread("task-kind", n, len(kinds))], categories=categories,
                    project=projects[n % 3] if spread("task-project", n, 8) == 0 else None,
                    parent=f"bulk-{group * 10 + 3}" if steps and group * 10 + 3 < count else None, order=1000 * (place - 3) if steps else None,
                    notes=notes, completed=completed, created=created)
        p.write(p.data / "calendars" / DAV / calendar / f"demo-task-bulk-{n}.ics", text, completed or created)


# Invented first names any person may have, and syllables for invented family names.
FIRST_NAMES = ["Alex", "Sam", "Robin", "Charlie", "Jules", "Camille", "Dominique", "Morgan", "Lou", "Eden", "Sacha", "Ange", "Claude", "Maxime", "Andrea", "Noa"]
SYLLABLES = ["ba", "ce", "di", "fo", "ga", "lu", "mi", "no", "pa", "ri", "sa", "to", "va", "ze", "mor", "lin"]


def write_bulk_contacts(p: Profile, count: int):
    """`count` invented contacts more (--bulk-contacts N), in the demo's
    address book: the first 150 are the bulk messages' senders (their
    addresses, s0@bulk.example to s149@bulk.example), the others write from
    nowhere; one in four with an organisation, one in five with a number of
    the range kept for fiction (for the first 5,000), one in twelve with a
    birthday, one in five in a group, one in six with a note. No postal
    address: none is looked up on a map. Made up."""
    groups = [t("clients", "clients"), t("family", "famille"), t("friends", "amis"), t("colleagues", "collègues")]
    for n in range(count):
        last = "".join(SYLLABLES[spread(f"surname-{i}", n, len(SYLLABLES))] for i in range(2 + spread("surname-length", n, 2))).capitalize()
        first = FIRST_NAMES[spread("first-name", n, len(FIRST_NAMES))]
        person = dict(name=f"{first} {last}", first=first, last=last, email=[("home", f"s{n}@bulk.example" if n < 150 else f"person{n}@bulk.example")])
        if n % 5 == 0 and n < 5000:
            m = n // 5
            person["phone"] = [("cell", f"+33 4 65 71 {90 + (m // 100) % 10} {m % 100:02d}")]
        if spread("contact-org", n, 4) == 0:
            person["org"] = t(f"Company {n % 40}", f"Société {n % 40}")
            person["title"] = t("Adviser", "Conseil")
        if spread("contact-birthday", n, 12) == 0:
            person["bday"] = f"--{1 + spread('bday-month', n, 12):02d}-{1 + spread('bday-day', n, 28):02d}"
        if spread("contact-group", n, 5) == 0:
            person["cats"] = [groups[spread("contact-which", n, len(groups))]]
        if spread("contact-note", n, 6) == 0:
            person["note"] = " ".join(sentences("contact", n, 2))
        p.write(p.data / "contacts" / DAV / "contacts" / f"demo-contact-bulk-{n}.vcf", vcard(f"bulk-{n}", person))


def write_bulk_events(p: Profile, count: int):
    """`count` invented events more (--bulk-events N), in the personal
    calendar: the first sixty one a day in the next two months, at 20:00 for
    half an hour (the demo's days keep their own shape); the others over the
    last two years, from 8:00 to 19:00, one in fifteen over a whole day, one in
    forty every week twelve times (each ending before today), one in five with
    a place, one in six with a description. Made up."""
    c = p.clock
    folder = p.data / "calendars" / DAV / "personal"
    titles = [("Meeting", "Réunion"), ("Appointment", "Rendez-vous"), ("Lunch", "Déjeuner"), ("Call", "Appel"), ("Class", "Cours"), ("Visit", "Visite")]
    for n in range(count):
        uid = f"bulk-event-{n}"
        title = f"{t(*titles[spread('event-title', n, len(titles))])} {n}"
        lines = ["BEGIN:VEVENT", f"UID:{uid}"]
        if n < 60:
            day = c.day(n + 1)
            begin = c.at(day, "20:00")
            lines += [f"DTSTART:{utc(begin)}", f"DTEND:{utc(begin + timedelta(minutes=30))}"]
        else:
            day = c.day(-1 - spread("event-day", n, 730))
            if spread("event-whole-day", n, 15) == 0:
                lines += [f"DTSTART;VALUE=DATE:{ics_date(day)}", f"DTEND;VALUE=DATE:{ics_date(day + timedelta(days=1))}"]
                begin = c.at(day, "00:00")
            else:
                begin = c.at(day, f"{8 + spread('event-hour', n, 11):02d}:{15 * spread('event-minute', n, 4):02d}")
                lines += [f"DTSTART:{utc(begin)}", f"DTEND:{utc(begin + timedelta(minutes=[30, 45, 60, 90, 120][spread('event-length', n, 5)]))}"]
            if spread("event-weekly", n, 40) == 0 and (c.today - day).days > 100:
                lines.append("RRULE:FREQ=WEEKLY;COUNT=12")
        made = begin - timedelta(days=3)
        lines.insert(2, f"DTSTAMP:{utc(made)}")
        lines.append(f"SUMMARY:{escape(title)}")
        if spread("event-place", n, 5) == 0:
            lines.append(f"LOCATION:{escape(t(f'Room {n % 12}', f'Salle {n % 12}'))}")
        if spread("event-notes", n, 6) == 0:
            lines.append(f"DESCRIPTION:{escape(' '.join(sentences('event', n, 2)))}")
        lines.append("END:VEVENT")
        p.write(folder / f"{uid}.ics", vcalendar(lines), made)


def write_bulk_notes(p: Profile, count: int):
    """`count` invented notes more (--bulk-notes N): two in five a journal's
    days going back from yesterday, one in five reading notes, one in four
    notes of twelve projects, the rest ideas; a few hundred to a few thousand
    characters each, linked to earlier ones by [[wikilinks]], one in three
    with a tag, one in four with front matter, one in three with boxes to
    tick; their times over the last three years. Made up."""
    c = p.clock

    def place(m: int) -> tuple[str, str, datetime]:
        """The `m`th note's folder, name and time."""
        kind = spread("note-kind", m, 20)
        if kind < 8:
            day = c.day(-(m + 1))
            return t("Journal", "Journal") + f"/{day.year}", day.isoformat(), c.at(day, "21:00")
        when = c.at(c.day(-spread("note-day", m, 1095)), "18:00")
        if kind < 12:
            return t("Reading", "Lectures"), t(f"Book {m}", f"Livre {m}"), when
        if kind < 17:
            return t("Projects", "Projets") + "/" + t(f"Project {1 + spread('note-project', m, 12):02}", f"Projet {1 + spread('note-project', m, 12):02}"), t(f"Note {m}", f"Note {m}"), when
        return t("Ideas", "Idées"), t(f"Idea {m}", f"Idée {m}"), when

    tags = ["reading", "idea", "project", "admin", "later"]
    for n in range(count):
        folder, name, when = place(n)
        parts = []
        if spread("note-front", n, 4) == 0:
            parts.append(f"---\ntags: [{tags[spread('note-front-tag', n, len(tags))]}]\ncreated: {when.date().isoformat()}\n---\n")
        parts.append(f"# {name}\n")
        for j in range(1 + spread("note-paragraphs", n, 6)):
            parts.append(" ".join(sentences("note", n * 8 + j, 2 + spread("note-length", n * 8 + j, 5))) + "\n")
        if spread("note-boxes", n, 3) == 0:
            parts.append("\n".join(f"- [{'x' if (n + i) % 3 == 0 else ' '}] " + sentences("note-box", n * 4 + i, 1)[0] for i in range(3)) + "\n")
        if n > 0:
            linked = sorted({spread(f"note-link-{i}", n, n) for i in range(spread("note-links", n, 4))})
            if linked:
                parts.append(t("See also ", "Voir aussi ") + ", ".join(f"[[{place(m)[1]}]]" for m in linked) + ".\n")
        if spread("note-tag", n, 3) == 0:
            parts.append(f"#{tags[spread('note-hash-tag', n, len(tags))]}\n")
        p.write(p.notes / folder / f"{name}.md", "\n".join(parts), when)


def moving_note(p: Profile):
    """A message the demo moved into its archive without its server saying
    where (crates/sioul-core/src/mailmoved.rs): opened from elsewhere, it is
    on its way there. Made up: no message holds this id. Noted now, by the
    computer's clock, as the note is believed three days."""
    p.write(p.state / "sync" / "moved.toml", f'[[moved]]\naccount = "{account_id("work")}"\naddress = "mid:on-its-way@example.org"\nfolder = "Archive"\nat = {int(datetime.now().timestamp())}\n')


def write_extension(p: Profile):
    """An extension enabled on this device whose last sign-in was refused
    (docs/extensions.md): its record (crates/sioul-core/src/extensions/state.rs,
    the problem and its own detail) and the last lines of its log, as Sioul
    writes them, for its card's detail and its Details…. Invented: the service,
    its hosts on .example, the times; nothing is fetched, it never runs (not
    signed in)."""
    c = p.clock
    stamp = lambda moment: moment.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    p.write(p.state / "extensions.toml", f"""[[extension]]
enabled = true
signed_in = false
last_run = {unix(c.ago(hours=2))}
last_brought = {unix(c.ago(hours=26))}
agendas = []
problem = "sign-in"
detail = "sign-in: the password sign-in (accounts.bookings.example) answered HTTP 400 with INVALID_LOGIN_CREDENTIALS: the email or the password was refused"

[extension.offer]
id = "bookings"
version = "0.2.1"
interface = 1
brings = ["agenda", "contacts"]
hosts = ["accounts.bookings.example", "tokens.bookings.example", "api.bookings.example", "feed.bookings.example"]
credentials = ["email", "password", "web-address"]
file = "bookings-0.2.1.wasm"
sha256 = "{"0" * 64}"

[extension.offer.name]
en = "Salon bookings (unofficial)"
fr = "Réservations du salon (non officiel)"

[extension.offer.about]
en = "A salon's appointments, as one read-only agenda of busy time, into a calendar you choose."
fr = "Les rendez-vous d’un salon, en un agenda en lecture seule de temps occupé, dans un calendrier que vous choisissez."
""", c.ago(minutes=1))
    lines = [
        (c.ago(hours=26), "refresh"),
        (c.ago(hours=26), "sioul: keyring: its entry read (612 bytes)"),
        (c.ago(hours=26), "sioul: POST tokens.bookings.example/v1/token answered 200 in 318 ms (1840 bytes)"),
        (c.ago(hours=26), "sioul: POST api.bookings.example/v1/businesses/[hidden]:runQuery answered 200 in 905 ms (48211 bytes)"),
        (c.ago(hours=26), "refresh: 64 appointment(s) from the agenda's documents"),
        (c.ago(hours=26), "sioul: GET feed.bookings.example/calendar answered 200 in 512 ms (30177 bytes)"),
        (c.ago(hours=26), "refresh: 95 event(s) from the feed, 0 that do not read"),
        (c.ago(hours=2), "refresh"),
        (c.ago(hours=2), "sioul: keyring: its entry read (612 bytes)"),
        (c.ago(hours=2), "sioul: POST tokens.bookings.example/v1/token answered 400 in 296 ms (122 bytes)"),
        (c.ago(hours=2), "refresh: the token's renewal (tokens.bookings.example) answered HTTP 400 with TOKEN_EXPIRED: the sign-in kept here has ended"),
        (c.ago(minutes=6), "sioul: the sign-in form shown (email, password, web-address)"),
        (c.ago(minutes=4), "sioul: the sign-in form sent: email filled (spaces around it taken out), password filled, web-address filled"),
        (c.ago(minutes=4), "sign-in"),
        (c.ago(minutes=4), "sioul: POST accounts.bookings.example/v1/accounts:signInWithPassword answered 400 in 412 ms (231 bytes)"),
        (c.ago(minutes=4), "sign-in: the password sign-in (accounts.bookings.example) answered HTTP 400 with INVALID_LOGIN_CREDENTIALS: the email or the password was refused"),
    ]
    p.write(p.state / "extensions" / "bookings.log", "".join(f"{stamp(at)} {line}\n" for at, line in lines), c.ago(minutes=4))


def write_calls(p: Profile):
    """The calls a phone of yours screened, as its log reaches a computer
    through the sharing (crates/sioul-core/src/calls.rs, `Held`; the phone's
    name in the sharing invented): what that computer's Porch lists of those it
    declined, at the times their callers may reach you, and on the doctor's
    sheet the calls of the month; and its call history (`Logged`): the calls
    missed, one of yours that did not reach them. Fiction numbers: ARCEP's
    01 99 00 and 04 65 71."""
    c = p.clock

    def call(moment: datetime, key: str, who: str, column: str, why: str = "matrix", rang: bool = False) -> str:
        line = {"at": unix(moment) * 1000}
        if key:
            line["key"] = key
        else:
            line["hidden"] = True
        line.update({"who": who, "column": column, "why": why, "rang": rang})
        return json.dumps(line, separators=(",", ":")) + "\n"

    doctor = "+33465714770"
    stranger = "+33199001234"
    lines = [
        call(c.at(c.day(-12), "18:40"), doctor, "safe", "leisure", rang=True),
        call(c.at(c.weekday_before(-3), "10:05"), doctor, "safe", "work", rang=True),
        call(c.at(c.day(-1), "23:10"), doctor, "safe", "sleep"),
        call(c.at(c.today, "06:50"), stranger, "stranger", "sleep"),
        call(c.at(c.today, "07:25"), stranger, "stranger", "sleep"),
        call(c.at(c.today, "07:31"), stranger, "stranger", "sleep", why="repeat", rang=True),
        call(c.at(c.today, "12:40"), "", "hidden", "meals"),
    ]
    p.write(p.state / "calls" / "log" / "demo-phone.jsonl", "".join(lines))

    # The phone's call history (`Logged`), once Sioul may read it: Marc's two calls
    # missed this morning, and one of yours to Sophie that reached a voicemail
    # (docs/porch.md, "Calls missed, and calls of yours that did not reach them").
    def logged(moment: datetime, key: str, kind: str, out: bool = False, seconds: int = 0) -> str:
        line = {"at": unix(moment) * 1000, "key": key}
        if out:
            line["out"] = True
        if seconds:
            line.update({"answered": True, "seconds": seconds})
        line["kind"] = kind
        return json.dumps(line, separators=(",", ":")) + "\n"

    marc, sophie = "+33465716325", "+33465713052"
    history = [
        logged(c.at(c.today, "09:12"), marc, "missed"),
        logged(c.at(c.today, "09:40"), marc, "missed"),
        logged(c.at(c.today, "11:05"), sophie, "outgoing", out=True, seconds=38),
    ]
    p.write(p.state / "calls" / "log" / "history" / "demo-phone.jsonl", "".join(history))


def write_stars(p: Profile):
    """Starred people both ways (crates/sioul-core/src/stars.rs), on: three
    people on the Always through list, each saying where it is starred, as
    the phone "Moss" (the stand-in id `phone-id`, the steps' own) left them at
    its last look: the doctor starred, Maud not starred yet, Priya in none
    of its contacts; the demo's address book looked at, no card marked
    favourite there, so its favourites cannot be kept in step yet (the
    list's block says it). Its pictures: SIOUL_GRAB_STEPS=phones."""
    config = p.config / "config.toml"
    p.write(config, config.read_text(encoding="utf-8") + '\n[dnd]\nstars = true\n\n[device."phone-id"]\nname = "Moss"\n')
    people = [
        ("demo-always-varga", "Dr Elena Varga", "+33 4 65 71 47 70", "", "starred"),
        ("demo-always-maud", "Maud Ferrand", "+262 6 39 98 12 30", "maud.ferrand@example.org", "not-starred"),
        ("demo-always-priya", "Priya Nair", "+262 6 39 98 90 46", "", "absent"),
    ]
    lines = []
    for pid, name, phone, email, state in people:
        lines.append(f'[[person]]\nid = "{pid}"\nname = {toml_string(name)}\nphones = ["{phone}"]\n' + (f'emails = ["{email}"]\n' if email else "") + f'\n[person.starred]\nphone-id = "{state}"\n')
    p.write(p.config / "dnd-people.toml", "\n".join(lines))
    p.write(p.state / "stars" / DAV / "contacts.json", json.dumps({"starred": [], "looked": unix(p.clock.now)}))


def write_phone_messages(p: Profile):
    """The messages a phone's notifications brought, as its log reaches a
    computer through the sharing (crates/sioul-core/src/phonemsgs.rs, `Line`;
    the phone's name in the sharing invented): a text from the doctor while you slept, a pharmacy's,
    a service's, a code said without it, a chat's whose words stayed on the
    phone. Fiction numbers: ARCEP's 01 99 00 and 04 65 71. The apps by their real
    ids, /e/'s Message and Signal, since Sioul knows apps by them (an SMS app's
    texts, `appnotes.rs`; marked read by a reply, `replies::MARKS_READ`); the
    senders invented. The part itself: `write_here`."""
    c = p.clock

    def line(moment: datetime, name: str, who: str, text: str = "", key: str = "", talk: str = "", kind: str = "text", **more) -> str:
        at = unix(moment) * 1000
        fields = {"at": at, "id": f"{at}-{talk or name}", "app": "foundation.e.message" if kind == "text" else "org.thoughtcrime.securesms", "label": "Message" if kind == "text" else "Signal", "kind": kind}
        fields.update({k: v for k, v in {"talk": talk, "name": name, "key": key, "who": who, "text": text}.items() if v})
        fields.update(more)
        fields["shows"] = at
        return json.dumps(fields, ensure_ascii=False, separators=(",", ":")) + "\n"

    doctor = "+33465714770"
    lines = [
        line(c.at(c.day(-1), "23:10"), "Dr Elena Varga", "safe", t("Could you call me back tomorrow morning? Nothing worrying.", "Pourriez-vous me rappeler demain matin ? Rien d’inquiétant."), doctor, "doctor"),
        line(c.at(c.today, "09:41"), t("Linden Pharmacy", "Pharmacie des Tilleuls"), "stranger", t("Your prescription is ready. We are open until 19:30.", "Votre ordonnance est prête. Nous sommes ouverts jusqu’à 19 h 30."), "+33199001234", "pharmacy"),
        line(c.at(c.today, "10:15"), t("HEALTHCOVER", "CAISSESANTE"), "automaton", t("Your certificate is available in your account.", "Votre attestation est disponible dans votre compte.")),
        line(c.at(c.today, "11:05"), t("My Bank", "Ma Banque"), "", code=True),
        line(c.at(c.today, "13:02"), "Sam", "neutral", "", "", "sam", kind="chat", withheld=True),
    ]
    p.write(p.state / "phone-messages" / "log" / "demo-phone.jsonl", "".join(lines))


def parcel_png() -> bytes:
    """A parcel on a relay point's counter, as a courier photographs it: a taped box on a grey counter."""
    def pixel(x: int, y: int):
        if 50 <= x < 190 and 40 <= y < 140:
            if 112 <= x < 128 or 84 <= y < 94:
                return (214, 196, 150)  # the tape
            shade = 12 if x > 170 or y > 128 else 0
            return (176 - shade, 128 - shade, 78 - shade)
        if y >= 140:
            return (150, 150, 146)
        return (232, 230, 224)
    return png(240, 180, pixel)


def write_texts(p: Profile):
    """texts: the texts a phone read for this computer, and those written here
    for it to send, with what became of them (crates/sioul-core/src/texts.rs,
    `Text`, `Request`, `Outcome`), as the demo's stand-ins ("demo:" and the
    plain line, which the demo profile alone reads; a media file kept plain):
    the doctor's, a pharmacy's answered and delivered, one deleted on the
    phone, a courier's multimedia message with its picture and a video left
    on the phone, a text that waited too long and one waiting for the phone,
    and a week's conversation with Priya from the choir, one of Priya's texts
    held up by the network for hours (placed when it was written, said when it
    arrived), and a long text of the courier's still on its way.
    Fiction numbers: ARCEP's 01 99 00 and 04 65 71."""
    import hashlib
    c = p.clock

    def line(fields: dict) -> str:
        return "demo:" + json.dumps(fields, ensure_ascii=False, separators=(",", ":")) + "\n"

    def text(id: str, moment: datetime, box: str, number: str, body: str, thread: str) -> str:
        return line({"id": id, "at": unix(moment) * 1000, "thread": thread, "box": box, "with": [number], "body": body, "sub": 1})

    doctor, pharmacy, courier = "+33465714770", "+33199001234", "+33465710042"
    log = [
        text("sms-101", c.at(c.day(-1), "23:10"), "in", doctor, t("Could you call me back tomorrow morning? Nothing worrying.", "Pourriez-vous me rappeler demain matin ? Rien d’inquiétant."), "3"),
        text("sms-102", c.at(c.today, "08:05"), "out", doctor, t("Of course, I will call at nine.", "Bien sûr, j’appelle à neuf heures."), "3"),
        text("sms-103", c.at(c.today, "09:41"), "in", pharmacy, t("Your prescription is ready. We are open until 19:30.", "Votre ordonnance est prête. Nous sommes ouverts jusqu’à 19 h 30."), "5"),
        text("sms-104", c.at(c.today, "10:03"), "out", pharmacy, t("Thank you, I will come by tonight.", "Merci, je passe ce soir."), "5"),
        text("sms-105", c.at(c.today, "11:20"), "in", courier, t("Your parcel is at the relay point until Saturday.", "Votre colis est au point relais jusqu’à samedi."), "6"),
        text("sms-106", c.at(c.day(-1), "18:30"), "in", pharmacy, t("Reminder: the pharmacy closes early on Thursday.", "Rappel : la pharmacie ferme plus tôt jeudi."), "5"),
        line({"id": "sms-106", "at": unix(c.at(c.day(-1), "18:30")) * 1000, "box": "in", "with": [pharmacy], "deleted": unix(c.at(c.today, "07:00")) * 1000}),
    ]
    # The courier's multimedia message: its picture kept here (the demo's media are plain), its video left on the phone.
    picture = parcel_png()
    digest = hashlib.sha256(picture).hexdigest()
    p.write(p.data / "texts" / "media" / digest, picture)
    log.append(line({"id": "mms-21", "at": unix(c.at(c.today, "11:22")) * 1000, "thread": "6", "box": "in", "with": [courier],
                     "body": t("Here is your parcel at the counter.", "Voici votre colis au comptoir."), "sub": 1, "picture": True,
                     "parts": [{"seq": -1, "ct": "application/smil", "text": "<smil/>", "state": "text"},
                               {"seq": 0, "ct": "image/png", "name": t("parcel.png", "colis.png"), "size": len(picture), "hash": digest, "state": "here"},
                               {"seq": 1, "ct": "video/mp4", "name": t("counter.mp4", "comptoir.mp4"), "size": 31_457_280, "state": "too-big"},
                               {"seq": 2, "ct": "text/plain", "text": t("Here is your parcel at the counter.", "Voici votre colis au comptoir."), "state": "text"}]}))
    # A long conversation with Priya from the choir, over the last week: the thread's days and its length.
    priya = "+262639989046"
    week = [
        (-6, "18:02", "in", "Did you get the new score for the winter concert?", "Tu as reçu la nouvelle partition pour le concert d’hiver ?"),
        (-6, "18:20", "out", "Yes, this morning. The second page is hard for the altos.", "Oui, ce matin. La deuxième page est difficile pour les altos."),
        (-6, "18:21", "in", "It is for everyone. We can work on it on Thursday.", "Pour tout le monde. On peut la travailler jeudi."),
        (-5, "08:45", "in", "Rehearsal moved to the small hall, the big one is booked.", "La répétition passe dans la petite salle, la grande est réservée."),
        (-5, "09:10", "out", "Noted. Same time?", "Noté. Même heure ?"),
        (-5, "09:12", "in", "Same time, half past seven.", "Même heure, sept heures et demie."),
        (-4, "19:05", "in", "Can you bring the music stands from the cupboard?", "Tu peux apporter les pupitres du placard ?"),
        (-4, "19:30", "out", "I will take three. I have no room for more on the bike.", "J’en prends trois. Je n’ai pas plus de place sur le vélo."),
        (-4, "19:31", "in", "Three is fine, Hugo brings the rest.", "Trois, c’est bien, Hugo apporte le reste."),
        (-3, "12:15", "out", "I found a recording of the piece, slower than ours.", "J’ai trouvé un enregistrement du morceau, plus lent que le nôtre."),
        (-3, "12:40", "in", "Send me the link, I will listen tonight.", "Envoie-moi le lien, j’écoute ce soir."),
        (-3, "12:41", "out", "It is in the choir's mail, under Tuesday.", "Il est dans le courrier de la chorale, à mardi."),
        (-3, "21:50", "in", "Listened. Their tempo is better for the breathing.", "Écouté. Leur tempo est meilleur pour la respiration."),
        (-2, "07:55", "in", "Coffee before rehearsal? The café by the hall opens at seven.", "Un café avant la répétition ? Le café près de la salle ouvre à sept heures."),
        (-2, "08:30", "out", "Gladly, at a quarter past seven.", "Avec plaisir, à sept heures et quart."),
        (-2, "22:10", "in", "Good evening tonight. The altos sounded much surer.", "Bonne soirée ce soir. Les altos étaient bien plus sûres."),
        (-2, "22:14", "out", "Thank you for your patience with the second page.", "Merci pour ta patience avec la deuxième page."),
        (-1, "10:02", "in", "The concert programme is printed. I have yours.", "Le programme du concert est imprimé. J’ai le tien."),
        (-1, "10:20", "out", "Keep it until Thursday, please.", "Garde-le jusqu’à jeudi, s’il te plaît."),
        (-1, "17:45", "in", "Of course. Do not forget the black folder.", "Bien sûr. N’oublie pas la pochette noire."),
        (0, "08:12", "in", "Thursday we start with the warm-up at seven sharp.", "Jeudi on commence l’échauffement à sept heures pile."),
        (0, "08:30", "out", "I will be there. Thank you for organising everything.", "Je serai là. Merci de tout organiser."),
    ]
    for n, (day, hour, box, english, french) in enumerate(week):
        log.append(text(f"sms-{140 + n}", c.at(c.day(day), hour), box, priya, t(english, french), "9"))
    # Written last night, it reached the phone this morning (its row's `date_sent` before its `date`):
    # the thread places it when it was written and says when it arrived (docs/texts.md, "When a text was sent").
    written, arrived = unix(c.at(c.day(-1), "22:40")) * 1000, unix(c.at(c.today, "06:55")) * 1000
    late = t("The hall is free from seven on Thursday, we can set up the chairs before.", "La salle est libre dès sept heures jeudi, on peut installer les chaises avant.")
    log.append(line({"id": f"sms-170@{arrived}", "at": arrived, "thread": "9", "box": "in", "with": [priya], "body": late, "sub": 1,
                     "fields": {"_id": 170, "thread_id": 9, "address": priya, "date": arrived, "date_sent": written, "type": 1, "read": 1, "body": late}}))
    # SIOUL_DEMO_TEXTS_MANY=N: N older texts with Priya, a picture every fortieth, as a
    # phone's whole history brings them (the page with a long thread: tools/demo, "texts").
    many = int(os.environ.get("SIOUL_DEMO_TEXTS_MANY", "0") or 0)
    start = c.ago(hours=24 * 8)
    for n in range(many):
        moment = start - timedelta(minutes=37 * (many - n))
        english, french = week[n % len(week)][3], week[n % len(week)][4]
        if n % 40 == 0:
            log.append(line({"id": f"mms-{9000 + n}", "at": unix(moment) * 1000, "thread": "9", "box": "in" if n % 2 else "out", "with": [priya],
                             "body": t(english, french), "sub": 1, "picture": True,
                             "parts": [{"seq": 0, "ct": "image/png", "name": "photo.png", "size": len(picture), "hash": digest, "state": "here"},
                                       {"seq": 1, "ct": "text/plain", "text": t(english, french), "state": "text"}]}))
        else:
            log.append(text(f"sms-{10000 + n}", moment, "in" if n % 2 else "out", priya, t(english, french), "9"))
    p.write(p.data / "texts" / "log" / "demo-phone.jsonl", "".join(log))
    answered, expired, waiting = "a" * 32, "b" * 32, "c" * 32
    requests = [
        line({"key": answered, "phone": "demo-phone", "to": pharmacy, "body": t("Thank you, I will come by tonight.", "Merci, je passe ce soir."), "sub": -1, "written": unix(c.at(c.today, "10:02")) * 1000}),
        line({"key": expired, "phone": "demo-phone", "to": courier, "body": t("Thank you, I will pick it up on Friday.", "Merci, je le récupère vendredi."), "sub": -1, "written": unix(c.ago(minutes=50)) * 1000}),
        line({"key": waiting, "phone": "demo-phone", "to": courier, "body": t("Is the relay point open on Saturday morning?", "Le point relais est-il ouvert samedi matin ?"), "sub": -1, "written": unix(c.ago(minutes=1)) * 1000}),
    ]
    p.write(p.data / "texts" / "send" / "demo-desk.jsonl", "".join(requests))
    outcomes = [
        line({"key": answered, "state": "handed", "at": unix(c.at(c.today, "10:03")) * 1000}),
        line({"key": answered, "state": "sent", "at": unix(c.at(c.today, "10:03")) * 1000, "row": "sms-104"}),
        line({"key": answered, "state": "delivered", "at": unix(c.at(c.today, "10:04")) * 1000}),
        line({"key": expired, "state": "expired", "at": unix(c.ago(minutes=30)) * 1000}),
        # A long text of the courier's still on its way, two of its three parts come (docs/texts.md, "Parts still on their way").
        line({"key": "", "state": "arriving", "at": unix(c.ago(minutes=3)) * 1000, "arriving": [{"from": courier, "parts": 2, "count": 3, "sent": unix(c.ago(minutes=6)) * 1000}]}),
    ]
    p.write(p.data / "texts" / "outcome" / "demo-phone.jsonl", "".join(outcomes))
    # An AI agent's draft for the doctor, waiting in the Texts page, never sent
    # (crates/sioul-core/src/textdraft.rs; docs/mcp.md, "Texts"): this device's alone.
    p.write(p.state / "texts" / "drafts.jsonl", line({"id": "d" * 32, "to": doctor, "conversation": doctor,
                                                     "body": t("I can call at nine tomorrow, if that suits you.", "Je peux appeler demain à neuf heures, si cela vous convient."),
                                                     "written": unix(c.ago(minutes=5)) * 1000}))


def account_id(key: str) -> str:
    """The id of the work or the personal address, as the configuration names it (and the Mail page shows it)."""
    return {"work": t("work", "travail"), "personal": t("personal", "perso")}[key]


def write_topics(p: Profile, mails: list[Mail]):
    """Your word on mail's topics, as the window writes it
    (crates/sioul-core/src/topics/labels.rs): the bank's and the tax office's
    senders always under their topics, the choir's messages given theirs;
    and day one's card, the two topics it started, which the Porch says once."""
    at = int(datetime.now().timestamp())
    acts = [{"act": "sender", "at": at, "address": address, "topic": topic, "rule": "always"}
            for address, topic in ((f"no-reply@{W.bank}", "bank"), (f"no-reply@{W.tax}", "taxes"), (f"{t('refund', 'remboursement')}@{W.tax}", "taxes"))]
    acts += [{"act": "message", "at": at, "message_id": m.message_id, "topic": "choir", "forget": False}
             for m in mails if m.message_id and domain_of(m.sender[1]) == W.choir]
    p.write(p.state / "topics" / "labels" / "demo-device.jsonl", "".join(json.dumps(a, ensure_ascii=False) + "\n" for a in acts))
    p.write(p.state / "topics" / "day-one.toml", f"started = [{toml_string(t('Bank', 'Banque'))}, {toml_string(t('Taxes', 'Impôts'))}]\n")


def write_rule_acts(p: Profile, mails: list[Mail]):
    """What a rule of yours did, as the rules' record of acts keeps it
    (crates/sioul-core/src/wiring/acts.rs): the rule "demo-taxes" (made by
    the window's pictures, tools/demo/run.sh … rules) tied the tax office's
    notice to its project. Only its address and the project: never a word
    of the mail."""
    acts = [{"at": int(m.when.timestamp() * 1000) + 60_000, "rule": "demo-taxes", "object": "mid:" + m.message_id.strip("<>"),
             "act": "tie", "result": "sioul:project/taxes-2026", "wrote": True, "depth": 1}
            for m in mails if m.message_id and m.sender[1] == f"no-reply@{W.tax}"]
    p.write(p.state / "rules" / "acts" / "demo-device.jsonl", "".join(json.dumps(a) + "\n" for a in acts[:1]))


def write_mail(p: Profile, mails: list[Mail]):
    counters: dict[tuple[str, str], int] = {}
    numbered = sorted(enumerate(mails), key=lambda pair: pair[1].when)
    marks: dict[str, int] = {}
    closed_at = p.clock.ago(hours=30)
    for number, m in numbered:
        folder_key = (m.account, m.folder)
        uid = counters.get(folder_key, 3100 if m.account == "work" else 5200) + 1
        counters[folder_key] = uid
        validity = VALIDITY[m.account] + {"": 0, ".Sent": 1, ".Archive": 2, ".Junk": 3}[m.folder]
        raw = raw_message(m, number + 1)
        unique = f"{unix(m.when)}.U{validity}-{uid}.sioul"
        root = p.data / "mail" / account_id(m.account) / m.folder if m.folder else p.data / "mail" / account_id(m.account)
        for sub in ("tmp", "new", "cur"):
            (root / sub).mkdir(parents=True, exist_ok=True)
        path = root / "cur" / f"{unique}{INFO}2,{m.flags}" if m.flags else root / "new" / unique
        p.write(path, raw, m.when)
        # The Porch was last closed a day and a bit ago: what came before is done.
        if m.folder == "" and m.when < closed_at:
            marks[m.account] = max(marks.get(m.account, 0), uid)
    for account in ("work", "personal"):
        for sub in ("tmp", "new", "cur"):
            for folder in ("", ".Drafts", ".Archive", ".Junk", ".Trash"):
                (p.data / "mail" / account_id(account) / folder / sub if folder else p.data / "mail" / account_id(account) / sub).mkdir(parents=True, exist_ok=True)
        folders = [("INBOX", "INBOX", "inbox", "", False), ("Sent", "Sent", "sent", ".Sent", True), ("Drafts", "Drafts", "drafts", ".Drafts", True),
                   ("Archive", "Archive", "archive", ".Archive", True), ("Junk", "Junk", "junk", ".Junk", True), ("Trash", "Trash", "trash", ".Trash", True)]
        text = "".join(f"[[folder]]\nname = {toml_string(n)}\ndisplay = {toml_string(d)}\nrole = \"{r}\"\nlocal = {toml_string(l)}\nspecial = {'true' if s else 'false'}\n\n" for n, d, r, l, s in folders)
        p.write(p.state / "sync" / f"{account_id(account)}.folders.toml", text)
    porch = "".join(f"[done.{account_id(account)}]\nvalidity = {VALIDITY[account]}\nuid = {uid}\n\n" for account, uid in sorted(marks.items()))
    p.write(p.state / "porch.toml", porch)
    p.write(p.state / "authserv-id", SIOUL + "\n")


# --- Calendars and tasks ------------------------------------------------------

def vcalendar(component: list[str]) -> str:
    return "\r\n".join(["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Sioul//Demo profile//EN", *component, "END:VCALENDAR"]) + "\r\n"


def escape(text: str) -> str:
    return text.replace("\\", "\\\\").replace(";", "\\;").replace(",", "\\,").replace("\n", "\\n")


def offset_zone(clock: Clock) -> tuple[str, str] | None:
    """The demo's zone (a fixed offset without a name, TZ=DEMO-hh) as Sioul names it for a
    repeating event (`agenda::offset_zone`): "Etc/GMT-2" for UTC+2, and its offset; none
    for an offset that is not whole hours."""
    seconds = int(clock.now.utcoffset().total_seconds())
    if seconds % 3600:
        return None
    hours = seconds // 3600
    name = "Etc/GMT" if hours == 0 else f"Etc/GMT{'-' if hours > 0 else '+'}{abs(hours)}"
    return name, f"{'-' if seconds < 0 else '+'}{abs(hours):02d}00"


def event(clock: Clock, uid: str, title: str, day: date, start: str, end: str, *, location="", notes="", weekly=False,
          organizer=None, attendees=(), left_to_you=False, project=None, leg=None, extra=()) -> str:
    # A repeating event on its zone's own clock, with its VTIMEZONE, as Sioul writes one
    # (`agenda::time_lines`): it keeps its wall time, and shows one time; a one-off at its
    # instant in UTC, as Sioul wrote them until 28 October 2026.
    zone = offset_zone(clock) if weekly else None
    if zone:
        name, offset = zone
        wall = lambda hhmm: clock.at(day, hhmm).strftime("%Y%m%dT%H%M%S")
        times = [f"DTSTART;TZID={name}:{wall(start)}", f"DTEND;TZID={name}:{wall(end)}"]
        head = ["BEGIN:VTIMEZONE", f"TZID:{name}", "BEGIN:STANDARD", "DTSTART:19700101T000000", f"TZOFFSETFROM:{offset}", f"TZOFFSETTO:{offset}", "END:STANDARD", "END:VTIMEZONE"]
    else:
        times = [f"DTSTART:{utc(clock.at(day, start))}", f"DTEND:{utc(clock.at(day, end))}"]
        head = []
    lines = [*head, "BEGIN:VEVENT", f"UID:demo-event-{uid}", f"DTSTAMP:{utc(clock.at(clock.day(-14), '09:00'))}",
             *times, f"SUMMARY:{escape(title)}"]
    if location:
        lines.append(f"LOCATION:{escape(location)}")
    if notes:
        lines.append(f"DESCRIPTION:{escape(notes)}")
    if weekly:
        lines.append("RRULE:FREQ=WEEKLY")
    if organizer:
        lines.append(f'ORGANIZER;CN="{organizer[0]}":mailto:{organizer[1]}')
    # A meeting made in Sioul: each guest left to you to tell (SCHEDULE-AGENT=CLIENT), from your drafts.
    agent = ";SCHEDULE-AGENT=CLIENT" if left_to_you else ""
    for name, addr, answer in attendees:
        lines.append(f'ATTENDEE;CN="{name}";PARTSTAT={answer}{agent}:mailto:{addr}')
    if project:
        lines.append(f"REFID:{project}")
    # A leg of an appointment (composed tasks, part E): (its appointment's uid, BEFORE or AFTER,
    # the minutes between, from a timetable, the appointment's start or end it is set for).
    if leg:
        appointment, side, gap, timetable, was = leg
        lines.append(f"RELATED-TO;RELTYPE=PARENT:demo-event-{appointment}")
        lines.append(f"X-SIOUL-ANCHOR;GAP=PT{gap}M{';TIMETABLE=TRUE' if timetable else ''};WAS={utc(clock.at(day, was))}:{side}")
    # Lines of Sioul's own given as they are: a child's event's kind, who takes it (part 3).
    lines.extend(extra)
    lines.append("END:VEVENT")
    return vcalendar(lines)


def conflict_events(p: "Profile", me: tuple) -> list[tuple[str, str]]:
    """A conflict someone else's change made (--conflict): your haircut at
    16:00 today, and the content workshop Iris moved onto it, a meeting with
    others you accepted. This device last looked two days ago, the haircut
    where it is: the workshop is the change, and its organizer's
    (`overlaps::Notices::look`, conflicts.toml)."""
    c = p.clock
    haircut = event(c, "haircut", t("Haircut", "Coiffeur"), c.today, "16:00", "16:45", location=t("Salon Lumière, Exempleville", "Salon Lumière, Exempleville"))
    workshop = event(c, "fernhill-workshop", t("Fernhill: content workshop", "Fougères : atelier sur les contenus"), c.today, "16:15", "17:00",
                     location=t("Video call, meet.example.com/fernhill", "Visio, meet.example.com/fougeres"), organizer=W.iris, attendees=[me])
    looked = unix(c.at(c.day(-2), "09:00"))
    start, moved = unix(c.at(c.today, "16:00")), unix(c.at(c.today, "16:15"))
    # Found at this device's last look, two days ago, after Iris moved the workshop: due, not said yet.
    key = f"demo-event-haircut@{start}|demo-event-fernhill-workshop@{moved}"
    p.write(p.state / "conflicts.toml", f'since = {looked}\nseen = []\n\n[starts]\n"demo-event-haircut" = {start}\n\n[due]\n"{key}" = {looked}\n')
    return [("personal", haircut), ("work", workshop)]


def whole_days(clock: Clock, uid: str, title: str, first: int, last: int) -> str:
    """Whole days from `first` to `last` days from today, DTEND the day after."""
    lines = ["BEGIN:VEVENT", f"UID:demo-event-{uid}", f"DTSTAMP:{utc(clock.at(clock.day(-14), '09:00'))}",
             f"DTSTART;VALUE=DATE:{clock.day(first).strftime('%Y%m%d')}", f"DTEND;VALUE=DATE:{clock.day(last + 1).strftime('%Y%m%d')}",
             f"SUMMARY:{escape(title)}", "END:VEVENT"]
    return vcalendar(lines)


def ongoing_events(c: Clock) -> list[tuple[str, str]]:
    """Events over several days (--ongoing): one typed with a wrong end date that runs a
    month, an evening past midnight, a trip over three days, and five at once on the
    fourth and fifth days (two of them whole days)."""
    def over(uid, title, first, start, last, end):
        text = event(c, uid, title, c.day(first), start, end)
        # The end on its own day: `event` gives one day to both times.
        return text.replace(f"DTEND:{utc(c.at(c.day(first), end))}", f"DTEND:{utc(c.at(c.day(last), end))}")
    return [
        ("personal", over("studio", t("Studio residency", "Résidence à l’atelier"), 0, "10:00", 28, "10:15")),
        ("personal", over("concert", t("Concert at the docks", "Concert aux docks"), 1, "22:00", 2, "02:00")),
        ("personal", over("coast", t("Trip to the coast", "Voyage sur la côte"), 2, "08:00", 4, "19:00")),
        ("work", over("exhibition", t("Exhibition set-up", "Montage de l’exposition"), 3, "09:00", 13, "18:00")),
        ("personal", over("pottery", t("Pottery course", "Stage de poterie"), 3, "14:00", 7, "12:00")),
        ("personal", whole_days(c, "guests", t("Friends staying", "Des amis à la maison"), 4, 6)),
        ("work", whole_days(c, "holiday", t("Holiday", "Vacances"), 5, 7)),
    ]


def set_aside_ongoing(p: Profile, texts: list[str]):
    """Every pair of the coming three weeks' timed occurrences with an event over
    several days in it, set aside as the warning for two events at once keys them
    (`overlaps::overlaps`: "uid@start|uid@start", the earlier first): those
    warnings would cover the agenda's page."""
    c = p.clock
    found = []
    for text in texts:
        lines = text.split("\r\n")
        # The event's own lines: a repeating one's VTIMEZONE has a DTSTART of its own before them.
        lines = lines[lines.index("BEGIN:VEVENT"):]
        uid = next(l[4:] for l in lines if l.startswith("UID:"))
        start = next((l for l in lines if l.startswith("DTSTART")), "")
        if "VALUE=DATE" in start or not start:
            continue
        value = start.split(":", 1)[1]
        if value.endswith("Z"):
            at = datetime.strptime(value, "%Y%m%dT%H%M%SZ").replace(tzinfo=timezone.utc)
        else:
            at = datetime.strptime(value, "%Y%m%dT%H%M%S").replace(tzinfo=c.zone)
        weeks = 4 if "RRULE:FREQ=WEEKLY" in lines else 1
        for week in range(weeks):
            found.append((int((at + timedelta(days=7 * week)).timestamp()), uid))
    ongoing = {f"demo-event-{uid}" for uid in ("studio", "concert", "coast", "exhibition", "pottery")}
    found.sort()
    keys = sorted(f"{a[1]}@{a[0]}|{b[1]}@{b[0]}" for i, a in enumerate(found) for b in found[i + 1:] if a[1] in ongoing or b[1] in ongoing)
    p.write(p.state / "overlaps-set-aside.toml", "keys = " + toml_list(keys) + "\n")


def write_calendars(p: Profile, mails: list[Mail]):
    c = p.clock
    collections = [
        ("calendars", "personal", t("Personal", "Personnel"), "#7a6f9b", ["VEVENT"]),
        ("calendars", "work", t("Work", "Travail"), "#4c6b5c", ["VEVENT"]),
        ("calendars", "home-tasks", t("Home", "Maison"), "#9a7b4f", ["VTODO"]),
        ("calendars", "work-tasks", t("Work tasks", "Tâches du travail"), "#4c6b5c", ["VTODO"]),
        # Several agendas (4 November 2026): a child's, shared with another parent, and a
        # partner's, shared for when they are busy alone (read only, one word for every title).
        ("calendars", "lea", "Léa", "#b07d3f", ["VEVENT"]),
        ("calendars", "sam", "Sam", "#4f6d8f", ["VEVENT"]),
        # Your availability for Sam (5 November 2026): the calendar of busy blocks Sioul keeps,
        # shared with Sam on the server (Agenda ⚙ ▸ Your availability); its blocks come from the upkeep.
        ("calendars", "busy-sam", t("Noa, busy times", "Noa, heures prises"), "#5b6470", ["VEVENT"]),
        ("contacts", "contacts", "Contacts", None, []),
        # A book a co-worker can write (wave D): shared with Sam to write, its groups off until said.
        ("contacts", "team", t("Team", "Équipe"), None, []),
    ]
    for kind, cid, name, colour, components in collections:
        folder = p.data / kind / DAV / cid
        p.write(folder / "displayname", name)
        if colour:
            p.write(folder / "color", colour)
        read_only = "true" if cid == "sam" else "false"
        state = [f"url = {toml_string(DAV_URL + kind + '/noa/' + cid + '/')}", f"ctag = \"demo-{cid}-1\"", f"read_only = {read_only}",
                 "components = " + toml_list(components)]
        # Address books: yours, as the server lists them with their shares (`oc:invite`).
        if kind == "contacts":
            state += ["owned = true", "writers_known = true"] + (["writers = [\"sam\"]"] if cid == "team" else [])
        p.write(p.state / "dav" / DAV / kind / f"{cid}.toml", "\n".join(state) + "\n")
    # Where the account's calendars live, as a Nextcloud says it (`/remote.php/dav/`): what
    # Agenda ⚙ ▸ Your availability reads the server's kind and name from.
    p.write(p.state / "dav" / DAV / "homes.toml", f'calendars = "{DAV_URL}remote.php/dav/calendars/noa/"\n')

    me_w = (ME, WORK, "ACCEPTED")
    events = [
        ("work", event(c, "fernhill-review", t("Fernhill: homepage review", "Fougères : revue de la page d'accueil"), c.day(0), "10:15", "11:15",
                       location=t("Video call, meet.example.com/fernhill", "Visio, meet.example.com/fougeres"),
                       notes=t("The two layouts, the opening hours under the photo, the children's corner in the menu.",
                               "Les deux mises en page, les horaires sous la photo, le coin des enfants dans le menu."),
                       organizer=W.iris, attendees=[me_w, (W.oskar[0], W.oskar[1], "ACCEPTED")], project="fernhill")),
        ("work", event(c, "planning", t("Weekly planning", "Planning de la semaine"), c.this_week(0), "09:00", "10:00",
                       notes=t("The week's steps, in Sioul's Tasks.", "Les étapes de la semaine, dans les Tâches de Sioul."), weekly=True)),
        ("personal", event(c, "doctor", t("Dr Varga: check-up", "Dr Varga : bilan"), c.weekday_after(1), "09:30", "10:00",
                           location=t("Riverside Health Centre, 5 Rue Imaginaire, Exempleville", "Centre de santé des Berges, 5 rue Imaginaire, Exempleville"),
                           # What to bring, as a list to tick (docs/tasks.md, "Checklists").
                           notes=t("Bring:\n- [ ] The blood test results\n- [ ] Carte Vitale", "À emporter :\n- [ ] Les résultats de la prise de sang\n- [ ] La carte Vitale"),
                           # Its place's point, as a suggested address chosen writes it (the event card's map).
                           extra=["GEO:45.764000;4.835700"])),
        # The bus there, a leg of the check-up from the timetable: it moves with it (part E).
        ("personal", event(c, "doctor-bus", t("Bus C3 to the health centre", "Bus C3 jusqu’au centre de santé"), c.weekday_after(1), "08:50", "09:15",
                           leg=("doctor", "BEFORE", 15, True, "09:30"))),
        ("work", event(c, "accountant", t("Call with Marc (accountant)", "Appel avec Marc (comptable)"), c.weekday_after(2), "11:00", "11:30",
                       location=t("Phone: +33 4 65 71 63 25", "Téléphone : +33 4 65 71 63 25"),
                       notes=t("The 2025 receipts, and the quarterly declaration.", "Les justificatifs 2025 et la déclaration trimestrielle."), project="taxes-2026")),
        # A series that pauses during the school holidays, the public holidays and your vacations: the
        # window's own round leaves its times out there (`series::keep`) when it starts.
        ("personal", event(c, "choir", t("Choir rehearsal", "Répétition de la chorale"), c.this_week(3), "18:45", "20:30",
                           location=t("Two Rivers Voices, community hall", "Chœur des Deux Rivières, salle des fêtes"), weekly=True, project="choir",
                           extra=["X-SIOUL-PAUSE-DURING:public", f"X-SIOUL-PAUSE-DURING:school/{SCHOOL_ID}", f"X-SIOUL-PAUSE-DURING:vacations/{VACATIONS_OWNER}"])
         # It ends with the season, at the end of June.
         .replace("RRULE:FREQ=WEEKLY", f"RRULE:FREQ=WEEKLY;UNTIL={utc(c.at(date(c.today.year + 1, 6, 30), '23:59'))}")),
        # Over Friday's lunch, which Sioul then moves after it: ended by 13:10, so that the
        # meal moved is over at 14:00, when the pictures' afternoon of work begins.
        ("work", event(c, "tom-lunch", t("Lunch with Tom", "Déjeuner avec Tom"), c.this_week(4), "12:00", "13:00", location="Café du Quai")),
        # To be confirmed: its outline dashed on the timeline, its status chosen in its card.
        ("personal", event(c, "climbing", t("Climbing with Jonas", "Escalade avec Jonas"), c.this_week(5), "10:00", "12:00",
                           location=t("Bloc & Boulder gym", "Salle Bloc et Prise"), extra=["STATUS:TENTATIVE"])),
        ("personal", event(c, "lunch-mum", t("Lunch at Mum's", "Déjeuner chez Maman"), c.this_week(6), "12:30", "15:00", location="Exemplebourg")),
        # A meeting you organize, made in Sioul (the event card's step 3): its guests in it, each
        # left to you, moved and changed through the organizer's door; its messages drafted.
        ("personal", event(c, "garden", t("Garden work party", "Chantier au jardin partagé"), c.this_week(5), "15:00", "16:30",
                           location=t("Shared garden, Rue des Exemples", "Jardin partagé, rue des Exemples"), organizer=(ME, HOME),
                           attendees=[(W.jonas[0], W.jonas[1], "ACCEPTED"), (W.tom[0], W.tom[1], "NEEDS-ACTION")], left_to_you=True)),
        ("work", event(c, "fernhill-pages", t("Fernhill: pages kick-off", "Fougères : lancement des pages"), c.weekday_after(8), "10:00", "11:00",
                       location=W.library_name, organizer=W.iris, attendees=[me_w], project="fernhill")),
        ("personal", event(c, "hugo-birthday", t("Hugo's birthday dinner", "Dîner d'anniversaire de Hugo"), c.day(9), "19:30", "22:00", location="Saint-Exemple")),
        # Léa's agenda: a swimming lesson Sam takes, a dentist nobody takes yet (asked under the
        # Agenda's head line); Sam's, busy times alone.
        ("lea", event(c, "lea-swimming", t("Swimming lesson", "Cours de natation"), c.this_week(2), "17:00", "18:00", location=t("Riverside pool", "Piscine des Berges"),
                      extra=["X-SIOUL-CONCEPT;VALUE=URI:tag:aurelienpierre.com,2026:sioul/child-kind/activity",
                             f"X-SIOUL-TAKEN-BY;CN=Sam;PARTSTAT=ACCEPTED;SINCE={utc(c.at(c.day(-3), '18:15'))}:mailto:sam@example.org"])),
        ("lea", event(c, "lea-dentist", t("Dentist", "Dentiste"), c.weekday_after(3), "10:00", "10:30", location=t("2 Rue Imaginaire, Exempleville", "2 rue Imaginaire, Exempleville"),
                      extra=["X-SIOUL-CONCEPT;VALUE=URI:tag:aurelienpierre.com,2026:sioul/child-kind/dentist"])),
        ("sam", event(c, "sam-busy-1", "Busy", c.this_week(1), "09:00", "12:00")),
        ("sam", event(c, "sam-busy-2", "Busy", c.this_week(3), "14:00", "18:00")),
    ]
    if ONGOING:
        events += ongoing_events(c)
    if CONFLICT:
        events += conflict_events(p, me_w)
    if ONGOING == "quiet":
        # One-off events alone: a repeating one's times hang on a zone named for the demo's
        # offset, which the warnings' keys could not name for sure.
        events = [(calendar, text) for calendar, text in events if "RRULE:" not in text]
    for calendar, text in events:
        uid = text.split("UID:")[1].split("\r\n")[0]
        p.write(p.data / "calendars" / DAV / calendar / f"{uid}.ics", text)
    write_subscribed(p)
    # Léa's dentist came in since this device's first look: asked once, under the Agenda's head line (part 3).
    p.write(p.state / "holder-questions.toml", 'looked = true\nseen = ["demo-event-lea-dentist", "demo-event-lea-swimming"]\nask = ["demo-event-lea-dentist"]\n')
    if ONGOING == "quiet":
        set_aside_ongoing(p, [text for _, text in events])

    by_key = {m.key: m for m in mails}
    write_tasks(p, by_key)


# Calendars by their address (18 November 2026, docs/client.md): the official French files' addresses
# (Licence Ouverte), never fetched here (SIOUL_DEMO=1, and the sandbox has no network).
SCHOOL_ID = "fr-school-zone-a"
SCHOOL_URL = "https://fr.ftp.opendatasoft.com/openscol/fr-en-calendrier-scolaire/Zone-A.ics"
PUBLIC_ID = "fr-public-metropole"
PUBLIC_URL = "https://etalab.github.io/jours-feries-france-data/ics/jours_feries_metropole.ics"
# The opaque id of the demo's settings, whose vacations a series names (`config::VacationsMark::owner`).
VACATIONS_OWNER = "demo-owner-noa"


def fnv64_hex(text: str) -> str:
    """`vdir::content_hash`: FNV-1a on 64 bits, as 16 hex digits."""
    h = 0xCBF29CE484222325
    for byte in text.encode():
        h = ((h ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


# This computer's id in the sharing (sioul-sync's `share::Here::id`), fixed so that the
# configuration can name it (`[device."<id>"]`), and the name given it in Settings ▸ Devices.
DEVICE_ID = "5d3e9a41-7c2b-4f18-9e06-b1a4c8d27f53"
DEVICE_NAME = ("Study laptop", "Portable du bureau")


def write_here(p: "Profile", phone_messages: bool):
    """This computer in the sharing, not sharing (share/here.toml): its fixed id, and its
    machine as Sioul reads it (sioul-sync's `share::machine`, a hash of /etc/machine-id),
    so that Sioul keeps that id rather than taking a new one; with --phone-messages, the
    part "Messages from your phone" switched on here."""
    machine = ""
    for path in ("/etc/machine-id", "/var/lib/dbus/machine-id"):
        try:
            said = Path(path).read_text(encoding="utf-8").strip()
        except OSError:
            continue
        machine = fnv64_hex(said) if said else ""
        break
    text = f'id = "{DEVICE_ID}"\nmachine = "{machine}"\n'
    if phone_messages:
        text += '\n[parts]\n"phone-messages" = true\n'
    p.write(p.state / "share" / "here.toml", text)


def write_view_flags(p: "Profile"):
    """How the window was left (tasks-view.toml, `work::WorkState::flags`): the Porch's two
    cards of the first days answered "Leave as is", "Join your other devices"
    (`porch-join-left`) and the topics Sioul started (`topics-day-one-left`)."""
    p.write(p.state / "tasks-view.toml", '[flags]\n"porch-join-left" = true\n"topics-day-one-left" = true\n')


def write_subscribed(p: "Profile"):
    """Each subscribed calendar's copy on this device as a round leaves it (`subscribed::take`,
    `vdir::replace_subscribed`), read two hours ago: its files, its sync state (read only), what
    this device read of it (`state/subscribed/<id>.toml`). The school holidays begin after class
    in ten days; the public holidays are Christmas and New Year's Day to come."""
    c = p.clock
    xmas = date(c.today.year, 12, 25) if date(c.today.year, 12, 25) >= c.today else date(c.today.year + 1, 12, 25)
    new_year = date(xmas.year + 1, 1, 1)
    calendars = [
        (SCHOOL_ID, SCHOOL_URL, "Calendrier scolaire - Zone A", [(c.day(10), c.day(26), "Vacances de Noël")]),
        (PUBLIC_ID, PUBLIC_URL, "Jours fériés Métropole", [(xmas, xmas + timedelta(days=1), "Jour de Noël"), (new_year, new_year + timedelta(days=1), "1er janvier")]),
    ]
    read = unix(c.ago(hours=2))
    for cid, url, name, holidays in calendars:
        folder = p.data / "calendars" / "subscribed" / cid
        p.write(folder / "displayname", name)
        for n, (first, after, summary) in enumerate(holidays):
            uid = f"demo-{cid}-{n}@subscribed.sioul"
            p.write(folder / f"{fnv64_hex(uid)}.ics", vcalendar(["BEGIN:VEVENT", f"UID:{uid}", f"DTSTAMP:{utc(c.at(c.day(-30), '00:00'))}",
                                                                 f"DTSTART;VALUE=DATE:{ics_date(first)}", f"DTEND;VALUE=DATE:{ics_date(after)}",
                                                                 f"SUMMARY:{escape(summary)}", "TRANSP:TRANSPARENT", "END:VEVENT"]))
        p.write(p.state / "dav" / "subscribed" / "calendars" / f"{cid}.toml", 'read_only = true\ncomponents = ["VEVENT"]\nowned = false\n')
        p.write(p.state / "subscribed" / f"{cid}.toml", f"""address = "{fnv64_hex(url)}"
tried = {read}
checked = {read}
changed = {unix(c.ago(hours=24 * 3))}
hash = "demo"
name = {toml_string(name)}
events = {len(holidays)}
""")


# A task's tie to the appointment it prepares (`pairs::APPOINTMENT`).
APPOINTMENT_REL = "tag:aurelienpierre.com,2026:sioul/rel/appointment"


def task(clock: Clock, uid: str, title: str, *, status="NEEDS-ACTION", start=None, due=None, estimate=0, kind="", categories=(),
         project=None, parent=None, waits=(), notes="", links=(), contacts=(), office=None, completed=None, priority=0, created=None, energy="",
         order=None) -> str:
    made = created or clock.at(clock.day(-12), "09:00")
    lines = ["BEGIN:VTODO", f"UID:demo-task-{uid}", f"DTSTAMP:{utc(made)}", f"CREATED:{utc(made)}", f"SUMMARY:{escape(title)}", f"STATUS:{status}"]
    if notes:
        lines.append(f"DESCRIPTION:{escape(notes)}")
    if start:
        lines.append(f"DTSTART;VALUE=DATE:{ics_date(start)}")
    if due:
        lines.append(f"DUE;VALUE=DATE:{ics_date(due)}")
    if estimate:
        hours, minutes = divmod(estimate, 60)
        lines.append("ESTIMATED-DURATION:PT" + (f"{hours}H" if hours else "") + (f"{minutes}M" if minutes or not hours else ""))
    if priority:
        lines.append(f"PRIORITY:{priority}")
    if categories:
        lines.append("CATEGORIES:" + ",".join(escape(c) for c in categories))
    if kind:
        lines.append(f"CONCEPT:{KIND}{kind}")
    if office is not None:
        lines.append(f"CONCEPT:{OFFICE}")
        if office:
            lines.append(f"X-SIOUL-OFFICE-HOURS:{escape(office)}")
    if energy:
        lines.append(f"X-SIOUL-ENERGY:{energy.upper()}")
    if project:
        lines.append(f"REFID:{project}")
    if parent:
        lines.append(f"RELATED-TO;RELTYPE=PARENT:demo-task-{parent}")
    # Its place among its bigger task's steps, as Sioul writes it (docs/tasks.md, "Steps in order").
    if order is not None:
        lines.append(f"X-APPLE-SORT-ORDER:{order}")
    for other in waits:
        lines.append(f"RELATED-TO;RELTYPE=DEPENDS-ON:demo-task-{other}")
    for rel, uri in links:
        # A relation that is a URI (Sioul's tag: names) is quoted, as RFC 5545 §3.2 asks of a
        # parameter holding ':' ';' ','; unquoted, it read as LINKREL=tag, the tie lost.
        quoted = f'"{rel}"' if any(c in rel for c in ':;,') else rel
        lines.append(f"LINK;LINKREL={quoted};VALUE=URI:{uri}")
    names = contacts_by_key()
    for key in contacts:
        lines.append(f'CONTACT;ALTREP="sioul:contact/demo-contact-{key}":{escape(names[key])}')
    if completed:
        lines += [f"COMPLETED:{utc(completed)}", "PERCENT-COMPLETE:100"]
    lines.append("END:VTODO")
    return vcalendar(lines)


def contacts_by_key() -> dict:
    return {key: c["name"] for key, c in contacts().items()}


def note_uri(path: str) -> str:
    """A note's address, as Sioul writes it: spaces and a few signs percent-encoded, "/" kept."""
    out = ""
    for ch in path:
        out += "".join(f"%{b:02X}" for b in ch.encode()) if ch in ' "#%<>?[]\\^`{|}' else ch
    return "sioul:note/" + out


def mid(m: "Mail") -> str:
    return "mid:" + m.message_id.strip("<>")


def write_tasks(p: Profile, mail: dict):
    c = p.clock
    project_note = note_uri(W.project_note)
    work, admin = t("work", "travail"), t("admin", "démarches")
    tasks = [
        # Work.
        ("work-tasks", task(c, "mockup", t("Fernhill: homepage mock-up", "Fougères : maquette de la page d'accueil"), due=c.weekday_after(4), kind="make",
                            categories=[work], project="fernhill", links=[("describedby", project_note)], contacts=["iris"],
                            notes=t("Two layouts; the calm one first. Opening hours under the photo.",
                                    "Deux mises en page ; la calme d'abord. Les horaires sous la photo."))),
        ("work-tasks", task(c, "photos", t("Gather the library's photos", "Rassembler les photos de la médiathèque"), status="COMPLETED", estimate=30, kind="online",
                            categories=[work], project="fernhill", parent="mockup", completed=c.at(c.weekday_before(-2), "17:10"), links=[("via", mid(mail["photos"]))], order=1000)),
        ("work-tasks", task(c, "sketch", t("Sketch two layouts for the homepage", "Esquisser deux mises en page pour l'accueil"), status="IN-PROCESS", start=c.day(0),
                            estimate=240, kind="make", categories=[work], project="fernhill", parent="mockup", links=[("describedby", project_note)], order=2000,
                            # Notes in Markdown, drawn in the details: a list of boxes, a link of the web.
                            notes=t("Two layouts, **the calm one first**.\n\n- [x] Opening hours under the photo\n- [ ] The map: https://example.org/fernhill-map",
                                    "Deux mises en page, **la calme d\u2019abord**.\n\n- [x] Les horaires sous la photo\n- [ ] Le plan\u202f: https://example.org/fernhill-map"))),
        ("work-tasks", task(c, "send-mockup", t("Send the mock-up to Iris", "Envoyer la maquette à Iris"), estimate=30, kind="write", categories=[work], project="fernhill",
                            parent="mockup", waits=["sketch"], contacts=["iris"], order=3000)),
        ("work-tasks", task(c, "hours-page", t("Fernhill: opening hours page", "Fougères : page des horaires"), estimate=90, kind="make", categories=[work],
                            project="fernhill", waits=["mockup"], due=c.weekday_after(11), links=[("via", mid(mail["hours"]))])),
        ("work-tasks", task(c, "invoice", t("Invoice Fernhill for the mock-up stage", "Facturer la médiathèque pour l'étape maquette"), estimate=15, kind="online",
                            categories=[work], project="fernhill", waits=["send-mockup"], due=c.weekday_after(6))),
        ("work-tasks", task(c, "quote", t("Write a quote for the Greenfield Cooperative", "Rédiger un devis pour la Coopérative des Champs Verts"), estimate=60,
                            kind="write", categories=[work], due=c.weekday_after(3), links=[("via", mid(mail["hana"]))], created=c.ago(hours=2))),
        ("work-tasks", task(c, "fair", t("Craft fair: answer Tom about the shared stand", "Salon des créateurs : répondre à Tom pour le stand"), estimate=15,
                            kind="write", categories=[work], due=c.weekday_after(4), contacts=["tom"], links=[("via", mid(mail["fair"]))])),
        ("work-tasks", task(c, "portfolio", t("Portfolio: add the poster series", "Portfolio : ajouter la série d'affiches"), estimate=90, kind="make",
                            categories=[work, "someday"])),
        ("work-tasks", task(c, "oskar", t("Thank Oskar for the photos", "Remercier Oscar pour les photos"), status="COMPLETED", estimate=5, kind="write",
                            categories=[work], project="fernhill", completed=c.at(c.day(0), "09:20"), contacts=["oskar"])),
        # Admin.
        ("home-tasks", task(c, "health-call", t("Call the health cover office about the refund", "Appeler la caisse santé pour le remboursement"), estimate=15,
                            kind="call", categories=[admin, t("health", "santé")], office="", contacts=["healthcover"],
                            notes=t("The September consultation: only €18.50 came back.", "La consultation de septembre : seulement 18,50 € remboursés."))),
        ("home-tasks", task(c, "meter", t("Send the meter reading to Brightwatt", "Envoyer le relevé de compteur à Clairwatt"), estimate=10, kind="online",
                            categories=[admin], due=c.day(12), links=[("via", mid(mail["energy"]))])),
        ("home-tasks", task(c, "passport", t("Passport: book an appointment at the town hall", "Passeport : prendre rendez-vous à la mairie"), estimate=15,
                            kind="online", categories=[admin], start=c.day(0), due=c.day(30), links=[("related", "sioul:paper/passport")])),
        ("home-tasks", task(c, "receipts", t("Gather the 2025 receipts", "Rassembler les justificatifs 2025"), estimate=45, kind="make", categories=[admin],
                            project="taxes-2026", links=[("describedby", note_uri(W.tax_note))])),
        ("home-tasks", task(c, "send-receipts", t("Send the receipts to Marc", "Envoyer les justificatifs à Marc"), estimate=10, kind="write", categories=[admin],
                            project="taxes-2026", waits=["receipts"], due=c.day(24), contacts=["marc"], links=[("via", mid(mail["marc"]))])),
        ("home-tasks", task(c, "tax-check", t("Read the 2026 tax notice", "Lire l'avis d'impôt 2026"), estimate=20, kind="read", categories=[admin],
                            project="taxes-2026", due=c.day(20), links=[("via", mid(mail["tax"]))])),
        ("home-tasks", task(c, "bike", t("Fix the bike's back light", "Réparer le feu arrière du vélo"), estimate=20, kind="make", categories=[admin])),
        # Going to the doctor: what prepares Dr Varga's check-up (composed tasks, part F: its
        # steps laid back from leaving, what to bring ticked on the appointment's card).
        ("home-tasks", task(c, "doctor-prep", t("Going to the doctor", "Aller chez le médecin"), estimate=20, kind="out", categories=[admin],
                            links=[(APPOINTMENT_REL, "sioul:event/demo-event-doctor")],
                            notes=t("Bring:\n- [ ] Health card\n- [ ] Last blood test results", "À apporter :\n- [ ] Carte Vitale\n- [ ] Dernière prise de sang"))),
        ("home-tasks", task(c, "doctor-questions", t("Write down the questions for Dr Varga", "Noter les questions pour le Dr Varga"), estimate=10, kind="write",
                            categories=[admin], parent="doctor-prep", order=1)),
        ("home-tasks", task(c, "doctor-bus", t("Check the bus times", "Vérifier les horaires du bus"), estimate=5, kind="online",
                            categories=[admin], parent="doctor-prep", order=2)),
        ("home-tasks", task(c, "bus-pass", t("Renew the bus pass", "Renouveler l'abonnement de bus"), status="COMPLETED", estimate=10, kind="online",
                            categories=[admin], completed=c.at(c.day(-3), "18:30"))),
        # Leisure.
        ("home-tasks", task(c, "alto", t("Learn the alto part of the Ave verum", "Apprendre la partie d'alto de l'Ave verum"), estimate=30, kind="make",
                            categories=[t("leisure", "loisirs"), "joy"], project="choir", links=[("via", mid(mail["choir"]))])),
        ("home-tasks", task(c, "gift", t("Find a birthday present for Hugo", "Trouver un cadeau d'anniversaire pour Hugo"), estimate=30, kind="out",
                            categories=[t("family", "famille")], due=c.day(8), contacts=["hugo"])),
        ("home-tasks", task(c, "gym", t("Book the climbing gym for Saturday", "Réserver la salle d'escalade pour samedi"), estimate=5, kind="online",
                            categories=[t("leisure", "loisirs")], due=c.this_week(4), contacts=["jonas"])),
        ("home-tasks", task(c, "score", t("Print the Ave verum score", "Imprimer la partition de l'Ave verum"), status="COMPLETED", estimate=10, kind="make",
                            categories=[t("leisure", "loisirs")], project="choir", completed=c.at(c.day(-2), "20:40"))),
    ]
    for calendar, text in tasks:
        uid = text.split("UID:")[1].split("\r\n")[0]
        p.write(p.data / "calendars" / DAV / calendar / f"{uid}.ics", text)


def write_contacts(p: Profile):
    people = contacts()
    for key, c in people.items():
        p.write(p.data / "contacts" / DAV / "contacts" / f"demo-contact-{key}.vcf", vcard(key, c))
    # The co-workers' book (wave D): titles at the start of names (the title's move), a household.
    team = {
        "clara": dict(name="Mme Clara Exemple", first="Clara", last="Exemple", email=[("work", "clara.exemple@example.org")], phone=[("work", "+33 4 65 71 30 01")], cats=["clients"]),
        "paul": dict(name="Dr. Paul Exemple", first="Paul", last="Exemple", email=[("work", "paul.exemple@example.org")], phone=[("work", "+33 4 65 71 30 02")]),
        "dupont": dict(name=t("Mr and Mrs Dupont", "M. et Mme Dupont"), email=[("home", "dupont@example.org")], phone=[("home", "+33 4 65 71 30 03")]),
        "lou": dict(name="Me Lou Exemple", first="Lou", last="Exemple", email=[("work", "lou.exemple@example.org")]),
    }
    for key, c in team.items():
        p.write(p.data / "contacts" / DAV / "team" / f"demo-team-{key}.vcf", vcard(f"team-{key}", c))
    # A small file of invented people to import (the import's pictures): one already here, two at one number.
    p.write(p.root / "cache" / "demo-import" / "clients.csv", t(
        "Title;First name;Last name;Phone;E-mail;Groups\n"
        "Mrs;Ada;Exemple;04 65 71 40 01;ada.exemple@example.org;Clients\n"
        "Mr;Ben;Exemple;04 65 71 40 01;ben.exemple@example.org;Clients\n"
        f"Ms;{W.iris[0].split()[0]};{W.iris[0].split()[1]};+33 4 65 71 20 14;{W.iris[1]};\n"
        "Dr;Nina;Exemple;04 65 71 40 02;nina.exemple@example.org;family\n",
        "Civilité;Prénom;Nom;Téléphone;E-mail;Groupes\n"
        "Mme;Ada;Exemple;04 65 71 40 01;ada.exemple@example.org;Clients\n"
        "M.;Ben;Exemple;04 65 71 40 01;ben.exemple@example.org;Clients\n"
        f"Mme;{W.iris[0].split()[0]};{W.iris[0].split()[1]};+33 4 65 71 20 14;{W.iris[1]};\n"
        "Dr;Nina;Exemple;04 65 71 40 02;nina.exemple@example.org;famille\n"))
    places = ["[found]"]
    for c in people.values():
        if c.get("adr"):
            lat, lon = c["place"]
            places.append(f"{toml_string(address_key(c))} = {{ lat = {lat}, lon = {lon} }}")
    p.write(p.cache / "places.toml", "\n".join(dict.fromkeys(places)) + "\n")


# --- The folder of notes: projects, notes, budgets, the bank, papers ------------

def write_notes(p: Profile, mails: list[Mail]):
    c = p.clock
    by_key = {m.key: m for m in mails}
    n = p.notes
    stamp = lambda days, hhmm: c.at(c.day(days), hhmm)
    library_page = W.project_note.split("/")[-1][:-3]
    meeting_page = W.meeting_note.split("/")[-1][:-3]
    sketch_file = W.sketch.split("/")[-1]
    tax_day = long_date(c.weekday_before(-10))
    notes = {
        W.project_note: (stamp(0, "09:40"), t(f"""---
tags: [client, website]
aliases: [Fernhill]
created: {c.day(-52).isoformat()}
---
# Fernhill Library: the new website

For [[Iris Calloway]] and Oskar. Three stages, invoiced at the end of each: mock-up, pages, launch. €55 an hour.

## Where it stands
- Mock-up: two layouts sketched, the calm one with the reading room's photo preferred.
- Opening hours come from the library's booking calendar ([[{meeting_page}]]).

## To do
- [x] Gather the library's photos
- [ ] Opening hours right under the photo
- [ ] A menu entry for the children's corner
- [ ] Check the contrast of the footer

![[{sketch_file}]]

The agreement: [the signed quote]({mid(by_key['agreement'])}). #client
""", f"""---
tags: [client, site-web]
aliases: [Fougères]
created: {c.day(-52).isoformat()}
---
# Médiathèque des Fougères : le nouveau site

Pour [[Iris Calvet]] et Oscar. Trois étapes, facturées à la fin de chacune : maquette, pages, mise en ligne. 55 € de l'heure.

## Où on en est
- Maquette : deux mises en page esquissées ; la calme, avec la photo de la salle de lecture, a la préférence.
- Les horaires viennent du calendrier de réservation de la médiathèque ([[{meeting_page}]]).

## À faire
- [x] Rassembler les photos de la médiathèque
- [ ] Les horaires juste sous la photo
- [ ] Une entrée de menu pour le coin des enfants
- [ ] Vérifier le contraste du pied de page

![[{sketch_file}]]

L'accord : [le devis signé]({mid(by_key['agreement'])}). #client
""")),
        W.meeting_note: (stamp(-6, "11:30"), t(f"""# Fernhill: first meeting

With Iris and Oskar, at the library.

- They want a site that reads well on a phone: most visitors look for the opening hours.
- The children's corner is the library's pride.
- Oskar can give a calendar address for the hours.
- Next: the mock-up, by the end of next week.

Back to [[{library_page}]].
""", f"""# Fougères : première réunion

Avec Iris et Oscar, à la médiathèque.

- Ils veulent un site qui se lise bien sur un téléphone : la plupart des visiteurs cherchent les horaires.
- Le coin des enfants est la fierté de la médiathèque.
- Oscar peut fournir l'adresse d'un calendrier pour les horaires.
- Ensuite : la maquette, d'ici la fin de la semaine prochaine.

Retour à [[{library_page}]].
""")),
        W.sketch: (stamp(-1, "16:00"), sketch_png()),
        W.tax_note: (stamp(-9, "18:00"), t(f"""# Income tax 2026 (2025 income)

- The notice came on {tax_day}: [the message]({mid(by_key['tax'])}).
- [[Marc Duval]] wants the 2025 receipts before the end of October.
- Professional income declared by Marc; nothing else to add this year.

## Receipts
- [ ] Bank statements, January to December
- [ ] Software and fonts
- [x] Hosting invoices

#taxes
""", f"""# Impôt sur le revenu 2026 (revenus 2025)

- L'avis est arrivé le {tax_day} : [le message]({mid(by_key['tax'])}).
- [[Marc Duval]] veut les justificatifs 2025 avant la fin octobre.
- Revenus professionnels déclarés par Marc ; rien d'autre à ajouter cette année.

## Justificatifs
- [ ] Relevés bancaires, de janvier à décembre
- [ ] Logiciels et polices
- [x] Factures d'hébergement

#impôts
""")),
        t("Admin/Health cover.md", "Administratif/Complémentaire santé.md"): (stamp(-8, "15:00"), t("""# Health cover

Refund for the consultation of 22 September: €18.50, where €25 was expected. To ask them, by phone (mornings are quieter).

Office hours: Monday to Friday, 9:00–12:00 and 14:00–16:30. #health
""", """# Complémentaire santé

Remboursement de la consultation du 22 septembre : 18,50 €, au lieu des 25 € attendus. À leur demander par téléphone (le matin, c'est plus calme).

Horaires : du lundi au vendredi, 9 h – 12 h et 14 h – 16 h 30. #santé
""")),
        t("Admin/Flat lease.md", "Administratif/Bail de l'appartement.md"): (stamp(-30, "10:00"), t("""# The flat's lease

Signed on 1 March 2024 with Hillside Lets, three years, renewed by itself.
Notice: one month (furnished flat).

The boiler is checked every year in November: the agency calls. #home
""", """# Le bail de l'appartement

Signé le 1er mars 2024 avec l'Agence des Coteaux, pour trois ans, renouvelé de lui-même.
Préavis : un mois (meublé).

La chaudière est révisée chaque année en novembre : l'agence appelle. #maison
""")),
        t("Home/Lentil soup.md", "Maison/Soupe de lentilles.md"): (stamp(-5, "19:10"), t("""# Lentil soup

- 250 g green lentils, rinsed
- 1 onion, 2 carrots, 1 celery stick, diced
- 1 tsp cumin, 1 bay leaf
- 1.2 l water or stock

Soften the vegetables, add the rest, 35 minutes. Lemon at the end. #recipes
""", """# Soupe de lentilles

- 250 g de lentilles vertes, rincées
- 1 oignon, 2 carottes, 1 branche de céleri, en dés
- 1 c. à café de cumin, 1 feuille de laurier
- 1,2 l d'eau ou de bouillon

Faire revenir les légumes, ajouter le reste, 35 minutes. Un trait de citron à la fin. #recettes
""")),
        t("Home/Reading list.md", "Maison/Liste de lecture.md"): (stamp(-11, "21:00"), t("""# Reading list

- [x] The Overstory
- [ ] A Psalm for the Wild-Built
- [ ] The Hidden Life of Trees

#reading
""", """# Liste de lecture

- [x] L'Arbre-monde
- [ ] Un psaume pour les recyclés sauvages
- [ ] La Vie secrète des arbres

#lecture
""")),
        W.choir_note: (stamp(-2, "19:00"), t("""# Winter concert

Saturday 12 December, 20:00, at the community hall.

Programme: Ave verum (Mozart), two old carols, Rutter's Gaelic blessing.
- [ ] Alto part of the Ave verum, second page
- [ ] Black clothes, a coloured scarf

[[Priya Nair]] directs. #choir
""", """# Concert d'hiver

Samedi 12 décembre, 20 h, à la salle des fêtes.

Programme : Ave verum (Mozart), deux vieux noëls, la bénédiction gaélique de Rutter.
- [ ] Partie d'alto de l'Ave verum, deuxième page
- [ ] Vêtements noirs, une écharpe de couleur

[[Priya Nair]] dirige. #chorale
""")),
        t("Ideas/Poster series.md", "Idées/Série d'affiches.md"): (stamp(-9, "10:00"), t(f"""---
created: {c.day(-420).isoformat()}
---
# Poster series: six bridges

One colour each, the same horizon line. The blue one first, says Tom.

Next: a page in the portfolio, then prints for the craft fair. #posters
""", f"""---
created: {c.day(-420).isoformat()}
---
# Série d'affiches : six ponts

Une couleur chacune, la même ligne d'horizon. La bleue d'abord, dit Tom.

Ensuite : une page dans le portfolio, puis des tirages pour le salon des créateurs. #affiches
""")),
        t("Ideas/Craft fair.md", "Idées/Salon des créateurs.md"): (stamp(-1, "18:30"), t(f"""# December craft fair

A shared stand with [[{W.tom[0]}]] again? Last year: posters on the left, his prints on the right.

- Prints: 30 of each bridge
- A small table, two chairs
#posters
""", f"""# Salon des créateurs de décembre

Un stand partagé avec [[{W.tom[0]}]] à nouveau ? L'an dernier : les affiches à gauche, ses gravures à droite.

- Tirages : 30 de chaque pont
- Une petite table, deux chaises
#affiches
""")),
        # Several headings for the outline, and a word found only in the text (invented).
        t("Ideas/Garden plan.md", "Idées/Plan du jardin.md"): (stamp(-3, "17:20"), t(f"""---
created: {c.day(-200).isoformat()}
tags: [garden]
---
# Garden plan

The shared plot behind the community hall, row 4.

## Beds

### Herbs
Thyme, chives and a little sage by the path.

### Vegetables
Broad beans in November; courgettes once the frosts are over.

## Watering
The rain butt fills fast in spring. Mornings, never at noon.

## The hedge
Ask Priya for cuttings of the brambleworth hedge along the fence: it keeps the wind off the beans.

## Tools to borrow
- [ ] A long-handled hoe
- [ ] The wheelbarrow, from Tom
""", f"""---
created: {c.day(-200).isoformat()}
tags: [jardin]
---
# Plan du jardin

La parcelle partagée derrière la salle des fêtes, rangée 4.

## Les planches

### Aromatiques
Thym, ciboulette et un peu de sauge le long de l’allée.

### Légumes
Des fèves en novembre ; des courgettes une fois les gelées passées.

## L’arrosage
Le récupérateur se remplit vite au printemps. Le matin, jamais à midi.

## La haie
Demander à Priya des boutures de la haie de ronceverte le long de la clôture : elle garde les fèves du vent.

## Outils à emprunter
- [ ] Une binette à long manche
- [ ] La brouette, chez Tom
""")),
        t("Journal/This week.md", "Journal/Cette semaine.md"): (stamp(0, "08:50"), t("""# This week

- Monday: the mock-up, slowly. The review at 10:15.
- Tuesday: the doctor at 9:30.
- Thursday: choir.
- Saturday: climbing with Jonas, if the weather holds.

One thing at a time.
""", """# Cette semaine

- Lundi : la maquette, tranquillement. La revue à 10 h 15.
- Mardi : le médecin à 9 h 30.
- Jeudi : chorale.
- Samedi : escalade avec Jonas, si le temps le permet.

Une chose à la fois.
""")),
        f"{W.iris[0]}.md": (stamp(-6, "12:00"), t(f"""# Iris Calloway

Head librarian at Fernhill. Prefers calls in the morning, and short messages.

See [[{library_page}]].
""", f"""# Iris Calvet

Directrice de la Médiathèque des Fougères. Préfère les appels le matin, et les messages courts.

Voir [[{library_page}]].
""")),
        "Marc Duval.md": (stamp(-20, "12:00"), t("""# Marc Duval

Accountant, Exemple-sur-Rive. The quarterly declaration, and the yearly one in spring.
""", """# Marc Duval

Expert-comptable, Exemple-sur-Rive. La déclaration trimestrielle, et l'annuelle au printemps.
""")),
        "Priya Nair.md": (stamp(-40, "12:00"), t("""# Priya Nair

Directs Two Rivers Voices. Rehearsals on Thursdays at 18:45.
""", """# Priya Nair

Dirige le Chœur des Deux Rivières. Répétitions le jeudi à 18 h 45.
""")),
        f"{W.tom[0]}.md": (stamp(-40, "12:00"), t("""# Tom Achebe

Illustrator, Inkwell Studio. Lunch most Fridays. See [[Craft fair]].
""", """# Tom Achard

Illustrateur, Atelier L'Encrier. Déjeuner presque tous les vendredis. Voir [[Salon des créateurs]].
""")),
    }
    for path, (moment, content) in notes.items():
        p.write(n / path, content, moment)
    # Two audio memos (a stand-in for an Ogg file: listed and tied, not played), for Notes' Type.
    for name, moment in ((t("memos/Call with the library.ogg", "memos/Appel à la médiathèque.ogg"), stamp(-1, "11:05")),
                         (t("memos/Choir warm-up.ogg", "memos/Échauffement de la chorale.ogg"), stamp(-16, "18:40"))):
        p.write(n / name, b"OggS\x00\x02" + bytes(58), moment)

    # Supplies (docs/supplies.md): products and their items, invented; the cat food's two items
    # expire on different days, the stamps and envelopes kept since before items (one opening item).
    supply_day = lambda days: c.day(days).isoformat()
    p.write(n / "sioul-supplies.toml", f"""# Supplies (docs/supplies.md), invented.
version = 2

# When the list moved to items: what the stamps and envelopes held then is their opening item.
[opening]
stamps = {int(unix(stamp(-1, "08:00")))}
envelopes = {int(unix(stamp(-1, "08:00")))}

[[supply]]
id = "cat-food"
name = {toml_string(t("Cat food, chicken", "Pâtée pour chat, poulet"))}
category = {toml_string(t("Home", "Maison"))}
ean = "9520123456788"
packaging = {toml_string(t("12 pouches of 85 g", "12 sachets de 85 g"))}
low_at = 6
bought_by = 12
buy = "0.62"
buy_vat = "0.65"

[[supply.item]]
id = "demo-cat-food-a"
in = "{supply_day(-94)}"
expiry = "{supply_day(57)}"
batch = "L0912"

[[supply.item]]
id = "demo-cat-food-b"
in = "{supply_day(-2)}"
expiry = "{supply_day(207)}"
batch = "L1203"
order = "CMD-20418"

[[supply]]
id = "stamps"
name = {toml_string(t("Stamps", "Timbres"))}
category = {toml_string(t("Post", "Poste"))}
area = "work"
low_at = 10
bought_by = 50
buy = "1.39"

[[supply]]
id = "envelopes"
name = {toml_string(t("Envelopes C5", "Enveloppes C5"))}
category = {toml_string(t("Post", "Poste"))}
area = "work"
packaging = {toml_string(t("Box of 100", "Boîte de 100"))}
low_at = 20
""", stamp(-1, "08:00"))
    p.write(n / "sioul-supplies-moves" / "demo-desk.toml", f"""[[move]]
id = "demo-in-a"
at = {int(unix(stamp(-94, "10:00")))}
supply = "cat-food"
kind = "received"
quantity = 12
item = "demo-cat-food-a"

[[move]]
id = "demo-used-a"
at = {int(unix(stamp(-10, "19:00")))}
supply = "cat-food"
kind = "used"
quantity = 9

[[move]]
id = "demo-in-b"
at = {int(unix(stamp(-2, "11:00")))}
supply = "cat-food"
kind = "received"
quantity = 12
item = "demo-cat-food-b"

[[move]]
id = "demo-stamps"
at = {int(unix(stamp(-30, "09:00")))}
supply = "stamps"
kind = "count"
quantity = 22

[[move]]
id = "demo-envelopes"
at = {int(unix(stamp(-30, "09:05")))}
supply = "envelopes"
kind = "count"
quantity = 64
""", stamp(-2, "11:00"))

    # Projects.
    p.write(n / "sioul-projects.toml", f"""# Projects (docs/notes-folder.md, docs/projects.md).

[[project]]
id = "fernhill"
title = {toml_string(W.project_title)}
kind = "project"
client = {toml_string(W.library_name)}
rate = 55.0
budget = "work"
status = "open"
files = {toml_list([W.project_note, W.meeting_note])}
[[project.route]]
from_domains = ["{W.library}"]
[[project.route]]
from_addresses = ["notifications@forge.example.com"]
subject_contains = ["{W.repository}"]

[[project]]
id = "taxes-2026"
title = {toml_string(t("Income tax 2026", "Impôt sur le revenu 2026"))}
status = "waiting"
files = {toml_list([W.tax_note])}
[[project.route]]
from_domains = ["{W.tax}"]
[[project.route]]
from_domains = ["{W.accounts}"]
subject_contains = [{toml_string(t("statement", "relevé"))}]
makes = "check"
[[project.model]]
id = "check"
name = {toml_string(t("Check the statement", "Vérifier le relevé"))}
prefix = {toml_string(t("Check:", "Vérifier :"))}
business_days = 3
estimate = 15

[[project]]
id = "choir"
title = {toml_string(t("Winter concert", "Concert d'hiver"))}
area = "personal"
status = "open"
files = {toml_list([W.choir_note])}
[[project.route]]
from_domains = ["{W.choir}"]
""")

    # The library's client profile (docs/projects.md, "Client profiles"): tied to
    # its head librarian's card, a business billed with its made-up SIREN.
    p.write(n / "sioul-clients.toml", f"""# Client profiles (docs/notes-folder.md, docs/projects.md).

[[client]]
id = "fernhill"
contact = "sioul:contact/demo-contact-iris"
kind = "business"
name = {toml_string(W.library_name)}
address = {{ lines = [{toml_string(street("2 Rue de l'Exemple"))}], postcode = "99006", city = "Exempleville", country = "FR" }}
ids = [{{ kind = "siren", value = "904 123 452", printed = true }}]
email = "{t("accounts", "compta")}@{W.library}"
""")

    write_budgets(p, by_key)
    write_bank(p)
    write_contracts(p)
    write_papers(p)
    write_persons(p)
    write_letters(p)


def write_letters(p: Profile):
    """A paper letter read from its scan, new, with a date asked within the week
    and no task yet: its diamond on its day, its card with its own actions."""
    c = p.clock
    deadline = c.day(4)
    sender = t("Housing aid office", "Caisse d'aide au logement")
    p.write(p.notes / "letters" / "inbox" / t("housing-aid.pdf", "aide-logement.pdf"), pdf([sender, t("Your file: a document is missing.", "Votre dossier : il manque une pièce."),
            t(f"Please send your lease within a month, by {long_date(deadline, year=True)}.", f"Merci d'envoyer votre bail sous un mois, avant le {long_date(deadline, year=True)}."),
            "", t("Specimen: invented for Sioul's demo.", "Spécimen : inventé pour la démo de Sioul.")]), c.at(c.day(-3), "10:00"))
    out = ["# Paper letters, read from their scans (docs/porch.md). Their texts are beside: <id>.txt.", "",
           "[[letter]]", 'id = "demo-letter-housing"', f"file = {toml_string('letters/inbox/' + t('housing-aid.pdf', 'aide-logement.pdf'))}",
           f"sender = {toml_string(sender)}", f"why = {toml_string(t('within a month', 'sous un mois'))}", 'status = "new"', 'kind = "other"',
           f"received = {c.day(-3)}", f"deadline = {deadline}", ""]
    p.write(p.notes / "letters" / "letters.toml", "\n".join(out))


def write_budgets(p: Profile, mail: dict):
    c = p.clock
    first = c.today.replace(day=1)
    paid_sep = paid_day(c)
    presets = [
        ("hosting", "work", W.nimbus, -12, "month", 10, None, False),
        ("software", "work", t("Design software", "Logiciel de design"), -24, "month", 18, None, False),
        ("rent", "household", t("Rent", "Loyer"), -620, "month", 5, None, False),
        ("insurance", "household", t("Home insurance", "Assurance habitation"), -16.40, "month", 8, None, False),
        ("phone", "household", t("Mobile phone", "Forfait mobile"), -19.99, "month", 12, None, False),
        ("energy", "household", t("Brightwatt electricity", "Électricité Clairwatt"), -64, "month", 15, None, False),
        ("food", "household", t("Food (estimate)", "Courses (estimation)"), -300, "month", 31, None, True),
        ("gym", "leisure", t("Bloc & Boulder climbing gym", "Salle d'escalade Bloc et Prise"), -35, "month", 3, None, False),
        ("outings", "leisure", t("Outings and books (estimate)", "Sorties et livres (estimation)"), -95, "month", 31, None, True),
        ("choir-fee", "leisure", t("Choir fee", "Cotisation de la chorale"), -90, "year", 20, 9, False),
    ]
    preset_text = "".join(f"""
[[preset]]
id = "{pid}"
budget = "{budget}"
label = {toml_string(label)}
amount = {amount}
every = "{every}"
{f"month = {month}" + chr(10) if month else ""}day = {day}
{"estimate = true" + chr(10) if estimate else ""}""" for pid, budget, label, amount, every, day, month, estimate in presets)
    splits = [
        ([W.energy_name.split()[0].lower()], None, "energy", None),
        ([t("wavecell", "ondea")], None, "phone", None),
        ([t("hillside lets", "agence coteaux")], None, "rent", None),
        ([t("keystone insurance", "cle de voute")], None, "insurance", None),
        (["nimbus"], None, "hosting", None),
        ([t("design software", "logiciel design")], None, "software", None),
        (t("fernhill|silkworks|print", "fougeres|soierie|tirage").split("|"), "credit", None, "work"),
        ([t("bloc & boulder", "bloc et prise")], None, "gym", None),
        ([t("two rivers voices", "deux rivieres")], None, "choir-fee", None),
        (t("cinema|bookshop|rail|harbour notes", "cinema|librairie|billets|disquaire").split("|"), None, None, "leisure"),
        (t("market|greengrocer|bakery|supermarket|pharmacy", "supermarche|primeur|halles|boulangerie|pharmacie").split("|"), None, "food", None),
        ([t("health cover", "caisse sante")], "credit", None, "household"),
    ]
    split_text = "".join(f"""
[[split]]
words = {toml_list(words)}
{f'direction = "{direction}"' + chr(10) if direction else ""}{f'preset = "{preset}"' + chr(10) if preset else ""}{f'budget = "{budget}"' + chr(10) if budget else ""}""" for words, direction, preset, budget in splits)
    p.write(p.notes / "sioul-budgets.toml", f"""# Budgets, reserves and bank accounts (docs/accounting.md). Amounts in euros:
# positive in, negative out.

# Work pays for itself and for the rest: what it should leave each month.
[[budget]]
id = "work"
title = {toml_string(t("Work", "Travail"))}
period = "month"
target = 1250
area = "work"
# A micro-entrepreneur's: a share set aside as each income arrives, declared each quarter.
set_aside = 22
declare = "quarter"

# What keeps the flat and its people going: about this much a month.
[[budget]]
id = "household"
title = {toml_string(t("Household duties", "Charges du foyer"))}
period = "month"
target = -1050
area = "admin"

[[budget]]
id = "leisure"
title = {toml_string(t("Leisure", "Loisirs"))}
period = "month"
target = -130
area = "leisure"

# What comes back each month or year, and what is spent without a trace.
{preset_text}
# By hand: an invoice paid, and the two expected this month.
[[line]]
budget = "work"
date = {paid_sep}
amount = 990
label = {toml_string(t("Invoice 2026-001, Fernhill Library", "Facture 2026-001, Médiathèque des Fougères"))}
links = ["sioul:invoice/2026-001", "sioul:project/fernhill"]

[[line]]
budget = "work"
date = {first.replace(day=20)}
amount = 720
label = {toml_string(t("Invoice 2026-003, Silkworks Studio (illustrations), expected", "Facture 2026-003, Studio La Soierie (illustrations), attendue"))}
planned = true

[[line]]
budget = "work"
date = {first.replace(day=22)}
amount = 660
label = {toml_string(t("Invoice 2026-002, Fernhill Library (mock-up), expected", "Facture 2026-002, Médiathèque des Fougères (maquette), attendue"))}
planned = true
links = ["sioul:project/fernhill"]

# Mail that becomes a line: proposed on the Budgets page.
[[mail_rule]]
budget = "household"
direction = "debit"
preset = "energy"
from_domains = ["{W.energy}"]

[[mail_rule]]
budget = "household"
direction = "debit"
preset = "phone"
from_domains = ["{W.phone}"]

[[mail_rule]]
budget = "household"
direction = "credit"
from_domains = ["{W.health}"]
subject_contains = [{toml_string(t("refund", "remboursement"))}]

[[mail_rule]]
budget = "work"
direction = "debit"
preset = "hosting"
from_domains = ["nimbus.example.com"]
subject_contains = [{toml_string(t("invoice", "facture"))}]

[[mail_rule]]
budget = "work"
direction = "debit"
from_domains = ["{W.foundry}"]

# Savings: an instant one (money at once) and a long-term one (two weeks to come).
[[reserve]]
id = "instant"
title = {toml_string(t("Instant savings", "Livret d'épargne"))}
balance = 3850
as_of = {first}
floor = 1000
delay_days = 0

[[reserve]]
id = "longterm"
title = {toml_string(t("Long-term savings", "Épargne longue"))}
balance = 14200
as_of = {first}
floor = 5000
delay_days = 14

# Work's surplus goes to the long-term savings, which cover it in a lean month.
[[cover]]
reserve = "longterm"
budget = "work"
sweep = true

# Where the money is.
[[bank_account]]
id = "bank"
title = {toml_string(W.bank_name)}
fills = ["household", "leisure", "work"]
floor = {2000 if SHORTFALL else 200}
topped_up_by = ["instant", "longterm"]

[[bank_account]]
id = "paypal"
title = {toml_string(W.wallet_name)}
kind = "paypal"
fills = ["work", "leisure"]

# Where each movement goes.
{split_text}
[[split]]
account = "paypal"
direction = "debit"
budget = "work"
""")


def write_bank(p: Profile):
    c = p.clock
    first = c.today.replace(day=1)
    months = [(first - timedelta(days=1)).replace(day=1), first]
    months.insert(0, (months[0] - timedelta(days=1)).replace(day=1))
    end = c.day(-2)
    rows = []

    def add(account, day, amount, label):
        if day <= end and day >= c.day(-62):
            rows.append((day, account, amount, label))

    for m in months:
        d = lambda n: m.replace(day=min(n, 28))
        add("bank", d(5), -620.00, t("PRLV HILLSIDE LETS LOYER", "PRLV AGENCE COTEAUX LOYER"))
        add("bank", d(8), -16.40, t("PRLV KEYSTONE INSURANCE HOME", "PRLV ASSURANCES CLE DE VOUTE HABITATION"))
        add("bank", d(10), -12.00, t("PRLV NIMBUS HOSTING", "PRLV NIMBUS HEBERGEMENT"))
        add("bank", d(12), -19.99, t("PRLV WAVECELL MOBILE", "PRLV ONDEA MOBILE"))
        add("bank", d(15), -61.80 if m != months[-1] else -64.20, t("PRLV BRIGHTWATT", "PRLV CLAIRWATT"))
        add("bank", d(3), -35.00, t("PRLV BLOC & BOULDER", "PRLV BLOC ET PRISE ESCALADE"))
        add("bank", d(18), -24.00, t("PRLV DESIGN SOFTWARE SUBSCRIPTION", "PRLV LOGICIEL DESIGN ABONNEMENT"))
        for day, amount, label in [(4, -42.30, t("CB SUPERMARKET STRAND", "CB SUPERMARCHE QUAI")), (9, -18.20, t("CB GREENGROCER QUAI", "CB PRIMEUR QUAI")),
                                   (13, -27.60, t("CB MARKET HALL", "CB HALLES MARCHE")), (17, -9.40, t("CB BAKERY KIOSK", "CB BOULANGERIE KIOSQUE")),
                                   (21, -51.10, t("CB SUPERMARKET STRAND", "CB SUPERMARCHE QUAI")), (25, -16.80, t("CB MARKET HALL", "CB HALLES MARCHE"))]:
            add("bank", d(day), amount, label)
    # What does not come back.
    for offset, amount, label in [(-50, -9.50, "CB CINEMA STUDIO 9"),
                                  (-44, 660.00, t("VIR FERNHILL LIBRARY SUMMER WORKSHOPS", "VIR MEDIATHEQUE FOUGERES ATELIERS ETE")),
                                  (-31, -23.00, t("CB RAIL TICKETS", "CB BILLETS TRAIN")),
                                  (-26, 450.00, t("VIR SILKWORKS STUDIO POSTERS", "VIR STUDIO LA SOIERIE AFFICHES")),
                                  (-24, -8.60, t("CB PHARMACY CENTRAL", "CB PHARMACIE CENTRALE")), (-20, -14.50, t("CB BOOKSHOP LA PAGE", "CB LIBRAIRIE LA PAGE")),
                                  (-13, 18.50, t("VIR HEALTH COVER REFUND", "VIR CAISSE SANTE REMBOURSEMENT")),
                                  (-15, -90.00, t("VIR TWO RIVERS VOICES CHOIR FEE", "VIR CHOEUR DEUX RIVIERES COTISATION"))]:
        add("bank", c.weekday_before(offset), amount, label)
    rows.append((paid_day(c), "bank", 990.00, t("VIR FERNHILL LIBRARY FACT 2026-001", "VIR MEDIATHEQUE FOUGERES FACT 2026-001")))
    for offset, amount, label in [(-40, -9.00, t("Harbour Notes records", "Disquaire Notes")), (-20, 25.00, t("Payment from Ewan Price (print)", "Paiement de Lucie Perrin (tirage)")),
                                  (-4, -48.00, t("Foundry North", "Fonderie du Nord")), (-11, -12.00, W.paper_name),
                                  (-33, 40.00, t("Payment from Lise Moreau (print)", "Paiement de Lise Moreau (tirage)"))]:
        add("paypal", c.weekday_before(offset), amount, label)
    # What the wallet received moved to the bank: one payout, on both accounts (the
    # bank's label names PayPal, whose kind the wallet has: Sioul pairs the two by it).
    add("paypal", c.weekday_before(-17), -65.00, t("Withdrawal to bank", "Retrait vers la banque"))
    add("bank", c.weekday_before(-15), 65.00, "VIR PAYPAL EUROPE SARL")
    rows.sort()
    bank_balance = 1846.27
    paypal_balance = sum(r[2] for r in rows if r[1] == "paypal") + 61.50
    out = ["# Your bank's movements, read from its exports (docs/accounting.md). Kept here only.", "",
           "[[account]]", 'id = "bank"', f"title = {toml_string(W.bank_name)}", f"balance = {bank_balance:.2f}", f"as_of = {end}", "",
           "[[account]]", 'id = "paypal"', f"title = {toml_string(W.wallet_name)}", f"balance = {paypal_balance:.2f}", f"as_of = {end}", ""]
    for n, (day, account, amount, label) in enumerate(rows):
        out += ["[[movement]]", f'account = "{account}"', f"date = {day}", f"amount = {amount:.2f}", f"label = {toml_string(label)}", f'id = "demo-{n:03d}"', ""]
    p.write(p.notes / "sioul-bank.toml", "\n".join(out))
    write_movements_store(p, rows, end)


def write_movements_store(p: Profile, rows: list, end: date):
    """Sioul's own record beside the exports (docs/accounting.md, "Movements"):
    what PayPal's export said each payment's client paid and the fee it kept
    (PayPal France: 2.90 % plus €0.35), and each export taken in, by account,
    for "Last bank update": the bank's every month, PayPal's each day until
    two days ago, so that its card says movements since may be missing."""
    c = p.clock
    out = ["# Sioul's own record of money movements (docs/accounting.md). Kept beside the budgets.", "format = 1", ""]
    for n, (day, account, amount, label) in enumerate(rows):
        if account != "paypal" or amount <= 0:
            continue
        gross = round((amount + 0.35) / (1 - 0.029), 2)
        fee = round(gross - amount, 2)
        out += ["[[fee]]", f'source = "bank:paypal/demo-{n:03d}"', f"gross = {gross:.2f}", f'fees = [{{ kind = "processor", amount = {fee:.2f}, from = "export" }}]', 'processor = "paypal"', f"at = {c.day(-12)}T09:00:00Z", ""]
    for account, taken, first, last in [("bank", -33, -62, -32), ("bank", -2, -31, -2), ("paypal", -4, -62, -4), ("paypal", -3, -3, -2)]:
        out += ["[[import]]", f'account = "{account}"', f"at = {c.day(taken)}T08:30:00Z", f"first = {max(c.day(first), c.day(-62))}", f"last = {min(c.day(last), end)}", ""]
    p.write(p.notes / "sioul-movements.toml", "\n".join(out))


def write_contracts(p: Profile):
    c = p.clock
    year = c.today.year
    p.write(p.notes / "sioul-contracts.toml", f"""# Contracts and subscriptions (docs/accounting.md).

[[contract]]
id = "lease"
kind = "rent"
title = {toml_string(t("Flat lease", "Bail de l'appartement"))}
party = {toml_string(W.lets)}
reference = "HL-2291"
preset = "rent"
started = 2024-03-01
renews = {year + 1}-03-01
every = "year"
notice_days = 30
cancel = {toml_string(W.lets + ", " + street("4 Rue de l'Exemple") + ", 99002 Exempleville")}
notes = {toml_string(t("Furnished flat: one month's notice.", "Meublé : un mois de préavis."))}

[[contract]]
id = "electricity"
kind = "energy"
title = {toml_string(t("Electricity", "Électricité"))}
party = {toml_string(W.energy_name)}
reference = "BW-118204"
preset = "energy"
started = 2025-01-15
cancel = "https://{W.energy}/{t('account/close', 'compte/resilier')}"

[[contract]]
id = "mobile"
kind = "telecom"
title = {toml_string(t("Mobile phone", "Forfait mobile"))}
party = {toml_string(W.phone_name)}
reference = "WC-77310"
preset = "phone"
started = 2023-06-12
renews = {c.today.replace(day=12)}
every = "month"
notice_days = 10
cancel = "https://{W.phone}/{t('cancel', 'resilier')}"

[[contract]]
id = "home-insurance"
kind = "insurance"
title = {toml_string(t("Home insurance", "Assurance habitation"))}
party = {toml_string(W.insurer)}
reference = "LI-55-0192"
preset = "insurance"
started = 2024-03-01
renews = {year + 1}-03-01
every = "year"
notice_days = 30
covers = {toml_string(t("Tenant's liability, water damage, legal protection.", "Responsabilité civile du locataire, dégâts des eaux, protection juridique."))}
paper = "home-insurance"
cancel = {toml_string(W.insurer + ", " + street("7 Rue Fictive") + ", 99003 Exempleville")}

[[contract]]
id = "hosting"
kind = "hosting"
title = {toml_string(t("Web hosting", "Hébergement web"))}
party = {toml_string(W.nimbus)}
reference = "NH-40112"
preset = "hosting"
started = 2022-02-10
renews = {c.today.replace(day=10)}
every = "month"
cancel = "https://nimbus.example.com/panel/{t('close', 'resilier')}"

[[contract]]
id = "gym"
kind = "subscription"
title = {toml_string(t("Climbing gym", "Salle d'escalade"))}
party = {toml_string(W.gym)}
reference = {toml_string(t("Member 2214", "Adhérent 2214"))}
preset = "gym"
started = 2025-12-01
renews = {year}-12-01
every = "year"
notice_days = 30
cancel = "https://bloc-boulder.example.org/{t('membership', 'adhesion')}"
""")


def write_papers(p: Profile):
    c = p.clock
    passport_until = c.day(74)
    holder = t("Holder: Noa Ferrand", "Titulaire : Noa Ferrand")
    papers = [
        ("passport", "passport", t("Passport", "Passeport"), t("Passport.pdf", "Passeport.pdf"), date(2016, 12, 21), passport_until,
         [t("Passport", "Passeport"), holder, t("Issued: 21 December 2016", "Délivré le 21 décembre 2016"),
          t(f"Valid until: {long_date(passport_until, year=True)}", f"Valable jusqu'au {long_date(passport_until, year=True)}")]),
        ("id-card", "identity", t("Identity card", "Carte d'identité"), t("Identity card.pdf", "Carte d'identité.pdf"), date(2021, 5, 10), date(2031, 5, 9),
         [t("Identity card", "Carte d'identité"), holder, t("Valid until: 9 May 2031", "Valable jusqu'au 9 mai 2031")]),
        ("health-card", "health-card", t("Health card", "Carte Vitale"), t("Health card.pdf", "Carte Vitale.pdf"), date(2019, 9, 2), None,
         [t("Health card", "Carte Vitale"), holder]),
        ("health-cover", "health-cover", t("Health cover certificate", "Attestation de complémentaire santé"), t("Health cover.pdf", "Complémentaire santé.pdf"),
         date(c.today.year, 4, 1), date(c.today.year + 1, 3, 31),
         [t("Health cover certificate", "Attestation de complémentaire santé"), W.health_name,
          t(f"Valid until: 31 March {c.today.year + 1}", f"Valable jusqu'au 31 mars {c.today.year + 1}")]),
        ("home-insurance", "insurance", t("Home insurance certificate", "Attestation d'assurance habitation"), t("Home insurance.pdf", "Assurance habitation.pdf"),
         date(2026, 3, 1), date(2027, 2, 28),
         [t("Home insurance certificate", "Attestation d'assurance habitation"), W.insurer, t("Tenant's liability", "Responsabilité civile du locataire")]),
        ("tax-notice", "tax-notice", t("Tax notice 2026 (2025 income)", "Avis d'impôt 2026 (revenus 2025)"), t("Tax notice 2026.pdf", "Avis d'impôt 2026.pdf"),
         c.weekday_before(-10), None, [t("Tax notice 2026", "Avis d'impôt 2026"), t("2025 income", "Revenus 2025")]),
        ("rent-receipt", "rent-receipt", t("Rent receipt, last month", "Quittance de loyer, mois dernier"), t("Rent receipt.pdf", "Quittance de loyer.pdf"),
         c.today.replace(day=1) - timedelta(days=1), None, [t("Rent receipt", "Quittance de loyer"), W.lets, t("Rent paid in full", "Loyer payé en totalité")]),
        ("bank-details", "bank-details", t("Bank details (Riverside Bank)", "RIB (Banque des Berges)"), t("Bank details.pdf", "RIB.pdf"), date(2024, 3, 1), None,
         [t("Bank details", "Relevé d'identité bancaire"), W.bank_name, "IBAN FR76 0000 0000 0000 0000 0000 000"]),
        # Ending within two weeks: its last day shows in the agenda.
        ("bus-pass", "other", t("Bus pass", "Abonnement de bus"), t("Bus pass.pdf", "Abonnement de bus.pdf"), c.day(-355), c.day(10),
         [t("Bus pass", "Abonnement de bus"), holder, t(f"Valid until: {long_date(c.day(10), year=True)}", f"Valable jusqu'au {long_date(c.day(10), year=True)}")]),
        ("laptop", "warranty", t("Laptop: proof of purchase", "Ordinateur portable : preuve d'achat"), t("Laptop invoice.pdf", "Facture ordinateur.pdf"),
         date(2025, 2, 14), date(2027, 2, 13),
         [t("Invoice", "Facture"), t("Laptop, 14 inches", "Ordinateur portable, 14 pouces"), t("Two years' warranty", "Garantie de deux ans")]),
        # The household's (write_persons): Léa's, by the holder text; Maud's, the parent helped.
        ("lea-id", "identity", t("Identity card", "Carte d'identité"), t("Lea identity card.pdf", "Carte d'identité Léa.pdf"), date(2022, 6, 20), date(2027, 6, 19),
         [t("Identity card", "Carte d'identité"), "Léa Ferrand", t("Valid until: 19 June 2027", "Valable jusqu'au 19 juin 2027")]),
        ("lea-school", "insurance", t("School insurance", "Assurance scolaire"), t("School insurance.pdf", "Assurance scolaire.pdf"), date(c.today.year, 9, 1), date(c.today.year + 1, 8, 31),
         [t("School insurance", "Assurance scolaire"), "Léa Ferrand"]),
        ("maud-id", "identity", t("Identity card", "Carte d'identité"), t("Maud identity card.pdf", "Carte d'identité Maud.pdf"), date(2017, 2, 3), c.day(60),
         [t("Identity card", "Carte d'identité"), "Maud Ferrand", t(f"Valid until: {long_date(c.day(60), year=True)}", f"Valable jusqu'au {long_date(c.day(60), year=True)}")]),
        # A procuration on Maud's bank account (docs/persons.md): written as an older Sioul reads it, "other" with its measure beside.
        ("maud-procuration", "procuration", t("Procuration, Maud's account", "Procuration, compte de Maud"), t("Procuration Maud.pdf", "Procuration Maud.pdf"), date(2025, 3, 1), date(c.today.year + 1, 3, 1),
         [t("Procuration", "Procuration"), "Maud Ferrand", W.bank_name]),
    ]
    holders = {"lea-id": "Léa", "lea-school": "Léa", "maud-id": "Maud Ferrand", "maud-procuration": "Maud Ferrand"}
    out = ["# The papers wallet (docs/papers.md).", ""]
    for pid, kind, title, file, issued, until, text in papers:
        p.write(p.notes / "papers" / file, pdf(text + ["", t("Specimen: invented for Sioul's demo.", "Spécimen : inventé pour la démo de Sioul.")]),
                c.at(issued if issued <= c.today else c.today, "12:00"))
        written = "other" if kind in ("procuration", "protection") else kind
        out += ["[[paper]]", f'id = "{pid}"', f'kind = "{written}"', f"title = {toml_string(title)}", f"file = {toml_string('papers/' + file)}", f"issued = {issued}"]
        if written != kind:
            out.append(f'measure = "{kind}"')
        if until:
            out.append(f"until = {until}")
        if pid in holders:
            out.append(f"holder = {toml_string(holders[pid])}")
        out += [f"added = {min(issued + timedelta(days=3), c.day(-20))}", ""]
    p.write(p.notes / "sioul-papers.toml", "\n".join(out))


def write_persons(p: Profile):
    """The household (docs/persons.md): Léa, a child of 12 who lives with you;
    Sam, Léa's other parent, as Léa's agenda names Sam in the configuration;
    Maud, the mother you help, tied to Maud's card. Old texts read already, so
    that the partner's agenda gives no second Sam."""
    p.write(p.data / "persons.toml", """# The people your admin is done for (docs/persons.md).
format = 1
names_read = 1

[person.demo-person-lea]
name = "Léa"
full_name = "Léa Ferrand"
relation = "child"
born = 2014-05-12
lives_with = true
agents = false

[person.demo-person-sam]
name = "Sam"
relation = "other-parent"
of = ["demo-person-lea"]
agents = false

[person.demo-person-maud]
name = "Maud"
full_name = "Maud Ferrand"
relation = "parent"
cards = ["demo-contact-maud"]
agents = false
""")


def write_household(p: Profile):
    """Two of your people more (--household), for What reaches you's pictures
    (docs/attention.md, "Who is in which circle"): Hugo, your brother, whose card
    is on Restricted by hand, which holds Hugo out of the circle; Noé, linked
    to a card that no address book of this device holds."""
    persons = p.data / "persons.toml"
    p.write(persons, persons.read_text(encoding="utf-8") + """
[person.demo-person-hugo]
name = "Hugo"
full_name = "Hugo Ferrand"
relation = "kin"
cards = ["demo-contact-hugo"]
agents = false

[person.demo-person-noe]
name = "Noé"
relation = "kin"
cards = ["demo-contact-noe"]
agents = false
""")
    restricted = p.config / "restricted-senders.txt"
    p.write(restricted, restricted.read_text(encoding="utf-8") + "# Hugo's card, by hand.\ncontact:demo-contact-hugo\n")


# --- What Sioul keeps itself: time, invoices, health, weather, site news -------

def write_time(p: Profile):
    c = p.clock
    sessions = []

    def session(day: date, start: str, minutes: int, task="", project="", note="", invoice=""):
        moment = c.at(day, start)
        if moment + timedelta(minutes=minutes) > c.now:
            return
        sessions.append(dict(task=("demo-task-" + task) if task else "", project=project, start=unix(moment), minutes=minutes, note=note, invoice=invoice))

    # The first stage, billed (invoice 2026-001, the first Sioul numbered): eighteen hours over two weeks.
    first_stage = t("Kick-off at the library|Site map|Content inventory|Typefaces|Colours|Wireframes|Navigation|Accessibility review|Revisions",
                    "Lancement à la médiathèque|Plan du site|Inventaire des contenus|Polices|Couleurs|Maquettes fil de fer|Navigation|Revue d'accessibilité|Corrections").split("|")
    for note, offset in zip(first_stage, (-28, -27, -26, -25, -24, -21, -20, -19, -18)):
        session(c.monday + timedelta(days=offset), "09:30", 120, project="fernhill", note=note, invoice="2026-001")
    # The mock-up, not billed yet; the portfolio, for no one. A task's sessions
    # carry no note but the last one, where you stopped.
    for offset, start, minutes, task, note in [
        (-14, "09:10", 90, "photos", ""), (-13, "10:00", 60, "", t("Meeting at the library", "Réunion à la médiathèque")),
        (-13, "14:20", 45, "", t("Site map, second version", "Plan du site, deuxième version")),
        (-12, "09:30", 80, "", t("Content of the new pages", "Contenu des nouvelles pages")), (-11, "14:00", 45, "hours-page", ""), (-11, "15:00", 40, "portfolio", ""),
        (-10, "09:15", 75, "", t("Typefaces and colours, again", "Polices et couleurs, encore")),
        (-7, "09:05", 50, "", t("Accessibility notes", "Notes d'accessibilité")), (-7, "14:10", 35, "portfolio", ""),
        (-6, "10:00", 30, "", t("Call with Oskar", "Appel avec Oscar")),
        (-6, "14:15", 60, "photos", ""), (-5, "09:20", 70, "", "Navigation"), (-4, "09:00", 80, "sketch", ""), (-4, "14:30", 30, "portfolio", ""),
        (-3, "10:10", 45, "", t("Notes for the review", "Notes pour la revue")),
    ]:
        session(c.monday + timedelta(days=offset), start, minutes, task=task, project="" if task else "fernhill", note=note)
    for offset in range(0, (c.today - c.monday).days):
        session(c.monday + timedelta(days=offset), "14:15", 50, project="fernhill", note=t("Homepage, details", "Page d'accueil, détails"))
    session(c.today, "11:20", 40, task="sketch", note=t("the left layout's header, with the serif title", "l'en-tête de la mise en page de gauche, avec le titre à empattements"))
    # Time for every area: the bus pass (admin), the choir's score (leisure) and the thank-you
    # to Oskar (work), all done, timed: the Time page sets each beside its first estimate, by area.
    session(c.day(-3), "18:10", 15, task="bus-pass")
    session(c.day(-2), "20:15", 20, task="score")
    session(c.today, "09:05", 10, task="oskar")

    by_month: dict[str, list] = {}
    for s in sessions:
        month = datetime.fromtimestamp(s["start"], c.zone).strftime("%Y-%m")
        by_month.setdefault(month, []).append(s)
    for month, items in by_month.items():
        out = []
        for s in sorted(items, key=lambda s: s["start"]):
            out.append("[[session]]")
            if s["task"]:
                out.append(f'task = "{s["task"]}"')
            if s["project"]:
                out.append(f'project = "{s["project"]}"')
            if s["invoice"]:
                out.append(f'invoice = "{s["invoice"]}"')
            out += [f"start = {s['start']}", f"minutes = {s['minutes']}", "done = false"]
            if s["note"]:
                out.append(f"note = {toml_string(s['note'])}")
            out.append("")
        p.write(p.data / "time" / f"{month}.toml", "\n".join(out))
    return sessions


def invoice_day(c: Clock) -> date:
    """The day invoice 2026-001 was made: the Friday after its last session."""
    return c.monday - timedelta(days=17)


def paid_day(c: Clock) -> date:
    """The day the client paid it, ten days later (a weekday)."""
    d = invoice_day(c) + timedelta(days=10)
    while d.weekday() >= 5:
        d += timedelta(days=1)
    return d


def write_invoices(p: Profile, sessions: list):
    c = p.clock
    billed = [s for s in sessions if s["invoice"] == "2026-001"]
    day = invoice_day(c)
    lines = []
    for s in billed:
        cents = round(s["minutes"] / 60 * 55 * 100)
        lines.append(f'[[lines]]\nlabel = {toml_string(s["note"])}\nminutes = {s["minutes"]}\nrate = 55.0\ncents = {cents}\n')
    total = sum(round(s["minutes"] / 60 * 55 * 100) for s in billed)
    keys = [f'{s["start"]}:{s["project"]}:{s["minutes"]}' for s in billed]
    p.write(p.data / "invoices" / "2026-001.toml", f"""number = "2026-001"
date = "{day}"
due = "{day + timedelta(days=30)}"
project = "fernhill"
project_title = {toml_string(W.project_title)}
client = {toml_string(W.library_name)}
client_address = {toml_string(street("2 Rue de l'Exemple") + chr(10) + "99006 Exempleville")}
total_cents = {total}
currency = "EUR"
sessions = {toml_list(keys)}
paid = true

[issuer]
name = "Noa Ferrand"
address = {toml_string(street("8 Rue de l'Exemple") + chr(10) + "99004 Exempleville")}
siret = "000 000 000 00000"
vat = {toml_string(t("VAT not applicable, art. 293 B of the French tax code", "TVA non applicable, art. 293 B du CGI"))}
payment = "IBAN FR76 0000 0000 0000 0000 0000 000"

""" + "\n".join(lines))


def write_health(p: Profile, asked: bool = False):
    c = p.clock
    p.write(p.data / "health.toml", f"""errands_list = "{DAV}/home-tasks"

[[prescription]]
id = "levothyroxine"
title = {toml_string(t("Levothyroxine 75 µg", "Lévothyroxine 75 µg"))}
prescriber = "Dr Elena Varga"
until = {c.day(118)}
refill_days = 28
last_refill = {c.day(-9)}

[[medicine]]
id = "levothyroxine"
name = "Thyrolan"
generic = {toml_string(t("levothyroxine", "lévothyroxine"))}
strength = "75 µg"
since = {c.day(-430)}
dose = {toml_string(t("1 tablet", "1 comprimé"))}
prescription = "levothyroxine"
schedule = {{ every = "day", times = ["07:30"] }}

[[medicine]]
id = "magnesium"
name = {toml_string(t("Magnesium", "Magnésium"))}
generic = {toml_string(t("magnesium lactate", "lactate de magnésium"))}
strength = {toml_string(t("48 mg per tablet", "48 mg par comprimé"))}
since = {c.day(-12)}
dose = {toml_string(t("12:30 · 1 tablet, 20:00 · 2 tablets", "12:30 · 1 comprimé, 20:00 · 2 comprimés"))}
schedule = {{ every = "day", times = ["12:30", "20:00"], amounts = {{ "12:30" = {toml_string(t("1 tablet", "1 comprimé"))}, "20:00" = {toml_string(t("2 tablets", "2 comprimés"))} }} }}
until = {c.day(20)}

[movement]
enabled = true
minutes = 45

[chats]
enabled = true
minutes = 45
locked_minutes = 60

[needs]
meals_on = true
naps_on = true
sleep_on = true

[[needs.naps]]
at = "14:00"
minutes = 20
after = 15
days = [false, false, false, false, false, true, true]

[needs.sleep]
bed = "23:00"
wake = "07:00"
wind_down = 60
""")
    # Days that differ from the usual one (the Health page's week): lunch later
    # tomorrow, dinner without notices the day after, a snack added the next.
    p.write(p.data / "health-days.toml", f"""# Meals, naps and nights changed for one day only (Sioul's Health page).

[{c.day(1)}."meal:1"]
at = "13:15"

[{c.day(2)}."meal:2"]
quiet = true

[{c.day(3)}.added-1]
kind = "meal"
name = {toml_string(t("Snack", "En-cas"))}
at = "16:00"
minutes = 15
before = 0
after = 0
""")
    taken = []
    reminded = []
    unshown = []
    doses = [(-1, "levothyroxine", "07:30", 9), (-1, "magnesium", "12:30", 20), (-1, "magnesium", "20:00", 35),
             (0, "levothyroxine", "07:30", 11), (0, "magnesium", "12:30", 14), (0, "magnesium", "20:00", 10)]
    for offset, medicine, hhmm, late in doses:
        moment = c.at(c.day(offset), hhmm)
        if moment + timedelta(minutes=30) < c.now:
            key = f'"{medicine}@{unix(moment)}"'
            # --doses-asked: the morning's due while Sioul was closed; the noon's, its reminder not shown.
            if asked and offset == 0 and hhmm == "07:30":
                continue
            if asked and offset == 0 and hhmm == "12:30":
                unshown.append(f"{key} = {unix(moment)}")
                continue
            taken.append(f"{key} = {unix(moment + timedelta(minutes=late))}")
            reminded.append(f"{key} = {unix(moment)}")
    state = "[taken]\n" + "\n".join(taken) + "\n\n[reminded]\n" + "\n".join(reminded) + "\n"
    if unshown:
        state += "\n[unshown]\n" + "\n".join(unshown) + "\n"
    p.write(p.state / "health-state.toml", state)


def write_weather(p: Profile):
    c = p.clock
    hour0 = c.now.replace(minute=0, second=0)
    hours = []
    # Three days of hours and nine of days, as Sioul asks Open-Meteo (weather.rs, `query`).
    for i in range(72):
        moment = hour0 + timedelta(hours=i)
        h = moment.hour
        day = 8 <= h < 19
        # A soft autumn day: clouds, a shower in the afternoon, a clear night.
        temperature = 11 + 4.5 * max(0.0, 1 - abs(h - 15) / 8) + (0.5 if i > 24 else 0)
        code, rain = (2, 10) if day else (1, 0)
        if 15 <= h <= 17 and i < 24:
            code, rain = 61, 40
        elif 10 <= h <= 12:
            code, rain = 3, 15
        hours.append({"at": unix(moment), "temperature": round(temperature, 1), "rain": rain, "code": code, "day": day})
    # The days, from today: an autumn week, rain on the third and the sixth.
    days = []
    for i in range(9):
        code, rain = [(61, 40), (2, 10), (63, 80), (3, 20), (1, 0), (61, 60), (0, 0), (2, 10), (3, 15)][i]
        days.append({"date": (c.now + timedelta(days=i)).date().isoformat(), "code": code, "low": 7.0 + i % 3, "high": 15.0 + (i * 7) % 5, "rain": rain})
    p.write(p.state / "weather.json", json.dumps({"fetched": unix(c.now), "hours": hours, "days": days}))


def write_site_news(p: Profile):
    c = p.clock
    p.write(p.state / "site-notices.toml", f"""[[notice]]
site = "chat"
title = {toml_string(W.tom[0])}
text = {toml_string(t("Shall we print the posters at the same place as last year?", "On imprime les affiches au même endroit que l'an dernier ?"))}
at = {unix(c.ago(hours=1, minutes=5))}

[[notice]]
site = "chat"
title = {toml_string(t("Studio friends", "Les amis de l'atelier"))}
text = {toml_string(t("Lise: the scanner at the co-working space works again.", "Lise : le scanner de l'espace de coworking remarche."))}
at = {unix(c.ago(minutes=40))}

[[notice]]
site = "bank"
title = {toml_string(W.bank_name)}
text = {toml_string(t("A new document in your secure space.", "Un nouveau document dans votre espace sécurisé."))}
at = {unix(c.at(c.weekday_before(-3), "08:10"))}
""")


# --- The configuration --------------------------------------------------------

WEEKDAYS = ("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")


def write_config(p: Profile):
    # Admin on Tuesday and Thursday evenings, and on the day the profile is made
    # for, so that its day shows both kinds of hours.
    admin_days = [d for d in WEEKDAYS[:5] if d in ("tuesday", "thursday") or (WEEKDAYS.index(d) == p.clock.today.weekday())]
    hours = """
# The week's hours (docs/areas.md): work, then your own admin. Every other
# time is leisure; meals and sleep come from Health. With no hours at all, the
# Porch is always open and asks for them.
""" + "".join(f"""
[[window]]
day = "{day}"
start = "{start}"
end = "{end}"
""" for day in WEEKDAYS[:5] for start, end in (("09:00", "12:00"), ("14:00", "17:00"))) + "".join(f"""
[[window]]
day = "{day}"
start = "17:00"
end = "18:30"
kind = "admin"
""" for day in admin_days)
    sites = [
        # Named as you would name them; short enough for the column of sites.
        ("bank", t(W.bank_name, "Ma banque"), f"https://secure.{W.bank}/", "mailbox", [t("Bank", "Banque")], "admin", W.bank, None),
        ("taxes", t(W.tax_name, "Impôts"), f"https://{t('my', 'mon')}.{W.tax}/", "mailbox", [t("Taxes", "Impôts")], "admin", W.tax, None),
        ("healthcover", t("Health cover", "Caisse santé"), f"https://{t('members', 'adherents')}.{W.health}/", "mailbox", [t("Health", "Santé")], "admin", W.health, None),
        ("chat", t("Studio chat", "Chat de l'atelier"), "https://chat.example.com/", "chat", [t("Friends", "Amis"), t("Work", "Travail")], "work+leisure",
         "chat.example.com", False),
        ("meet", t("Video calls", "Visios"), "https://meet.example.com/noa", "video", [t("Work", "Travail")], "work", "meet.example.com", None),
    ]
    site_text = "".join(f"""
[[site]]
id = "{sid}"
name = {toml_string(name)}
url = "{url}"
site = "{kind}"
categories = {toml_list(categories)}
area = "{area}"
{"background = false" + chr(10) if background is False else ""}announced_by = ["{announced}"]
""" for sid, name, url, kind, categories, area, announced, background in sites)
    # --days-off: three days from tomorrow, drawn once (a row and a line in a list, a bar in a grid).
    # The winter holidays, the next ones to begin after the demo's day: those of the day's own year
    # would hold the pictures taken from 21 December to 3 January (Sioul quiet, the Porch's queues hidden).
    today = p.clock.today
    winter = today.year if today < date(today.year, 12, 21) else today.year + 1
    leave = f"""[[time_off]]
from = {p.clock.day(1)}
until = {p.clock.day(3)}
label = {toml_string(t("Leave", "Congés"))}

""" if DAYS_OFF else ""
    # --conflict: the Work calendar for work alone, so that its conflict is said in work's time.
    work_agenda = f'\n[agenda.calendars."{DAV}/work"]\narea = "work"\n' if CONFLICT else ""
    p.write(p.config / "config.toml", f"""# Sioul's demo profile: an invented life, made by tools/demo/make-demo.py.
# Nothing here is real: the people, the companies, the messages. Run Sioul on it
# with SIOUL_DEMO=1, which keeps it off the network.

language = "{LANG}"

# The folder of notes (Sioul's lists, papers and letters in folders of their own: below).
case_store = {toml_string(p.notes_at)}

# Minutes for tasks on each weekday, Monday first.
task_minutes = [120, 120, 120, 120, 120, 0, 0]

[tasks]
list = "{DAV}/home-tasks"

[agenda]
day_start = 8

# Several agendas: what each one is (Agenda ⚙ ▸ Your agendas).
[agenda.calendars."{DAV}/lea"]
whose = "child"
name = "Léa"
parent = "Sam"
parent_address = "sam@example.org"

[agenda.calendars."{DAV}/sam"]
whose = "partner"
name = "Sam"
{work_agenda}
# Calendars by their address (Agenda ⚙ ▸ Your agendas ▸ Subscribe to a calendar…): the
# official school holidays of a zone and the public holidays, each device reading them by itself.
[agenda.subscriptions."{SCHOOL_ID}"]
url = "{SCHOOL_URL}"
holidays = "school"
after_class = true

[agenda.subscriptions."{PUBLIC_ID}"]
url = "{PUBLIC_URL}"
holidays = "public"

# Your availability (Agenda ⚙ ▸ Your availability): your busy times for Sam,
# "Work" for the work agenda, kept in a calendar of blocks shared with Sam.
[[agenda.availabilities]]
id = "5a0c9e1e-6f1b-4c1e-9c43-7b2d5e8a1f00"
name = {toml_string(t("For Sam", "Pour Sam"))}
agendas = ["{DAV}/personal", "{DAV}/work"]
words = {{ "{DAV}/work" = {toml_string(t("Work", "Travail"))} }}
rounding = 0
horizon = 60
closing = false

[[agenda.availabilities.mirrors]]
account = "{DAV}"
calendar = "busy-sam"
transparent = true

[[agenda.availabilities.shares]]
audience = "person"
who = "sam"
way = "mirror-share"
account = "{DAV}"
link = ""
made = "{p.clock.today}"

[map]
geocode = false

[weather]
place = "Exempleville"
latitude = 45.76
longitude = 4.84

[reminders]
events = true
asked_days = 2
payment_days = 2
waits = true
gather = true
gathered = ["09:00", "13:00", "18:00"]

# Invoices as Settings ▸ Invoices writes them since November 2026 (docs/projects.md):
# France's preset, a sole trader under the micro regime and the VAT franchise,
# a made-up SIRET that passes its check, an IBAN of an invented bank (code 99999) whose keys hold.
[invoice]
preset = "fr"
legal_form = "ei"
regime = "micro"
name = "Noa Ferrand"
address = {toml_string(street("8 Rue de l'Exemple"))}
postcode = "99004"
city = "Exempleville"
prefix = "2026-"
rate = 50.0
currency = "EUR"
activity = ["bnc"]
declare = "quarter"
payment = {toml_string(t("By transfer, within 30 days.", "Par virement, à 30 jours."))}

[[invoice.id]]
kind = "siret"
value = "123 456 782 00002"

[[invoice.tax]]
scheme = "franchise"

[[invoice.bank]]
holder = "Noa Ferrand"
iban = "FR76 9999 9000 0112 3456 7890 152"
bic = "EXMPFRPP"

# This computer, named in Settings ▸ Devices ("Rename…"): its id is share/here.toml's.
[device."{DEVICE_ID}"]
name = {toml_string(t(*DEVICE_NAME))}

# Other apps by time, set on the phone and shared with the settings (docs/attention.md,
# §1.3): the chat app let through during work, held otherwise.
[attention]
"app.org.example.chat" = ["work", "admin:later", "leisure:later", "meals:later", "sleep:later", "pause:later", "free:later", "slot:later", "dnd:later", "name=Chat"]

# The camera, microphone and speaker of calls in sites: the system's own.
[calls]
{hours if p.hours else ""}
# Time off: quiet from the first day to the last; one day off within the next two weeks.
[[time_off]]
from = {p.clock.weekday_after(6)}
until = {p.clock.weekday_after(6)}
label = {toml_string(t("Day off", "Jour de congé"))}

{leave}[[time_off]]
from = {winter}-12-21
until = {winter + 1}-01-03
label = {toml_string(t("Winter holidays", "Vacances d'hiver"))}

# Work: a freelance web designer's own address.
[[account]]
id = "{account_id('work')}"
kind = "imap"
address = "{WORK}"
name = "Noa Ferrand"
signature = {toml_string("Noa Ferrand  " + chr(10) + t("Web design and illustration, Exempleville", "Web design et illustration, Exempleville"))}
area = "work"
host = "imap.example.invalid"
port = 993
security = "tls"
smtp_host = "smtp.example.invalid"
smtp_port = 465
trusted_authserv_ids = ["{PROVIDER}"]

# Everything personal: admin and leisure.
[[account]]
id = "{account_id('personal')}"
kind = "imap"
address = "{HOME}"
name = "Noa Ferrand"
signature = "Noa"
area = "admin+leisure"
host = "imap.example.invalid"
port = 993
security = "tls"
smtp_host = "smtp.example.invalid"
smtp_port = 465
trusted_authserv_ids = ["{PROVIDER}"]

# Calendars, tasks and contacts of the personal address.
[[account]]
id = "{DAV}"
kind = "dav"
address = "{HOME}"
host = "dav.example.invalid"
url = "{DAV_URL}"

# Sites: web-only mailboxes, a chat, video calls (docs/sites.md).
{site_text}
# Mail's topics (docs/topics.md): two started from Sioul's presets on day one, one of your own.
topics_day_one = "{p.clock.day(-1)}"

[[topic]]
id = "bank"
name = {toml_string(t("Bank", "Banque"))}
area = "admin"
agents = true
preset = "bank"

[[topic]]
id = "taxes"
name = {toml_string(t("Taxes", "Impôts"))}
area = "admin"
agents = true
preset = "taxes"

[[topic]]
id = "choir"
name = {toml_string(t("Choir", "Chorale"))}
area = "leisure"

# Whose the vacations are, and when they last changed: what a series pausing during them notes.
[vacations]
owner = "{VACATIONS_OWNER}"
stamp = "{p.clock.at(p.clock.day(-10), '09:00').astimezone(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')}"
""")
    p.write(p.config / "known-senders.txt", f"""# Senders let in: they skip the screener.
@{W.library}
{W.tom[1]}
{W.jonas[1]}
{W.marc[1]}
@{W.choir}
sophie.marchand@{W.bank}
""")
    p.write(p.config / "safe-senders.txt", f"""# Safe: by default, their mail reaches you at any time; their calls, at any waking time.
maud.ferrand@example.org
camille.ferrand@example.org
hugo.ferrand@example.org
*@{W.choir}
# The doctor's card: its number rings at any waking time.
contact:demo-contact-varga
""")
    p.write(p.config / "neutral-senders.txt", f"""# Neutral within a safe domain: the choir's automatic mail waits for its hours.
noreply@{W.choir}
""")
    p.write(p.config / "restricted-senders.txt", f"""# Restricted: by default, their mail comes in working hours only.
*@{W.gadgets}
""")
    p.write(p.config / "blocked-senders.txt", f"""# Blocked: never, on any channel.
*@{W.deals}
promo@{W.gadgets}
# Premium-rate numbers.
tel:+33899*
""")


# --- All of it ----------------------------------------------------------------

# --- A scenario of a life (--scenario) ---------------------------------------

NON_NEGOTIABLE = "tag:aurelienpierre.com,2026:sioul/plan/non-negotiable"


def gap_text(minutes: int) -> str:
    """A wait's length as Sioul writes its GAP (`tasks::duration_of`): whole days "P2D", else "PT2H30M"."""
    if minutes % 1440 == 0:
        return f"P{minutes // 1440}D"
    days, hours, mins = minutes // 1440, (minutes % 1440) // 60, minutes % 60
    return "P" + (f"{days}D" if days else "") + "T" + (f"{hours}H" if hours else "") + (f"{mins}M" if mins or not hours else "")


def write_scenario(p: Profile, wanted: str) -> list[str]:
    """A scenario of tests/life/ written at its start into the list Home, its
    dates moved by whole days so that it starts today: the same tasks the
    tests write (crates/sioul-core/tests/life/write.rs), for a person to click
    through. Returns what to do, moment by moment, with the checks to look at."""
    import re
    import life
    path = Path(wanted)
    if not path.is_file():
        found = [f for f in life.every() if wanted in f.name]
        if len(found) != 1:
            names = ", ".join(f.name for f in found) or "none"
            sys.exit(f"make-demo.py --scenario {wanted}: {len(found)} scenarios of {life.FOLDER} match ({names}); "
                     "give a part of one file's name, or its path (python3 tools/demo/life.py list names them).")
        path = found[0]
    try:
        s = life.read(path)
    except life.Unread as e:
        sys.exit(f"make-demo.py --scenario: {path}: {e}")
    c = p.clock
    shift = c.today - s.start.date()

    def moved(text: str):
        """A day, or a day and a time, moved: a date, or a datetime in the profile's zone."""
        if "T" in text:
            return datetime.strptime(text, "%Y-%m-%dT%H:%M").replace(tzinfo=c.zone) + shift
        return date.fromisoformat(text) + shift

    def uid(name: str) -> str:
        return f"life-{name}"

    texts = {}
    for spec in s.tasks.values():
        if spec.done and spec.repeat:
            sys.exit(f"make-demo.py --scenario: {path}, line {spec.line}: a task that comes back, done before the start, "
                     "is written by the tests alone; the window's profile does not have it yet.")
        start, due = (moved(spec.start) if spec.start else None), (moved(spec.due) if spec.due else None)
        text = task(c, uid(spec.name), spec.title, status="COMPLETED" if spec.done else "NEEDS-ACTION",
                    start=start if isinstance(start, date) and not isinstance(start, datetime) else None,
                    due=due if isinstance(due, date) and not isinstance(due, datetime) else None,
                    notes="\n".join(f"- [ ] {item}" for item in spec.checklist),
                    estimate=spec.minutes, categories=spec.tags, project=spec.project or None, parent=uid(spec.parent) if spec.parent else None,
                    waits=[uid(w.name) for w in spec.waits if w.delay[0] == 0], created=c.now,
                    completed=(datetime.combine(spec.done.date(), spec.done.time(), tzinfo=c.zone) + shift) if spec.done else None)
        more = []
        if isinstance(start, datetime):
            more.append(f"DTSTART:{utc(start)}")
        if isinstance(due, datetime):
            more.append(f"DUE:{utc(due)}")
        if spec.repeat == "when wanted":
            # A routine « quand je veux »: no RRULE, its rhythm's line (`tasks::RHYTHM`).
            more.append("X-SIOUL-RHYTHM:WHEN-WANTED")
        elif spec.repeat:
            rule = f"RRULE:FREQ={spec.repeat.upper()}"
            if spec.every > 1:
                rule += f";INTERVAL={spec.every}"
            if spec.until:
                rule += f";UNTIL={(spec.until + shift).strftime('%Y%m%d')}"
            more.append(rule)
        if spec.not_negotiable:
            more.append(f"CONCEPT:{NON_NEGOTIABLE}")
        texts[spec.name] = (text, more)
    # A wait with a delay is written in the task waited for, as the window writes it (`tasks::set_gap`).
    for spec in s.tasks.values():
        for w in spec.waits:
            number, unit = w.delay
            if number == 0:
                continue
            months = number if unit == "month" else 0
            minutes = {"minute": number, "day": number * 1440, "week": number * 7 * 1440, "month": number * 31 * 1440}[unit]
            line = f"X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP={gap_text(minutes)}" + (f";X-SIOUL-GAP-MONTHS={months}" if months else "")
            texts[w.name][1].append(f"{line}:demo-task-{uid(spec.name)}")
    for name, (text, more) in texts.items():
        if more:
            text = text.replace("END:VTODO\r\n", "".join(f"{line}\r\n" for line in more) + "END:VTODO\r\n", 1)
        p.write(p.data / "calendars" / DAV / "home-tasks" / f"demo-task-{uid(name)}.ics", text)
    said = [f"The scenario “{s.title}” ({path.name}) is in the list {t('Home', 'Maison')}, its dates moved by {shift.days} days."
            + (f" It shows the bug of TODO {s.bug}: what it says below fails until that is fixed." if s.bug else ""),
            "Then, moment by moment (the clock is this computer's: act at these times, or in their order):"]
    for m in s.moments:
        when = (m.at + shift).strftime("%a %d %b %H:%M")
        act = {"": "nothing to do", "noted": f"note {m.minutes} min on {m.name}", "ticked": f"tick “{m.item}” on {m.name}", "undo": "Undo"}.get(m.act, f"{m.act} {m.name}")
        said.append(f"  {when}: {act}")
        # The checks' days moved too.
        said += [f"      {check.subject}: " + re.sub(r"\d{4}-\d{2}-\d{2}", lambda d: (date.fromisoformat(d.group(0)) + shift).isoformat(), check.words)
                 for check in m.checks]
    return said


def prepare(root: Path):
    if root.exists():
        entries = [e for e in root.iterdir()]
        if entries and not (root / MARK).exists():
            sys.exit(f"{root}: not empty, and not a demo profile made by this script; nothing written.")
        for entry in entries:
            if entry.is_dir() and not entry.is_symlink():
                shutil.rmtree(entry)
            else:
                entry.unlink()
    root.mkdir(parents=True, exist_ok=True)
    (root / MARK).write_text("A demo profile made by tools/demo/make-demo.py; it may be emptied and made again.\n")


def as_written_before(p: Profile):
    """The projects' file as a Sioul from before projects had one name wrote it
    (docs/notes-folder.md, "Its first name"): sioul-cases.toml, its entries
    [[case]], and projects' addresses as sioul:case/ in the budgets' lines."""
    new, old = p.notes / "sioul-projects.toml", p.notes / "sioul-cases.toml"
    text = new.read_text(encoding="utf-8").replace("[[project.route]]", "[[case.route]]").replace("[[project]]", "[[case]]")
    moment = datetime.fromtimestamp(new.stat().st_mtime).astimezone()
    new.unlink()
    p.write(old, text, moment)
    ledger = p.notes / "sioul-budgets.toml"
    if ledger.exists():
        moment = datetime.fromtimestamp(ledger.stat().st_mtime).astimezone()
        p.write(ledger, ledger.read_text(encoding="utf-8").replace("sioul:project/", "sioul:case/"), moment)


def move_lists(p: Profile, documents_at: str):
    """Sioul's lists out of the notes folder, as a device that moved keeps them
    (docs/notes-folder.md, "What lives where"): the lists in the data folder's
    records/, the papers' files in Documents/Papers, the letters' scans and
    their inbox in Documents/Letters (Papiers and Courrier in French: the
    person's own folders), the lists' paths named from there, the
    state folder saying so, the two folders this device's own in config.toml.
    Each file keeps its time. The notes folder holds the notes alone."""
    records, documents = p.data / "records", p.root / "documents"
    lists = ["sioul-projects.toml", "sioul-cases.toml", "sioul-clients.toml", "sioul-budgets.toml", "sioul-bank.toml",
             "sioul-movements.toml", "sioul-contracts.toml", "sioul-papers.toml", "sioul-supplies.toml"]
    def move(source: Path, target: Path):
        target.parent.mkdir(parents=True, exist_ok=True)
        os.replace(source, target)
    for name in lists:
        if (p.notes / name).is_file():
            move(p.notes / name, records / name)
    # The supplies' movements, a file per device, beside their list.
    for path in sorted((p.notes / "sioul-supplies-moves").glob("*.toml")):
        move(path, records / "sioul-supplies-moves" / path.name)
    if (p.notes / "sioul-supplies-moves").is_dir():
        (p.notes / "sioul-supplies-moves").rmdir()
    for old, folder in (("papers", t("Papers", "Papiers")), ("letters", t("Letters", "Courrier"))):
        top = p.notes / old
        for path in sorted(f for f in top.rglob("*") if f.is_file()) if top.is_dir() else []:
            relative = path.relative_to(top)
            own = old == "letters" and len(relative.parts) == 1 and (path.name == "letters.toml" or path.suffix == ".txt")
            move(path, records / "letters" / relative if own else documents / folder / relative)
        for folder_left in sorted((d for d in top.rglob("*") if d.is_dir()), reverse=True) if top.is_dir() else []:
            folder_left.rmdir()
        if top.is_dir():
            top.rmdir()
    for list_file, prefix in ((records / "sioul-papers.toml", "papers/"), (records / "letters" / "letters.toml", "letters/")):
        if list_file.is_file():
            moment = datetime.fromtimestamp(list_file.stat().st_mtime).astimezone()
            p.write(list_file, list_file.read_text(encoding="utf-8").replace(f'file = "{prefix}', 'file = "'), moment)
    p.write(p.state / "storage.toml", f"moved = {int(unix(p.clock.now))}\nfrom = {toml_string(p.notes_at)}\ncleaned = 0\n")
    config = p.config / "config.toml"
    p.write(config, config.read_text(encoding="utf-8") + f"""
# This device's own folders for papers and letters (docs/papers.md): Sioul's lists are in its own folder.
[papers]
folder = {toml_string(documents_at + "/" + t("Papers", "Papiers"))}

[letters]
folder = {toml_string(documents_at + "/" + t("Letters", "Courrier"))}
""")


def extension_digest(*parts: str) -> str:
    """SHA-256 of parts, each preceded by its length (8 bytes, big-endian), as Sioul's
    `extensions::digest` makes the marks of what an extension brings."""
    h = hashlib.sha256()
    for part in parts:
        data = part.encode("utf-8")
        h.update(len(data).to_bytes(8, "big"))
        h.update(data)
    return h.hexdigest()


def item_mark(extension: str, item: str) -> str:
    """`extensions::item_mark`: the mark of a task an extension brought."""
    return f"{extension}.{extension_digest('tasks', extension)[:16]}.{extension_digest('item', extension, item)[:32]}@extensions.sioul"


def write_github(p: Profile):
    """The GitHub extension enabled and signed in on this device (its record; no file: the
    demo runs no extension), its first two sets of tasks in the list "GitHub" kept here,
    the other two not brought; two invented issues there as its door writes them: one it
    made, one Sioul's own connector made before and the door bound by its link."""
    c = p.clock
    read = unix(c.ago(hours=1))
    folder = p.data / "calendars" / "local" / "github"
    p.write(folder / "displayname", "GitHub")
    p.write(p.state / "dav" / "local" / "calendars" / "github.toml", 'components = ["VTODO"]\n')
    sets = [("assigned", t("Assigned to you", "Qui vous sont confiés"), 1, "local/github"), ("reviews", t("Reviews asked of you", "Relectures demandées"), 1, "local/github"),
            ("authored", t("Opened by you", "Ouverts par vous"), 3, ""), ("mentioned", t("Mentioning you", "Qui vous mentionnent"), 5, "")]
    record = [f"checked = {read}", "", "[[extension]]", "enabled = true", "signed_in = true", f"last_run = {read}", f"last_brought = {read}", "",
              "[extension.offer]", 'id = "github"', 'version = "0.1.0"', "interface = 1", 'name = { en = "GitHub", fr = "GitHub" }',
              'about = { en = "Your issues and pull requests on GitHub as tasks, read with a token that reads.", fr = "Vos tickets et pull requests GitHub en tâches, lus avec un jeton qui lit." }',
              'brings = ["tasks"]', 'hosts = ["api.github.com"]', 'credentials = ["token"]',
              'make_token = "https://github.com/settings/personal-access-tokens/new?name=Sioul"', 'file = "github-0.1.0.wasm"', 'sha256 = "' + "0" * 64 + '"']
    for sid, name, items, place in sets:
        record += ["", "[[extension.tasks]]", f"id = {toml_string(sid)}", f"name = {toml_string(name)}", f"items = {items}"]
        if place:
            record += [f"list = {toml_string(place)}", f"read = {read}"]
    p.write(p.state / "extensions.toml", "\n".join(record) + "\n")
    with (p.config / "config.toml").open("a", encoding="utf-8") as config:
        config.write('\n[extensions.lists]\n"github/assigned" = "local/github"\n"github/reviews" = "local/github"\n')

    def door_line(mark: str, word: str, set_id: str, labels, assigned, why: str, address: str) -> str:
        kept = {"set": extension_digest("contacts", "github", set_id)[:16], "wrote": {}, "labels": labels, "assigned": assigned, "why": why, "context": "octo--org/project", "address": address}
        return "X-SIOUL-EXTENSION-STATE:" + escape(f"{mark} {word} " + json.dumps(kept, separators=(",", ":"), ensure_ascii=False))

    made = c.at(c.day(-3), "10:00")
    first = "https://github.com/octo--org/project/issues/12"
    mark = item_mark("github", "octo--org/project#12")
    p.write(folder / f"github-{mark.split('.')[2].split('@')[0]}.ics", vcalendar([
        "BEGIN:VTODO", f"UID:{mark}", f"DTSTAMP:{utc(made)}", f"CREATED:{utc(made)}",
        f"SUMMARY:{escape(t('Crash when exporting a long gallery', 'Plantage à l’export d’une longue galerie'))}", "STATUS:NEEDS-ACTION",
        f"X-SIOUL-LINK;LINKREL=related;LABEL=octo--org/project;VALUE=URI:{first}", "CATEGORIES:Github", "X-SIOUL-AREA:WORK",
        f"X-SIOUL-EXTENSION:{mark}", door_line(mark, "open", "assigned", ["bug", "export"], ["octo--dev"], "assigned", first), "END:VTODO"]))
    second = "https://github.com/octo--org/project/pull/7"
    bound = item_mark("github", "octo--org/project#7")
    p.write(folder / "github-octo-project-7.ics", vcalendar([
        "BEGIN:VTODO", "UID:github:octo--org/project#7", f"DTSTAMP:{utc(made)}", f"CREATED:{utc(c.at(c.day(-20), '09:00'))}",
        f"SUMMARY:{escape(t('Faster thumbnails', 'Vignettes plus rapides'))}", "STATUS:NEEDS-ACTION", "X-SIOUL-GITHUB:open", "X-SIOUL-GITHUB-REASON:review_requested",
        f"X-SIOUL-LINK;LINKREL=related;LABEL=octo--org/project #7;VALUE=URI:{second}", "X-SIOUL-AREA:WORK",
        f"X-SIOUL-EXTENSION:{bound}", door_line(bound, "open", "reviews", ["performance"], ["octo--dev", "octo--reviewer"], "review", second), "END:VTODO"]))


def main():
    global LANG, W, ONGOING, DAYS_OFF, CONFLICT, SHORTFALL
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--into", required=True, type=Path, help="the profile's folder")
    parser.add_argument("--now", help="the moment the profile is made for, ISO 8601 with its offset (default: now)")
    parser.add_argument("--language", choices=("en", "fr"), default="en", help="the language of the life written, and of Sioul")
    parser.add_argument("--no-hours", action="store_true", help="leave the week's hours out: the Porch asks for them")
    parser.add_argument("--notes-at", help="where Sioul finds DIR/notes when it runs (default: DIR/notes)")
    parser.add_argument("--bulk", type=int, default=int(os.environ.get("SIOUL_DEMO_BULK") or 0),
                        help="that many invented messages more, over 20 folders of the two addresses: the mailbox measured on a large profile")
    parser.add_argument("--bulk-shape", choices=("light", "full"), default=os.environ.get("SIOUL_DEMO_BULK_SHAPE") or "light",
                        help="the bulk messages: light (four headers and one line, some 250 bytes) or full (a provider's headers, a text and an HTML body, a PDF on one in twenty: some 15 kB)")
    parser.add_argument("--bulk-tasks", type=int, default=int(os.environ.get("SIOUL_DEMO_BULK_TASKS") or 0), metavar="N",
                        help="N invented tasks more over the two lists of tasks, three in ten done (docs/benchmarks.md)")
    parser.add_argument("--bulk-contacts", type=int, default=int(os.environ.get("SIOUL_DEMO_BULK_CONTACTS") or 0), metavar="N",
                        help="N invented contacts more, the first 150 the bulk messages' senders")
    parser.add_argument("--bulk-notes", type=int, default=int(os.environ.get("SIOUL_DEMO_BULK_NOTES") or 0), metavar="N",
                        help="N invented notes more: a journal, reading notes, twelve projects' notes, ideas, linked to each other")
    parser.add_argument("--bulk-events", type=int, default=int(os.environ.get("SIOUL_DEMO_BULK_EVENTS") or 0), metavar="N",
                        help="N invented events more in the personal calendar, over the last two years and the next two months' evenings")
    # On by default (decision 51 of 26 November 2026): the demo shows Sioul as it is used, its filter at work.
    parser.add_argument("--spam", action=argparse.BooleanOptionalAction, default=os.environ.get("SIOUL_DEMO_SPAM", "1") != "0",
                        help="Sioul's own spam filter: a table made by hand, strangers' messages in its review queue; on unless --no-spam (or SIOUL_DEMO_SPAM=0)")
    parser.add_argument("--calls", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_CALLS")),
                        help="the calls a phone of yours screened, as the sharing brings them: the Porch lists those it declined (SIOUL_DEMO_CALLS=1 too)")
    parser.add_argument("--phone-messages", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_PHONE_MESSAGES")),
                        help="the messages a phone's notifications brought, as the sharing brings them, and their part on here (SIOUL_DEMO_PHONE_MESSAGES=1 too)")
    parser.add_argument("--stars", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_STARS")),
                        help="starred people both ways on, three people on Always through saying where each is starred (SIOUL_DEMO_STARS=1 too)")
    parser.add_argument("--texts", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_TEXTS")),
                        help="texts: the texts a phone read and those written here for it, as the part Texts brings them (SIOUL_DEMO_TEXTS=1 too)")
    parser.add_argument("--leave-spam", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_LEAVE_SPAM")),
                        help="two letters you said are spam, from proven senders offering one click (SIOUL_DEMO_LEAVE_SPAM=1 too)")
    parser.add_argument("--compose", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_COMPOSE")),
                        help="a message to answer on a phone's width: a long subject, replies to two addresses, a copy to a third (SIOUL_DEMO_COMPOSE=1 too)")
    parser.add_argument("--old-layout", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_OLD_LAYOUT")),
                        help="Sioul's lists left in the notes folder, as before they moved to its own folder (SIOUL_DEMO_OLD_LAYOUT=1 too)")
    parser.add_argument("--documents-at", help="where Sioul finds DIR/documents when it runs (default: beside the notes, Documents)")
    parser.add_argument("--old-projects", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_OLD_PROJECTS")),
                        help="the projects' file under its first name, sioul-cases.toml with [[case]], and the budgets' ties as sioul:case/: Settings offers to rename it (SIOUL_DEMO_OLD_PROJECTS=1 too)")
    parser.add_argument("--doses-asked", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_DOSES_ASKED")),
                        help="today's morning dose due while Sioul was closed, and its noon dose whose reminder could not be shown, both unanswered (SIOUL_DEMO_DOSES_ASKED=1 too)")
    parser.add_argument("--ongoing", nargs="?", const="1", default=os.environ.get("SIOUL_DEMO_ONGOING", ""),
                        help="events over several days: a month, an evening past midnight, a trip, five at once (SIOUL_DEMO_ONGOING=1 too);"
                             " --ongoing quiet (SIOUL_DEMO_ONGOING=quiet) sets aside the warnings for two events at once they make")
    parser.add_argument("--days-off", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_DAYS_OFF")),
                        help="a leave of three days from tomorrow, drawn once in the agenda (SIOUL_DEMO_DAYS_OFF=1 too)")
    parser.add_argument("--conflict", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_CONFLICT")),
                        help="a meeting its organizer moved onto an event of yours this afternoon: a conflict the Porch says (SIOUL_DEMO_CONFLICT=1 too)")
    parser.add_argument("--household", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_HOUSEHOLD")),
                        help="two of your people more for What reaches you's pictures: one held out by a restriction, one whose card is not here (SIOUL_DEMO_HOUSEHOLD=1 too)")
    parser.add_argument("--shortfall", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_SHORTFALL")),
                        help="the bank account keeping more than it holds: its next payment falls short (SIOUL_DEMO_SHORTFALL=1 too)")
    parser.add_argument("--extension", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_EXTENSION")),
                        help="an extension enabled here whose sign-in was refused, with its record and its log: its card's detail and Details… (SIOUL_DEMO_EXTENSION=1 too)")
    parser.add_argument("--github", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_GITHUB")),
                        help="the GitHub extension enabled, its sets of tasks in the list GitHub, two invented issues there")
    parser.add_argument("--first-day", action="store_true", default=bool(os.environ.get("SIOUL_DEMO_FIRST_DAY")),
                        help="the Porch's cards of the first days not answered yet: Join your other devices, the topics Sioul started (SIOUL_DEMO_FIRST_DAY=1 too)")
    parser.add_argument("--scenario", default=os.environ.get("SIOUL_DEMO_SCENARIO") or None, metavar="NAME",
                        help="a scenario of tests/life/ (a part of its file's name, or its path) written at its start in the list Home, "
                             "its dates moved to start today, and what to do moment by moment printed (SIOUL_DEMO_SCENARIO=NAME too)")
    args = parser.parse_args()
    ONGOING = args.ongoing
    DAYS_OFF = args.days_off
    CONFLICT = args.conflict
    SHORTFALL = args.shortfall
    LANG = args.language
    W = World()
    now = datetime.fromisoformat(args.now) if args.now else datetime.now().astimezone()
    if now.tzinfo is None:
        now = now.astimezone()
    root = args.into.resolve()
    prepare(root)
    clock = Clock(now)
    profile = Profile(root, clock, args.notes_at or str(root / "notes"), not args.no_hours)
    letters = leave_spam_mail(clock) if args.leave_spam else []
    mails = the_mail(clock) + (spam_mail(clock) if args.spam else []) + (compose_mail(clock) if args.compose else []) + letters
    write_config(profile)
    write_here(profile, args.phone_messages)
    if not args.first_day:
        write_view_flags(profile)
    write_mail(profile, mails)
    write_topics(profile, mails)
    write_rule_acts(profile, mails)
    moving_note(profile)
    if args.bulk:
        write_bulk(profile, args.bulk, args.bulk_shape)
    if args.spam:
        profile.write(profile.data / "spam" / "table.bin", spam_table(clock), clock.ago(hours=26))
        moved_log(profile, [m for m in mails if m.key == "moved"])
    if letters:
        leave_spam_log(profile, letters)
    write_contacts(profile)
    if args.calls:
        write_calls(profile)
    if args.extension:
        write_extension(profile)
    if args.phone_messages:
        write_phone_messages(profile)
    if args.texts:
        write_texts(profile)
    if args.stars:
        write_stars(profile)
    write_calendars(profile, mails)
    scenario = write_scenario(profile, args.scenario) if args.scenario else []
    write_notes(profile, mails)
    # A profile the size of years of use, for the benchmarks (docs/benchmarks.md).
    if args.bulk_tasks:
        write_bulk_tasks(profile, args.bulk_tasks)
    if args.bulk_contacts:
        write_bulk_contacts(profile, args.bulk_contacts)
    if args.bulk_events:
        write_bulk_events(profile, args.bulk_events)
    if args.bulk_notes:
        write_bulk_notes(profile, args.bulk_notes)
    if args.old_projects:
        as_written_before(profile)
    sessions = write_time(profile)
    write_invoices(profile, sessions)
    write_health(profile, args.doses_asked)
    write_weather(profile)
    if args.household:
        write_household(profile)
    write_site_news(profile)
    if args.github:
        write_github(profile)
    if not args.old_layout:
        move_lists(profile, args.documents_at or str(Path(profile.notes_at).parent / "Documents"))
    print(f"{root}: a demo profile for {clock.now.isoformat()}, in {'French' if LANG == 'fr' else 'English'}" + ("" if profile.hours else ", without hours"))
    for line in scenario:
        print(line)


if __name__ == "__main__":
    main()
