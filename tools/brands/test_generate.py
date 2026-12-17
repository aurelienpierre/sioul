#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre

"""Tests of the brand data's generator (tools/brands/generate.py) and of the
file it made (crates/sioul-core/data/brands.json). Standard library only,
no network: CI runs it beside the word packs' check.

    python3 tools/brands/test_generate.py
"""

import json
import sys
import tomllib
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate as G  # noqa: E402

SHIPPED = G.OUT
# The bound the shipped file stays under (tools/brands/README.md, "The file").
MOST_BYTES = 512 * 1024
NEVER = ("phishtank", "tranco", "openphish", "apwg")


def identity(names, domains, sources=("seed",), pack=False, everyday=()):
    i = G.Identity()
    for n in names:
        i.add_name(n)
    if pack:
        i.pack_names |= set(names)
    i.everyday |= set(everyday)
    i.sources |= set(sources)
    for d, given in domains.items():
        i.domains[d] = set(given)
    return i


def emitted(identities, dns, words=frozenset(), first_names=frozenset()):
    joined = G.Identities()
    joined.all = list(identities)
    return G.emit(joined, dns, {}, set(words), set(), {}, {}, frozenset(first_names))["brands"]


SENDS = {"mx": ["mx.example"], "spf": "v=spf1 mx -all", "dmarc": "reject"}


class Names(unittest.TestCase):
    def test_a_label_names_the_brand_only_when_held_in_its_name(self):
        self.assertTrue(G.same_name("eBay Inc.", "eBay"))
        self.assertTrue(G.same_name("HSBC", "HSBC Bank"))
        self.assertTrue(G.same_name("Bing", "ms bing"))
        # A longer label is another thing: the stadium is not the bank.
        self.assertFalse(G.same_name("U.S. Bank Stadium", "U.S. Bank"))
        self.assertFalse(G.same_name("Royaume-Uni", "UniCredit Bank"))
        # Three letters held in a name are no name of it.
        self.assertFalse(G.same_name("CAF", "Charities Aid Foundation"))

    def test_legal_forms_are_not_the_brand(self):
        self.assertEqual(G.clean_name("Twitter, Inc"), "Twitter")
        self.assertEqual(G.clean_name("Snap Inc."), "Snap")
        self.assertEqual(G.compact("E.Leclerc"), "eleclerc")


class Suffixes(unittest.TestCase):
    def test_the_registrable_domain(self):
        psl = G.Suffixes("com\nfr\ngouv.fr\nleclerc\n*.ck\n!www.ck\n")
        self.assertEqual(psl.registrable("mail.exemple.com"), "exemple.com")
        self.assertEqual(psl.registrable("dgfip.finances.gouv.fr"), "finances.gouv.fr")
        self.assertEqual(psl.registrable("serviceclients.leclerc"), "serviceclients.leclerc")
        self.assertEqual(psl.registrable("a.b.ck"), "a.b.ck")
        self.assertEqual(psl.registrable("www.ck"), "www.ck")
        self.assertIsNone(psl.registrable("gouv.fr"))


class Emit(unittest.TestCase):
    def test_a_brand_top_level_domain_is_kept_when_delegated_and_named(self):
        dns = {"exemple": {"ns": ["a.nic.exemple"]}, "shop.exemple": SENDS, "other": {"ns": ["a.nic.other"]}}
        brand = emitted([identity(["Exemple"], {"exemple": {"wikidata-tld"}, "shop.exemple": {"wikidata"}, "other": {"seed"}}, ("seed", "wikidata"))], dns)[0]
        tlds = [d for d in brand["domains"] if d.get("tld")]
        self.assertEqual([d["domain"] for d in tlds], ["exemple"])
        self.assertTrue(tlds[0]["sends"], "a domain of the brand under it sends")
        # A domain under the brand's top-level domain adds nothing.
        self.assertNotIn("shop.exemple", [d["domain"] for d in brand["domains"]])

    def test_a_top_level_domain_the_root_does_not_delegate_is_dropped(self):
        brands = emitted([identity(["Exemple"], {"exemple": {"wikidata-tld"}, "exemple.com": {"seed"}})], {"exemple": {"nxdomain": True}, "exemple.com": SENDS})
        self.assertEqual([d["domain"] for d in brands[0]["domains"]], ["exemple.com"])

    def test_phishpedia_alone_is_never_enough(self):
        brands = emitted([identity(["Banque Exemple"], {"wrong-host.example": {"phishpedia"}}, ("phishpedia",))], {"wrong-host.example": SENDS})
        self.assertEqual(brands, [])

    def test_a_hint_that_sends_no_mail_is_dropped(self):
        quiet = {"mx": [], "spf": "v=spf1 -all"}
        brands = emitted([identity(["Exemple"], {"exemple.example": {"seed"}, "parked.example": {"seed"}})], {"exemple.example": SENDS, "parked.example": quiet})
        self.assertEqual([d["domain"] for d in brands[0]["domains"]], ["exemple.example"])

    def test_confidence(self):
        pack = emitted([identity(["Exemple"], {"exemple.example": {"sioul"}}, ("sioul",), pack=True)], {"exemple.example": {"mx": []}})[0]
        self.assertEqual(pack["confidence"], "high", "a pack's brand is high whatever its DNS says")
        seed_only = emitted([identity(["Exemple"], {"exemple.example": {"seed"}})], {"exemple.example": SENDS})[0]
        self.assertEqual(seed_only["confidence"], "medium", "a seed alone marks, never moves")
        corroborated = emitted([identity(["Exemple"], {"exemple.example": {"seed", "wikidata"}}, ("seed", "wikidata"))], {"exemple.example": SENDS})[0]
        self.assertEqual(corroborated["confidence"], "high")

    def test_everyday_names(self):
        words = {"orange", "action", "county"}
        brands = emitted(
            [
                identity(["Orange"], {"orange.example": {"sioul"}}, ("sioul",), pack=True, everyday=["Orange"]),
                identity(["Action"], {"action.example": {"seed"}}),
                identity(["Exemplor"], {"exemplor.example": {"seed"}}),
                identity(["MMA"], {"mma.example": {"seed"}}),
                identity(["Banque Exemple"], {"banque.example": {"sioul"}}, ("sioul",), pack=True),
            ],
            {d: SENDS for d in ["orange.example", "action.example", "exemplor.example", "mma.example", "banque.example"]},
            words,
        )
        everyday = {b["claim_names"][0]: bool(b["everyday_names"]) for b in brands}
        self.assertEqual(everyday, {"Orange": True, "Action": True, "Exemplor": False, "MMA": True, "Banque Exemple": False})

    def test_first_names_are_said_but_never_a_pack_s(self):
        brands = emitted(
            [identity(["Lydia"], {"lydia.example": {"seed"}}), identity(["Alan"], {"alan.example": {"sioul"}}, ("sioul",), pack=True)],
            {"lydia.example": SENDS, "alan.example": SENDS},
            first_names={"lydia", "alan"},
        )
        said = {b["claim_names"][0]: b["first_names"] for b in brands}
        self.assertEqual(said, {"Lydia": ["Lydia"], "Alan": []}, "a pack's name keeps the pack's choice")

    def test_a_name_claims_one_brand(self):
        brands = emitted([identity(["Exemple"], {"a.example": {"seed"}}), identity(["EXEMPLE", "Autre"], {"b.example": {"seed"}})], {"a.example": SENDS, "b.example": SENDS})
        self.assertEqual([b["claim_names"] for b in brands], [["Autre"], ["Exemple"]])


class Join(unittest.TestCase):
    def test_a_phished_brand_named_twice_is_one_and_phishpedia_never_merges(self):
        packs = {"brands": [("Exemple", ["exemple.example"], "*")], "everyday": set(), "shared": set()}
        targets = {
            "phishpedia": {"Shop Exemple": ["mail.newspaper.example"], "Newspaper": ["mail.newspaper.example"], "Exemple": ["exemple.example"]},
            "zenodo": {"Shop Exemple Inc.": ["shop.example"]},
        }
        joined = G.join(packs, [], targets)
        shop = [i for i in joined.all if getattr(i, "raw_name", "") == "Shop Exemple"]
        # A sub-brand's seed naming its parent's pack domain joins the parent (review 2, SF4).
        sub = G.join(packs, [(["Exemple Mobile"], ["exemple-mobile.example", "exemple.example"], "telecom", "FR"), (["Partenaire"], ["partenaire.example", "cartes.example"], "bank", "FR")], {})
        parent = [i for i in sub.all if "Exemple" in i.names][0]
        self.assertIn("Exemple Mobile", parent.names)
        self.assertIn("exemple-mobile.example", parent.domains)
        self.assertEqual(len([i for i in sub.all if "Partenaire" in i.names]), 1, "a hint no pack gives merges nothing")
        self.assertEqual(len(shop), 1)
        self.assertEqual(set(shop[0].domains), {"mail.newspaper.example", "shop.example"})
        newspaper = [i for i in joined.all if getattr(i, "raw_name", "") == "Newspaper"]
        self.assertEqual(len(newspaper), 1, "a Phishpedia domain joins no other phished brand")
        pack = [i for i in joined.all if "Exemple" in i.names][0]
        self.assertIn("phishpedia", pack.domains["exemple.example"], "a target on a pack's domain joins the pack's brand")


class Shipped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = SHIPPED.read_text(encoding="utf-8")
        cls.data = json.loads(cls.text)

    def test_its_size_stays_under_the_bound(self):
        self.assertLess(len(self.text.encode("utf-8")), MOST_BYTES)

    def test_its_shape(self):
        self.assertEqual(self.data["format"], 1)
        for brand in self.data["brands"]:
            self.assertTrue(brand["claim_names"] and brand["domains"], brand["id"])
            self.assertIn(brand["confidence"], ("high", "medium", "low"))
            self.assertTrue(set(brand["everyday_names"]) <= set(brand["claim_names"]), brand["id"])
            self.assertTrue(set(brand["first_names"]) <= set(brand["claim_names"]), brand["id"])
            for name in brand["claim_names"]:
                self.assertFalse(":" in name or "," in name, f"{name}: the Words tab reads a colon and commas in a chip")
            for domain in brand["domains"]:
                self.assertEqual(domain["domain"], domain["domain"].strip().lower())
        names = [G.compact(n) for b in self.data["brands"] for n in b["claim_names"]]
        self.assertEqual(len(names), len(set(names)), "a name claims one brand")

    def test_its_sources_are_shippable_and_attributed(self):
        lowered = self.text.lower()
        for word in NEVER:
            self.assertNotIn(word, lowered)
        sources = self.data["sources"]
        self.assertEqual(set(sources), set(G.SOURCES))
        for key, source in sources.items():
            self.assertTrue(source.get("licence") and source.get("read"), key)
        self.assertIn("Putra", sources["zenodo"]["attribution"])
        self.assertIn("DINUM", sources["dinum"]["attribution"])
        for brand in self.data["brands"]:
            for domain in brand["domains"]:
                self.assertFalse(set(domain["sources"]) <= {"phishpedia", "dns"}, f"{brand['id']}: {domain['domain']} from Phishpedia alone")

    def test_every_pack_brand_is_there_and_high(self):
        claimed = {G.compact(n): b for b in self.data["brands"] for n in b["claim_names"]}
        for path in [G.PACKS / "international.toml", *sorted((G.PACKS / "countries").glob("*.toml"))]:
            for name in tomllib.loads(path.read_text(encoding="utf-8")).get("brands", {}).get("brands", {}):
                brand = claimed.get(G.compact(name))
                self.assertIsNotNone(brand, name)
                self.assertEqual(brand["confidence"], "high", name)

    def test_sub_brands_and_first_names(self):
        sfr = [b for b in self.data["brands"] if "SFR" in b["claim_names"]][0]
        self.assertIn("RED by SFR", sfr["claim_names"])
        self.assertIn("red-by-sfr.fr", [d["domain"] for d in sfr["domains"]])
        first = {n for b in self.data["brands"] for n in b["first_names"]}
        self.assertTrue({"Alan", "Lydia"} <= first, first)
        self.assertFalse(first & {"Temu", "Free", "Visa"}, "a word Wikidata knows as a given name of a few people is no first name")

    def test_a_brand_top_level_domain_is_there(self):
        leclerc = [b for b in self.data["brands"] if "Leclerc" in b["claim_names"]]
        self.assertEqual(len(leclerc), 1)
        self.assertIn({"domain": "leclerc", "tld": True}, [{"domain": d["domain"], "tld": d.get("tld")} for d in leclerc[0]["domains"]])


if __name__ == "__main__":
    unittest.main()
