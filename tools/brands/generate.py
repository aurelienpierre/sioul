#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Makes Sioul's brand data for forged mail: crates/sioul-core/data/brands.json
(tools/brands/README.md, docs/words.md "Brands", docs/porch.md "Forged mail").

Run by hand before each release (docs/building.md, "The checks before a
release"), from the repository's root:

    python3 tools/brands/generate.py            # asks the sources, writes the file
    python3 tools/brands/generate.py --offline  # from the caches alone

It reads, in this order, and each later one never overrides an earlier one:
  1. Sioul's word packs (crates/sioul-core/data/words/international.toml and
     countries/*.toml): their brands, names, domains and everyday choices stand;
  2. Sioul's seeds (tools/brands/seeds/*.toml): names as written, domains as
     hints that public DNS must show sending mail;
  3. Phishpedia's phished brands (CC0) and Zenodo 8041387's (CC BY 4.0): a
     domain from Phishpedia alone is never kept, it needs a second source;
  4. Wikidata (CC0): the items whose official website is a brand's domain and
     whose name is the brand's; their names, countries, other websites, and the
     top-level domains they operate;
  5. the public-sector domains of DINUM (Licence Ouverte 2.0) and MISP's
     warning lists (CC0): corroboration, and the mailbox providers anyone uses;
  6. public DNS: MX, SPF, DMARC and BIMI records, the root's delegations, and
     the domains named by mark certificates (VMC) that BIMI records point to.
Nothing else: never PhishTank, Tranco, OpenPhish or APWG data.

Everything fetched is kept in a cache outside the repository (--cache, by
default $XDG_CACHE_HOME/sioul-brands or ~/.cache/sioul-brands), reused while
younger than --max-age days. It needs Python 3.11 or newer, dnspython and
cryptography (pip install dnspython cryptography), the French and American
English Hunspell dictionaries (hunspell-fr, hunspell-en-US), and the Public
Suffix List (publicsuffix-list, else it is downloaded).
"""

from __future__ import annotations

import argparse
import concurrent.futures
import csv
import datetime
import hashlib
import io
import json
import os
import pickle
import re
import sys
import time
import tomllib
import unicodedata
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
PACKS = REPO / "crates" / "sioul-core" / "data" / "words"
OUT = REPO / "crates" / "sioul-core" / "data" / "brands.json"
USER_AGENT = "Sioul brand data tool (https://github.com/aurelienpierre/sioul)"
FORMAT = 1

# The sources the file may be made from, as its `sources` block names them.
SOURCES = {
    "sioul": {"what": "Sioul's word packs and seeds (crates/sioul-core/data/words/, tools/brands/seeds/, tools/brands/esps.toml)", "licence": "GPL-3.0-or-later"},
    "wikidata": {"url": "https://query.wikidata.org/", "licence": "CC0-1.0"},
    "phishpedia": {"url": "https://github.com/lindsey98/Phishpedia", "licence": "CC0-1.0", "what": "the brands it targets and their domains (expand_targetlist, domain_map.pkl)"},
    "zenodo": {"url": "https://doi.org/10.5281/zenodo.8041387", "licence": "CC-BY-4.0", "attribution": "I Kadek Agus Ariesta Putra (2023), Phishing Website Dataset, version 1, brands.csv"},
    "dinum": {"url": "https://gitlab.adullact.net/dinum/noms-de-domaine-organismes-secteur-public", "licence": "Licence Ouverte 2.0", "attribution": "DINUM, liste des noms de domaine des organismes du secteur public"},
    "misp": {"url": "https://github.com/MISP/misp-warninglists", "licence": "CC0-1.0", "what": "the lists bank-website and personal-email-domains"},
    "dns": {"what": "MX, SPF, DMARC and BIMI records and the root zone's delegations, in public DNS", "licence": "facts"},
    "vmc": {"what": "the domains named by the Verified Mark Certificates that BIMI records point to (public, logged in Certificate Transparency)", "licence": "facts"},
}

# Where each download comes from, and its file in the cache.
PHISHPEDIA_MAP = "https://drive.usercontent.google.com/download?id=1qSdkSSoCYUkZMKs44Rup_1DPBxHnEKl1&export=download&confirm=t"
PHISHPEDIA_TARGETS = "https://drive.usercontent.google.com/download?id=1fr5ZxBKyDiNZ_1B6rRAfZbAHBBoUjZ7I&export=download&confirm=t"
ZENODO_BRANDS = "https://zenodo.org/records/8041387/files/brands.csv?download=1"
DINUM_DOMAINS = "https://gitlab.adullact.net/dinum/noms-de-domaine-organismes-secteur-public/-/raw/master/domains.csv"
MISP_LIST = "https://raw.githubusercontent.com/MISP/misp-warninglists/main/lists/{}/list.json"
PSL_URL = "https://publicsuffix.org/list/public_suffix_list.dat"

# What each source adds to a domain's confidence (0 to 1); sending mail adds 0.2,
# a strict DMARC policy 0.1.
WEIGHT = {"sioul": 0.5, "wikidata-tld": 0.5, "vmc": 0.5, "dinum": 0.4, "wikidata": 0.3, "misp-bank": 0.3, "seed": 0.2, "zenodo": 0.2, "phishpedia": 0.1}

# Words a company's legal name carries that its brand does not.
LEGAL = r"\b(inc|incorporated|plc|ltd|limited|llc|corp|corporation|co|company|group|groupe|holding|holdings|ag|sa|s\.a\.?|nv|bv|gmbh|spa|se|aktiengesellschaft)\b\.?"


class Failed(Exception):
    """A step that cannot go on: its sentence says why and what to try."""


# ---------------------------------------------------------------- small words

def log(*parts: object) -> None:
    print(*parts, file=sys.stderr, flush=True)


def fold(text: str) -> str:
    """Lowercase, accents aside."""
    return "".join(c for c in unicodedata.normalize("NFD", text) if not unicodedata.combining(c)).lower()


def compact(text: str) -> str:
    """Letters and digits alone, folded: "E.Leclerc" -> "eleclerc"."""
    return re.sub(r"[^a-z0-9]", "", fold(text))


def clean_name(name: str) -> str:
    """A target's raw name without its legal form or parentheses: "Twitter, Inc" -> "Twitter"."""
    name = re.sub(r"\(.*?\)", "", name.replace("_", " ").strip())
    name = re.sub(LEGAL, "", name, flags=re.I)
    return re.sub(r"\s+", " ", name).strip(" ,.-")


def same_name(label: str, name: str) -> bool:
    """Whether a Wikidata item's label names the brand called `name`: the same
    letters and digits, or the label held in the name when it has four or more
    ("Bing" in "ms bing", "Wells Fargo" in "Wells Fargo &"); never the name
    held in a longer label ("U.S. Bank" in "U.S. Bank Stadium" is another thing)."""
    x, y = compact(clean_name(label)), compact(clean_name(name))
    return bool(x and y) and (x == y or (len(x) >= 4 and x in y))


def norm_domain(domain: str) -> str:
    domain = (domain or "").strip().lower().rstrip(".")
    return domain[4:] if domain.startswith("www.") else domain


# ---------------------------------------------------------------- the cache and the network

class Cache:
    def __init__(self, root: Path, max_age_days: float, offline: bool):
        self.root = root
        self.max_age = max_age_days * 86400
        self.offline = offline

    def path(self, name: str) -> Path:
        return self.root / name

    def fresh(self, path: Path) -> bool:
        return path.exists() and (self.offline or time.time() - path.stat().st_mtime < self.max_age)

    def read_date(self, path: Path) -> str:
        return datetime.date.fromtimestamp(path.stat().st_mtime).isoformat()

    def fetch(self, url: str, name: str) -> Path:
        path = self.path(name)
        if self.fresh(path):
            return path
        if self.offline:
            raise Failed(f"{name} is not in the cache {self.root}, and --offline asks nothing of the network. Run once without --offline.")
        log(f"  downloading {url}")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(get(url))
        return path


def get(url: str, data: bytes | None = None, headers: dict | None = None, tries: int = 4) -> bytes:
    for attempt in range(tries):
        request = urllib.request.Request(url, data=data, headers={"User-Agent": USER_AGENT, **(headers or {})})
        try:
            with urllib.request.urlopen(request, timeout=120) as answer:
                return answer.read()
        except urllib.error.HTTPError as error:
            if error.code in (429, 500, 502, 503, 504) and attempt + 1 < tries:
                wait = int(error.headers.get("Retry-After", "10") or 10)
                log(f"  {url}: {error.code}, again in {wait} s")
                time.sleep(wait)
                continue
            raise Failed(f"{url} answered {error.code} {error.reason}. Try again later; the cache keeps what was read.") from error
        except (urllib.error.URLError, TimeoutError) as error:
            if attempt + 1 < tries:
                time.sleep(5)
                continue
            raise Failed(f"{url} cannot be reached: {error}. Check the network, or run with --offline from the cache.") from error
    raise Failed(f"{url}: no answer after {tries} tries.")


class RangeFile(io.RawIOBase):
    """A file on a server read by its byte ranges: zipfile reads a zip's list of
    files (its end) without downloading the whole archive."""

    def __init__(self, url: str):
        self.url = url
        self.pos = 0
        request = urllib.request.Request(url, method="HEAD", headers={"User-Agent": USER_AGENT})
        with urllib.request.urlopen(request, timeout=60) as answer:
            self.size = int(answer.headers["Content-Length"])

    def seekable(self) -> bool:
        return True

    def readable(self) -> bool:
        return True

    def tell(self) -> int:
        return self.pos

    def seek(self, offset: int, whence: int = 0) -> int:
        self.pos = {0: offset, 1: self.pos + offset, 2: self.size + offset}[whence]
        return self.pos

    def read(self, n: int = -1) -> bytes:
        end = self.size if n is None or n < 0 else min(self.size, self.pos + n)
        if end <= self.pos:
            return b""
        chunk = get(self.url, headers={"Range": f"bytes={self.pos}-{end - 1}"})
        self.pos += len(chunk)
        return chunk


class Refuse(pickle.Unpickler):
    """Reads a pickle of plain containers only: any class or function in it is refused."""

    def find_class(self, module: str, name: str):
        raise pickle.UnpicklingError(f"refused {module}.{name}: the domain map holds plain lists only")


# ---------------------------------------------------------------- the sources

def phishpedia(cache: Cache) -> dict[str, list[str]]:
    """Phishpedia's phished brands (its target list's folders), each with the domains its map gives."""
    names_file = cache.path("downloads/phishpedia/expand_targetlist-names.txt")
    if not cache.fresh(names_file):
        if cache.offline:
            raise Failed(f"{names_file} is not in the cache; run once without --offline.")
        log("  reading Phishpedia's target list from the end of its archive")
        with zipfile.ZipFile(io.BufferedReader(RangeFile(PHISHPEDIA_TARGETS), buffer_size=1 << 20)) as archive:
            names = sorted({n.split("/")[1] for n in archive.namelist() if n.count("/") >= 2 and not n.startswith("__MACOSX")})
        names_file.parent.mkdir(parents=True, exist_ok=True)
        names_file.write_text("\n".join(names) + "\n", encoding="utf-8")
    names = [line.strip() for line in names_file.read_text(encoding="utf-8").splitlines() if line.strip() and line.strip() != "__MACOSX"]
    raw = cache.fetch(PHISHPEDIA_MAP, "downloads/phishpedia/domain_map.pkl").read_bytes()
    domain_map = Refuse(io.BytesIO(raw)).load()
    if not isinstance(domain_map, dict):
        raise Failed("Phishpedia's domain_map.pkl is no longer a map of names to domains; read its project before using it again.")
    return {name: [d for d in domain_map.get(name, []) if isinstance(d, str)] for name in names}


def zenodo(cache: Cache) -> dict[str, list[str]]:
    path = cache.fetch(ZENODO_BRANDS, "downloads/zenodo8041387/brands.csv")
    rows = csv.DictReader(path.read_text(encoding="utf-8").splitlines())
    return {r["name"]: [urllib.parse.urlparse(r["website"]).hostname or ""] for r in rows if r.get("website")}


def dinum(cache: Cache) -> set[str]:
    path = cache.fetch(DINUM_DOMAINS, "downloads/adullact/domains.csv")
    return {norm_domain(r["name"]) for r in csv.DictReader(path.read_text(encoding="utf-8").splitlines())}


def misp(cache: Cache, name: str) -> tuple[set[str], object]:
    path = cache.fetch(MISP_LIST.format(name), f"downloads/misp/{name}.json")
    data = json.loads(path.read_text(encoding="utf-8"))
    return {d.lstrip(".").lower() for d in data["list"]}, data.get("version")


def dictionary(paths: list[str]) -> set[str]:
    words: set[str] = set()
    for path in paths:
        try:
            lines = Path(path).read_text(encoding="utf-8", errors="ignore").splitlines()
        except OSError as error:
            raise Failed(f"the dictionary {path} cannot be read ({error}). Install Hunspell's French and American English dictionaries (hunspell-fr, hunspell-en-US), or name them with --dictionaries.") from error
        words |= {fold(line.split("/")[0].strip()) for line in lines[1:] if line.split("/")[0].strip()}
    return words


class Suffixes:
    """The Public Suffix List, to tell a domain's registrable part."""

    def __init__(self, text: str):
        self.rules, self.wild, self.exceptions = set(), set(), set()
        for line in text.splitlines():
            line = line.strip()
            if not line or line.startswith("//"):
                continue
            rule = line.split()[0]
            rule = rule if rule.isascii() else rule.encode("idna").decode()
            if rule.startswith("!"):
                self.exceptions.add(rule[1:])
            elif rule.startswith("*."):
                self.wild.add(rule[2:])
            else:
                self.rules.add(rule)

    def registrable(self, domain: str) -> str | None:
        labels = domain.strip(".").lower().split(".")
        for at in range(len(labels)):
            candidate = ".".join(labels[at:])
            if candidate in self.exceptions:
                return candidate
            if candidate in self.rules or (at + 1 < len(labels) and ".".join(labels[at + 1:]) in self.wild):
                return ".".join(labels[at - 1:]) if at else None
        return ".".join(labels[-2:]) if len(labels) >= 2 else None


def suffixes(cache: Cache) -> Suffixes:
    system = Path("/usr/share/publicsuffix/public_suffix_list.dat")
    path = system if system.exists() else cache.fetch(PSL_URL, "downloads/public_suffix_list.dat")
    return Suffixes(path.read_text(encoding="utf-8"))


# ---------------------------------------------------------------- Wikidata

def sparql(cache: Cache, query: str) -> list[dict]:
    path = cache.path("wikidata/" + hashlib.sha1(query.encode()).hexdigest()[:16] + ".json")
    if cache.fresh(path):
        return json.loads(path.read_text(encoding="utf-8"))
    if cache.offline:
        raise Failed("a Wikidata answer is not in the cache; run once without --offline.")
    body = urllib.parse.urlencode({"query": query, "format": "json"}).encode()
    rows = json.loads(get("https://query.wikidata.org/sparql", data=body, headers={"Content-Type": "application/x-www-form-urlencoded", "Accept": "application/sparql-results+json"}))["results"]["bindings"]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(rows), encoding="utf-8")
    return rows


def items_by_website(cache: Cache, domains: list[str]) -> dict[str, set[str]]:
    """The Wikidata items whose official website (P856) is each domain's home page."""
    found: dict[str, set[str]] = {}
    for at in range(0, len(domains), 60):
        iris = [f"<{scheme}://{host}{slash}>" for d in domains[at:at + 60] if "." in d for scheme in ("https", "http") for host in (d, "www." + d) for slash in ("/", "")]
        if not iris:
            continue
        for row in sparql(cache, "SELECT ?item ?site WHERE { VALUES ?site { " + " ".join(iris) + " } ?item wdt:P856 ?site . }"):
            host = norm_domain(urllib.parse.urlparse(row["site"]["value"]).hostname or "")
            found.setdefault(host, set()).add(row["item"]["value"].rsplit("/", 1)[-1])
    return found


def items(cache: Cache, qids: list[str]) -> dict[str, dict]:
    """Each item's French and English names, its countries, its websites, its number of Wikipedia articles."""
    out: dict[str, dict] = {}
    for at in range(0, len(qids), 80):
        values = " ".join("wd:" + q for q in qids[at:at + 80])
        query = f"""SELECT ?item ?p ?v ?lang WHERE {{
  VALUES ?item {{ {values} }}
  {{ ?item rdfs:label ?v . BIND("label" AS ?p) BIND(LANG(?v) AS ?lang) FILTER(LANG(?v) IN ("fr","en")) }}
  UNION {{ ?item skos:altLabel ?v . BIND("alias" AS ?p) BIND(LANG(?v) AS ?lang) FILTER(LANG(?v) IN ("fr","en")) }}
  UNION {{ ?item wdt:P17/wdt:P297 ?v . BIND("country" AS ?p) }}
  UNION {{ ?item wdt:P856 ?v . BIND("site" AS ?p) }}
  UNION {{ ?item wikibase:sitelinks ?v . BIND("sitelinks" AS ?p) }}
}}"""
        for row in sparql(cache, query):
            item = out.setdefault(row["item"]["value"].rsplit("/", 1)[-1], {"labels": {}, "aliases": {}, "countries": set(), "sites": set(), "sitelinks": 0})
            kind, value = row["p"]["value"], row["v"]["value"]
            language = row.get("lang", {}).get("value", "")
            if kind in ("label", "alias"):
                item["labels" if kind == "label" else "aliases"].setdefault(language, set()).add(value)
            elif kind == "country":
                item["countries"].add(value.upper())
            elif kind == "site":
                host = urllib.parse.urlparse(value).hostname
                if host:
                    item["sites"].add(norm_domain(host))
            elif kind == "sitelinks":
                item["sitelinks"] = int(value)
    return out


# Wikidata's classes of given names: a given name, a male, a female and a unisex one.
GIVEN_NAMES = ("Q202444", "Q12308941", "Q11879590", "Q3409032")
# How many people Wikidata must know by a given name (P735) for it to be a
# first name people sign with: Alan 10,390, Lydia 2,668, Meta 521; Eni 38,
# Visa 19, Temu 5, Free 1 (read 14 December 2026). Wikidata holds a given-name
# item for nearly every word; the count tells the names people bear.
FIRST_NAME_PEOPLE = 200


def given_names(cache: Cache, names: list[str]) -> set[str]:
    """Which of these one-word names are first names people sign with, folded:
    a given name in Wikidata (an item of a given name's class labelled so in
    English, French or every language) borne by `FIRST_NAME_PEOPLE` people or
    more. A stranger signing "Lydia" or "Alan" is a person, no brand."""
    words = sorted({n for n in names if re.fullmatch(r"[^\W\d_]+", n)})
    classes = " ".join("wd:" + q for q in GIVEN_NAMES)
    candidates: set[str] = set()
    for at in range(0, len(words), 150):
        labels = " ".join(json.dumps(w) + "@" + language for w in words[at:at + 150] for language in ("en", "fr", "mul"))
        query = f"SELECT DISTINCT ?l WHERE {{ VALUES ?l {{ {labels} }} VALUES ?class {{ {classes} }} ?item rdfs:label ?l ; wdt:P31 ?class . }}"
        candidates |= {row["l"]["value"] for row in sparql(cache, query)}
    found: set[str] = set()
    for name in sorted(candidates):
        labels = " ".join(json.dumps(name) + "@" + language for language in ("en", "fr", "mul"))
        query = f"SELECT (COUNT(DISTINCT ?person) AS ?people) WHERE {{ VALUES ?l {{ {labels} }} VALUES ?class {{ {classes} }} ?item rdfs:label ?l ; wdt:P31 ?class . ?person wdt:P735 ?item . }}"
        rows = sparql(cache, query)
        if rows and int(rows[0]["people"]["value"]) >= FIRST_NAME_PEOPLE:
            found.add(fold(name))
    return found


def operated_tlds(cache: Cache, qids: list[str]) -> dict[str, set[str]]:
    """The top-level domains each item operates (P137) or owns (P127), by their label (".leclerc")."""
    out: dict[str, set[str]] = {}
    for at in range(0, len(qids), 200):
        values = " ".join("wd:" + q for q in qids[at:at + 200])
        query = f"""SELECT ?op ?l WHERE {{
  VALUES ?op {{ {values} }}
  {{ ?tld wdt:P137 ?op }} UNION {{ ?tld wdt:P127 ?op }}
  ?tld rdfs:label ?l . FILTER(LANG(?l) = "en" && STRSTARTS(?l, "."))
}}"""
        for row in sparql(cache, query):
            tld = row["l"]["value"][1:].strip().lower()
            if re.fullmatch(r"[a-z0-9-]+", tld):
                out.setdefault(row["op"]["value"].rsplit("/", 1)[-1], set()).add(tld)
    return out


# ---------------------------------------------------------------- public DNS

def dns_one(domain: str, today: str) -> dict:
    import dns.exception
    import dns.resolver

    resolver = dns.resolver.Resolver()
    resolver.lifetime, resolver.timeout = 8, 4
    info: dict = {"checked": today}

    def txt(name: str) -> list[str] | None:
        try:
            return [b"".join(r.strings).decode("utf-8", "replace") for r in resolver.resolve(name, "TXT")]
        except dns.resolver.NXDOMAIN:
            return None
        except (dns.resolver.NoAnswer, dns.resolver.NoNameservers, dns.exception.Timeout):
            return []

    if "." not in domain:
        # A top-level domain: delegated by the root, or not.
        try:
            info["ns"] = sorted(str(r.target).rstrip(".").lower() for r in resolver.resolve(domain + ".", "NS"))
        except dns.resolver.NXDOMAIN:
            info["nxdomain"] = True
        except (dns.resolver.NoAnswer, dns.resolver.NoNameservers, dns.exception.Timeout):
            info["ns"] = []
        return info
    try:
        info["mx"] = sorted(str(r.exchange).rstrip(".").lower() for r in resolver.resolve(domain, "MX"))
    except dns.resolver.NXDOMAIN:
        info["nxdomain"] = True
        return info
    except (dns.resolver.NoAnswer, dns.resolver.NoNameservers, dns.exception.Timeout):
        info["mx"] = []
    records = txt(domain)
    if records is None:
        info["nxdomain"] = True
        return info
    spf = [t for t in records if t.lower().startswith("v=spf1")]
    info["spf"] = spf[0] if spf else None
    dmarc = [t for t in (txt("_dmarc." + domain) or []) if t.lower().startswith("v=dmarc1")]
    if dmarc:
        policy = re.search(r"\bp=(\w+)", dmarc[0])
        info["dmarc"] = policy.group(1).lower() if policy else "none"
    bimi = [t for t in (txt("default._bimi." + domain) or []) if t.lower().startswith("v=bimi1")]
    if bimi:
        info["bimi"] = True
        certificate = re.search(r"\ba=([^;\s]+)", bimi[0])
        if certificate and certificate.group(1).startswith("https://"):
            info["bimi_a"] = certificate.group(1)
    return info


def dns_all(cache: Cache, domains: set[str], today: str) -> dict[str, dict]:
    try:
        import dns.resolver  # noqa: F401
    except ImportError as error:
        raise Failed("dnspython is missing: pip install dnspython") from error
    path = cache.path("dns.json")
    known = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    stale = lambda d: d not in known or (not cache.offline and (datetime.date.today() - datetime.date.fromisoformat(known[d].get("checked", "1970-01-01"))).days * 86400 >= cache.max_age)
    todo = sorted(d for d in domains if stale(d))
    if todo and cache.offline:
        raise Failed(f"{len(todo)} domains were never looked up in public DNS; run once without --offline.")
    log(f"  {len(todo)} domains to look up, {len(domains) - len(todo)} known")
    with concurrent.futures.ThreadPoolExecutor(24) as pool:
        for domain, info in zip(todo, pool.map(lambda d: dns_one(d, today), todo)):
            known[domain] = info
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(known, indent=0, sort_keys=True), encoding="utf-8")
    return {d: known[d] for d in domains if d in known}


def sends(info: dict | None) -> bool:
    """A domain that can send mail: an MX record, or an SPF record other than "v=spf1 -all" (which says it sends none)."""
    if not info or info.get("nxdomain"):
        return False
    spf = (info.get("spf") or "").lower().split()
    return bool(info.get("mx")) or (bool(spf) and spf != ["v=spf1", "-all"])


def sending_services(spf: str | None, esps: dict) -> list[str]:
    if not spf:
        return []
    hosts = [h.lower() for h in re.findall(r"(?:include|redirect)[:=]([^\s]+)", spf, re.I)]
    return sorted(name for name, service in esps.items() if any(pattern in host for host in hosts for pattern in service["spf"]))


def vmc_domains(cache: Cache, certificates: dict[str, str], psl: Suffixes, today: str) -> dict[str, list[str]]:
    """For each domain whose BIMI record names a mark certificate: the registrable domains that certificate names."""
    try:
        from cryptography import x509
    except ImportError as error:
        raise Failed("cryptography is missing: pip install cryptography") from error

    def one(url: str) -> dict:
        path = cache.path("vmc/" + hashlib.sha1(url.encode()).hexdigest()[:16] + ".pem")
        try:
            if not cache.fresh(path):
                if cache.offline:
                    return {}
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(get(url, tries=2))
            leaf = x509.load_pem_x509_certificates(path.read_bytes())[0]
            names = leaf.extensions.get_extension_for_class(x509.SubjectAlternativeName).value.get_values_for_type(x509.DNSName)
            return {"names": [norm_domain(n) for n in names], "until": leaf.not_valid_after_utc.date().isoformat()}
        except Exception as error:  # a certificate that does not read adds nothing
            return {"error": str(error)[:100]}

    urls = sorted(set(certificates.values()))
    log(f"  {len(urls)} mark certificates")
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        read = dict(zip(urls, pool.map(one, urls)))
    out = {}
    for domain, url in certificates.items():
        certificate = read.get(url, {})
        if certificate.get("names") and certificate.get("until", "") >= today:
            out[domain] = sorted({psl.registrable(n) or n for n in certificate["names"] if "*" not in n})
    return out


# ---------------------------------------------------------------- identities

class Identity:
    """One brand as the sources join it: its names, its domains and where each came from."""

    def __init__(self) -> None:
        self.names: list[str] = []
        self.everyday: set[str] = set()
        self.pack_names: set[str] = set()
        self.domains: dict[str, set[str]] = {}
        self.sources: set[str] = set()
        self.kind: str | None = None
        self.countries: set[str] = set()
        self.phished: set[str] = set()
        self.qids: set[str] = set()
        self.labels: dict[str, set[str]] = {}
        self.main_labels: set[str] = set()
        self.sitelinks = 0

    def add_name(self, name: str) -> None:
        name = name.strip()
        if name and compact(name) and not any(compact(n) == compact(name) for n in self.names):
            self.names.append(name)

    def named_by_sioul(self) -> bool:
        return bool(self.sources & {"sioul", "seed"})


class Identities:
    def __init__(self) -> None:
        self.all: list[Identity] = []
        self.by_domain: dict[str, list[Identity]] = {}

    def for_domains(self, domains: list[str], merge: bool = True, trusted_only: bool = False) -> Identity:
        """The identity that has one of these domains, else a new one. With
        `merge`, identities that share one are joined into one. With
        `trusted_only`, a domain counts only where a source other than
        Phishpedia gave it (Phishpedia's map is wrong for mail too often)."""
        found: list[Identity] = []
        for domain in domains:
            for identity in self.by_domain.get(domain, []):
                if trusted_only and identity.domains.get(domain, set()) <= {"phishpedia"}:
                    continue
                if identity not in found:
                    found.append(identity)
        if not found:
            identity = Identity()
            self.all.append(identity)
            return identity
        keep = found[0]
        for other in found[1:] if merge else []:
            for name in other.names:
                keep.add_name(name)
            keep.everyday |= other.everyday
            keep.pack_names |= other.pack_names
            for domain, given in other.domains.items():
                keep.domains.setdefault(domain, set()).update(given)
                self.by_domain[domain] = [keep if i is other else i for i in self.by_domain.get(domain, [])]
            keep.sources |= other.sources
            keep.countries |= other.countries
            keep.phished |= other.phished
            keep.kind = keep.kind or other.kind
            self.all.remove(other)
        return keep

    def attach(self, identity: Identity, domains: list[str], source: str) -> None:
        for domain in map(norm_domain, domains):
            # A domain with no dot is a top-level domain: only a brand's own,
            # as Sioul's packs and seeds give it or Wikidata's operator does.
            if not domain or ("." not in domain and source not in ("sioul", "seed", "wikidata-tld")):
                continue
            identity.domains.setdefault(domain, set()).add(source)
            holders = self.by_domain.setdefault(domain, [])
            if identity not in holders:
                holders.append(identity)


def read_packs() -> dict:
    """Sioul's word packs: each brand with its domains and country ("*" for the international pack), the everyday names, the shared providers."""
    brands, everyday, shared = [], set(), set()
    files = [(PACKS / "international.toml", "*")] + [(p, p.stem.upper()) for p in sorted((PACKS / "countries").glob("*.toml"))]
    for path, country in files:
        pack = tomllib.loads(path.read_text(encoding="utf-8")).get("brands", {})
        brands += [(name, domains, country) for name, domains in pack.get("brands", {}).items()]
        everyday |= {fold(n) for n in pack.get("everyday", [])}
        shared |= {d.lower() for d in pack.get("shared", [])}
    return {"brands": brands, "everyday": everyday, "shared": shared}


def read_seeds() -> list[tuple[list[str], list[str], str, str]]:
    """Sioul's seeds: (names, domain hints, kind, country), "*" for the international file."""
    seeds = []
    for path in sorted((HERE / "seeds").glob("*.toml")):
        country = "*" if path.stem == "international" else path.stem.upper()
        for kind, table in tomllib.loads(path.read_text(encoding="utf-8")).items():
            for key, hints in table.items():
                seeds.append((key.split("|"), [norm_domain(d) for d in hints], kind, country))
    return seeds


def join(packs: dict, seeds: list, targets: dict[str, dict[str, list[str]]]) -> Identities:
    """The identities, from the packs first, then the seeds, then the phished brands."""
    joined = Identities()
    for name, domains, country in packs["brands"]:
        domains = [norm_domain(d) for d in domains]
        identity = joined.for_domains(domains)
        identity.add_name(name)
        identity.pack_names.add(name)
        identity.sources.add("sioul")
        identity.phished.add("sioul")
        identity.countries.add(country)
        if fold(name) in packs["everyday"]:
            identity.everyday.add(name)
        joined.attach(identity, domains, "sioul")
    for names, hints, kind, country in seeds:
        # A seed joins the identity of its first domain, or of a domain a pack
        # gives a brand: a sub-brand writing from its parent's domain is that
        # brand ("RED by SFR" with sfr.fr, "Sosh" with orange.fr), so that its
        # names travel with all the brand's domains. Its other hints may be a
        # partner's (a bank's card service), never a reason to merge.
        packs_say = [h for h in hints[1:] if any("sioul" in i.domains.get(h, set()) for i in joined.by_domain.get(h, []))]
        identity = joined.for_domains(hints[:1] + packs_say)
        for name in names:
            identity.add_name(name)
        identity.sources.add("seed")
        identity.kind = identity.kind or kind
        identity.countries.add(country)
        joined.attach(identity, hints, "seed")
    for source, table in targets.items():
        for name, domains in table.items():
            domains = [norm_domain(d) for d in domains if d]
            if not domains:
                continue
            # The same brand phished under the same name in two sources ("eBay"
            # at befr.ebay.be and at ebay.com) is one identity.
            same = [i for i in joined.all if not i.named_by_sioul() and compact(getattr(i, "raw_name", "")) == compact(clean_name(name))]
            identity = same[0] if same else joined.for_domains(domains, merge=False, trusted_only=source == "phishpedia")
            identity.sources.add(source)
            identity.phished.add(source)
            if not identity.names and not getattr(identity, "raw_name", ""):
                identity.raw_name = clean_name(name)  # type: ignore[attr-defined]
            joined.attach(identity, domains, source)
    return joined


def enrich_with_wikidata(cache: Cache, joined: Identities) -> None:
    """Each identity's Wikidata items: those whose official website is one of
    its domains and whose name is its name too: a domain map's error, or a
    subsidiary that gives its parent's website, never brings another item's
    names and websites."""
    domains = sorted({d for i in joined.all for d in i.domains if "." in d})
    by_site = items_by_website(cache, domains)
    candidates = {i: {q for d in i.domains for q in by_site.get(d, set())} for i in joined.all}
    known = items(cache, sorted({q for qs in candidates.values() for q in qs}))
    for identity, qids in candidates.items():
        own_names = identity.names or [getattr(identity, "raw_name", "")]
        for qid in sorted(qids):
            item = known.get(qid)
            if not item:
                continue
            names = {n for ls in list(item["labels"].values()) + list(item["aliases"].values()) for n in ls}
            if not any(same_name(n, own) for n in names for own in own_names if own):
                continue
            identity.qids.add(qid)
            identity.sitelinks = max(identity.sitelinks, item["sitelinks"])
            for language in ("fr", "en"):
                identity.labels.setdefault(language, set()).update(item["labels"].get(language, set()) | item["aliases"].get(language, set()))
                identity.main_labels |= item["labels"].get(language, set())
            identity.countries |= item["countries"]
            for site in item["sites"]:
                joined.attach(identity, [site], "wikidata")
            for domain in identity.domains:
                if domain in item["sites"]:
                    identity.domains[domain].add("wikidata")
        if identity.qids:
            identity.sources.add("wikidata")
        if not identity.names:
            # A phished brand Sioul did not name: the shortest of its items' own
            # names (never an alias) that is the target's name or held in it
            # ("HSBC" for "HSBC Bank", "Yahoo" for "Yahoo!"), then the target's
            # own; never Wikidata's other names, which are no claim.
            raw = getattr(identity, "raw_name", "")
            fitting = sorted((clean_name(n) for n in identity.main_labels if same_name(n, raw)), key=lambda n: (len(n), n))
            for name in fitting[:1] + [raw]:
                identity.add_name(name)
    # Top-level domains of a brand: operated or owned by its item, named as the brand.
    tlds = operated_tlds(cache, sorted({q for i in joined.all for q in i.qids}))
    for identity in joined.all:
        names = {compact(n) for n in identity.names} | {compact(n) for ls in identity.labels.values() for n in ls}
        for qid in identity.qids:
            joined.attach(identity, sorted(t for t in tlds.get(qid, set()) if t in names), "wikidata-tld")


# ---------------------------------------------------------------- the file

def emit(joined: Identities, dns_info: dict, esps: dict, words: set[str], shared: set[str], read: dict[str, str], versions: dict, first_names: frozenset[str] = frozenset()) -> dict:
    brands = []
    used: set[str] = set()
    for identity in joined.all:
        kept: dict[str, dict] = {}
        for domain, given in sorted(identity.domains.items()):
            info = dns_info.get(domain, {})
            if info.get("nxdomain"):
                continue
            if "." not in domain:
                # A brand's own top-level domain: every name under it is the
                # brand's. Kept when the root delegates it and Sioul's pack or
                # Wikidata's operator names it; it sends when a domain of the
                # brand under it does.
                if not info.get("ns") or not (given & {"sioul", "wikidata-tld"}):
                    continue
                under = [d for d in identity.domains if d.endswith("." + domain)]
                confidence = min(1.0, sum(WEIGHT.get(s, 0) for s in given) + 0.2)
                kept[domain] = {"domain": domain, "tld": True, "sends": any(sends(dns_info.get(d)) for d in under), "sources": sorted(given | {"dns"}), "confidence": round(confidence, 2)}
                continue
            ok = sends(info)
            # Phishpedia alone is never enough; a hint or a target needs to send mail.
            if given <= {"phishpedia"} or (not ok and given <= {"seed", "phishpedia", "zenodo"}):
                continue
            confidence = min(1.0, sum(WEIGHT.get(s, 0) for s in given) + (0.2 if ok else 0) + (0.1 if info.get("dmarc") in ("quarantine", "reject") else 0))
            entry = {"domain": domain, "sends": ok, "sources": sorted(given | ({"dns"} if ok else set())), "confidence": round(confidence, 2)}
            if info.get("dmarc"):
                entry["dmarc"] = info["dmarc"]
            if info.get("bimi"):
                entry["bimi"] = True
            services = sending_services(info.get("spf"), esps)
            if services:
                entry["esps"] = services
            kept[domain] = entry
        # A domain under another kept one adds nothing: the detector counts a sender below a brand's domain as the brand's.
        domains = [e for d, e in kept.items() if not any(d.endswith("." + other) for other in kept if other != d)]
        if not domains:
            continue
        # Each name claims one brand: the first identity to bring it keeps it.
        names = [n for n in identity.names if len(compact(n)) >= 3 and compact(n) not in used]
        if not names:
            continue
        used.update(compact(n) for n in names)
        best = max((e["confidence"] for e in domains if e["sends"]), default=0)
        corroborated = bool(identity.sources - {"seed"}) and bool(identity.sources & {"sioul", "seed", "zenodo", "wikidata"})
        if "sioul" in identity.sources or (best >= 0.6 and corroborated):
            confidence = "high"
        elif best >= 0.4:
            confidence = "medium"
        else:
            confidence = "low"

        def everyday(name: str) -> bool:
            if name in identity.pack_names:
                return name in identity.everyday  # the pack's own choice stands
            parts = [fold(w) for w in re.split(r"[^\w]+", name) if w]
            return bool(parts) and (all(w in words for w in parts) or len("".join(parts)) <= 3)

        brand = {
            "id": re.sub(r"[^a-z0-9]+", "-", fold(names[0])).strip("-"),
            "claim_names": names,
            "everyday_names": [n for n in names if everyday(n)],
            # A given name too ("Alan", "Lydia"): never claimed standing alone, a person signs so.
            "first_names": [n for n in names if n not in identity.pack_names and fold(n) in first_names],
            "names": {language: sorted(identity.labels[language])[:8] for language in ("en", "fr") if identity.labels.get(language)},
            "kind": identity.kind,
            "countries": sorted(c for c in identity.countries if c != "*"),
            "worldwide": "*" in identity.countries or identity.sitelinks >= 60 or {"phishpedia", "zenodo"} <= identity.phished,
            "wikidata": sorted(identity.qids)[:5],
            "domains": domains,
            "phished_in": sorted(identity.phished),
            "sources": sorted(identity.sources | {"dns"}),
            "confidence": confidence,
        }
        if not brand["kind"]:
            del brand["kind"]
        brands.append(brand)
    brands.sort(key=lambda b: b["id"])
    sources = {}
    for key, source in SOURCES.items():
        sources[key] = {**source, "read": read.get(key, "")}
    sources["misp"]["versions"] = versions
    return {
        "format": FORMAT,
        "generated": datetime.date.today().isoformat(),
        "generator": "tools/brands/generate.py",
        "licence": "Part of Sioul, GPL-3.0-or-later. Its facts come from the sources below, each under its licence: CC0 (Wikidata, Phishpedia, MISP), CC BY 4.0 (Zenodo 8041387, attributed below) and Licence Ouverte 2.0 (DINUM, attributed below), with public DNS.",
        "sources": sources,
        "shared": sorted(shared),
        "brands": brands,
    }


def write(data: dict, path: Path) -> None:
    """One brand a line: a change in one brand is one line of the diff."""
    head = {k: v for k, v in data.items() if k != "brands"}
    text = json.dumps(head, ensure_ascii=False, indent=1)[:-2]
    lines = ",\n".join("  " + json.dumps(b, ensure_ascii=False, separators=(",", ":")) for b in data["brands"])
    path.write_text(text + ',\n "brands": [\n' + lines + "\n ]\n}\n", encoding="utf-8")


# ---------------------------------------------------------------- the steps

def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    default_cache = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "sioul-brands"
    parser.add_argument("--cache", type=Path, default=default_cache, help=f"where downloads and answers are kept (default {default_cache})")
    parser.add_argument("--max-age", type=float, default=7, help="days a cached answer is reused (default 7)")
    parser.add_argument("--offline", action="store_true", help="use the cache alone, ask nothing of the network")
    parser.add_argument("--out", type=Path, default=OUT, help=f"the file written (default {OUT.relative_to(REPO)})")
    parser.add_argument("--dictionaries", nargs="+", default=["/usr/share/hunspell/fr_FR.dic", "/usr/share/hunspell/en_US.dic"], help="Hunspell dictionaries: a name whose every word is in them is an everyday one")
    args = parser.parse_args()
    cache_root = args.cache.expanduser().resolve()
    if cache_root == REPO or REPO in cache_root.parents:
        print(f"The cache {cache_root} is inside the repository: downloads never go there. Choose another --cache.", file=sys.stderr)
        return 2
    cache = Cache(cache_root, args.max_age, args.offline)
    today = datetime.date.today().isoformat()
    steps = ["read Sioul's packs and seeds", "read the phished brands and the lists", "join the identities", "ask Wikidata", "ask public DNS and read the mark certificates", "write the file"]
    state: dict = {}

    def step(number: int, run) -> None:
        print(f"step {number}/{len(steps)}: {steps[number - 1]}", file=sys.stderr, flush=True)
        try:
            run()
        except Failed as error:
            raise SystemExit(f"step {number}/{len(steps)} ({steps[number - 1]}) failed: {error}")
        except Exception as error:
            raise SystemExit(f"step {number}/{len(steps)} ({steps[number - 1]}) failed: {type(error).__name__}: {error}. Run it again; if it fails the same way, the source may have changed its format.")

    def one() -> None:
        state["packs"] = read_packs()
        state["seeds"] = read_seeds()
        state["esps"] = tomllib.loads((HERE / "esps.toml").read_text(encoding="utf-8"))["esp"]
        state["words"] = dictionary(args.dictionaries)
        log(f"  {len(state['packs']['brands'])} brands of the packs, {len(state['seeds'])} seeds")

    def two() -> None:
        state["targets"] = {"phishpedia": phishpedia(cache), "zenodo": zenodo(cache)}
        state["dinum"] = dinum(cache)
        state["banks"], bank_version = misp(cache, "bank-website")
        state["personal"], personal_version = misp(cache, "personal-email-domains")
        state["versions"] = {"bank-website": bank_version, "personal-email-domains": personal_version}
        state["psl"] = suffixes(cache)
        read = lambda name: cache.read_date(cache.path(name))
        state["read"] = {"sioul": today, "phishpedia": read("downloads/phishpedia/domain_map.pkl"), "zenodo": read("downloads/zenodo8041387/brands.csv"), "dinum": read("downloads/adullact/domains.csv"), "misp": read("downloads/misp/bank-website.json")}
        log(f"  {sum(len(t) for t in state['targets'].values())} phished brands, {len(state['dinum'])} public-sector domains, {len(state['banks'])} bank domains")

    def three() -> None:
        state["joined"] = join(state["packs"], state["seeds"], state["targets"])
        log(f"  {len(state['joined'].all)} identities")

    def four() -> None:
        enrich_with_wikidata(cache, state["joined"])
        state["first_names"] = frozenset(given_names(cache, [n for i in state["joined"].all for n in i.names]))
        log(f"  {len(state['first_names'])} names of brands are given names too")
        state["read"]["wikidata"] = today if not cache.offline else state["read"]["sioul"]
        for identity in state["joined"].all:
            for domain, given in identity.domains.items():
                if domain in state["dinum"]:
                    given.add("dinum")
                if domain in state["banks"]:
                    given.add("misp-bank")

    def five() -> None:
        joined = state["joined"]
        info = dns_all(cache, {d for i in joined.all for d in i.domains}, today)
        marks = vmc_domains(cache, {d: v["bimi_a"] for d, v in info.items() if v.get("bimi_a")}, state["psl"], today)
        for identity in joined.all:
            for domain in list(identity.domains):
                joined.attach(identity, marks.get(domain, []), "vmc")
        info.update(dns_all(cache, {d for i in joined.all for d in i.domains} - set(info), today))
        state["dns"] = info
        state["read"]["dns"] = state["read"]["vmc"] = today

    def six() -> None:
        shared = state["packs"]["shared"] | {d for d in state["personal"] if "." in d}
        data = emit(state["joined"], state["dns"], state["esps"], state["words"], shared, state["read"], state["versions"], state["first_names"])
        args.out.parent.mkdir(parents=True, exist_ok=True)
        write(data, args.out)
        high = sum(1 for b in data["brands"] if b["confidence"] == "high")
        log(f"  wrote {args.out}: {len(data['brands'])} brands ({high} of high confidence), {args.out.stat().st_size // 1024} KiB")

    for number, run in enumerate([one, two, three, four, five, six], start=1):
        step(number, run)
    return 0


if __name__ == "__main__":
    sys.exit(main())
