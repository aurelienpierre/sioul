# The brand data for forged mail

`generate.py` makes `crates/sioul-core/data/brands.json`, the brands whose names a forged message may borrow, each with the domains it sends mail from ([docs/words.md](../../docs/words.md#brands), [docs/porch.md](../../docs/porch.md#forged-mail)). Sioul reads that file at its start; nothing is fetched while it runs.

## When and how to run it

Before each release, from the repository's root, on a computer with the network:

```sh
pip install dnspython cryptography        # once; Python 3.11 or newer
python3 tools/brands/generate.py          # about two minutes with a warm cache
python3 tools/brands/test_generate.py     # the file's shape, its size, its sources
git diff --stat crates/sioul-core/data/brands.json
```

Read the diff before committing it: a brand that disappeared, a domain that a brand gained, a name that changed. A brand disappears when its domains stop sending mail or lose their second source; that is the file working, not a fault. Commit the file with the packs or seeds that changed with it.

It needs the French and American English Hunspell dictionaries (Fedora: `hunspell-fr hunspell-en-US`; Debian and Ubuntu: `hunspell-fr hunspell-en-us`; elsewhere name two `.dic` files with `--dictionaries`) and the Public Suffix List (`publicsuffix-list`, else it downloads it). It says each of its six steps as it starts it; a step that fails says which step, why, and what to try.

- `--cache DIR`: where downloads and answers are kept, never inside the repository (by default `$XDG_CACHE_HOME/sioul-brands`, else `~/.cache/sioul-brands`). About 20 MB.
- `--max-age DAYS`: how long a cached answer is reused (7 by default). A release's run should ask again: `--max-age 0`.
- `--offline`: from the cache alone, to remake the file after a change of the packs or the seeds.
- `--out FILE`: write elsewhere, to compare.

## What it reads, and what it never reads

In this order; an earlier source is never overridden by a later one:

1. **Sioul's word packs** (`crates/sioul-core/data/words/international.toml`, `countries/*.toml`): their brands, names, domains and everyday choices stand as written; the international pack's brands are worldwide, a country pack's are that country's.
2. **Sioul's seeds** (`seeds/<country>.toml`, `seeds/international.toml`): names as written, and domains as hints. A hint is kept only when public DNS shows it can send mail (an MX record, or an SPF record other than `v=spf1 -all`).
3. **Phishpedia** (CC0): the 261 brands its target list holds, with the domains of its domain map. That map is wrong for mail too often (a telecom operator mapped to a newspaper's mail host), so a domain from Phishpedia alone is never kept: it needs a second source.
4. **Zenodo 8041387** (CC BY 4.0, I Kadek Agus Ariesta Putra, 2023): 85 phished brands with their websites.
5. **Wikidata** (CC0): the items whose official website is one of a brand's domains **and** whose name is the brand's name (a subsidiary that gives its parent's website brings nothing); their names in French and English (kept, never matched), their countries, their other websites, and the top-level domains they operate or own (P137, P127) when the domain is the brand's name (`.leclerc` for Leclerc; Amazon's `.free` is no Amazon name).
6. **DINUM's public-sector domains** (Licence Ouverte 2.0) and **MISP's warning lists** (CC0, `bank-website`, `personal-email-domains`): corroboration, and the mailbox providers anyone can use (`shared`, merged by Sioul into `brands.shared` after the packs' own).
7. **Public DNS**: MX, SPF, DMARC and BIMI records; the root zone's delegations for top-level domains; the domains named by the mark certificates (VMC) that BIMI records point to. Facts, not anyone's work.

Never: PhishTank (its terms), Tranco (no licence of its own, a non-commercial input), OpenPhish (personal use only) or APWG (members only). `test_generate.py` fails when the file names one of them.

## How it decides

- **A brand** joins what the sources say of one identity: two sources naming the same domain, or a phished brand named the same in two sources, are one brand. A seed whose hints hold a domain a pack gives a brand is that brand's (a sub-brand writing from its parent's domain: "RED by SFR" with sfr.fr), so that its names travel with all the brand's domains; Sioul merges the file with the packs brand by brand too.
- **Its names** (`claim_names`): the pack's and the seed's as written; for a brand only the phished lists name, its own name and the shortest of its Wikidata items' names held in it ("HSBC" for "HSBC Bank"). Never every alias: Wikidata's other names go to `names`; Sioul matches only those that hold one of the brand's `claim_names` and say more ("Apple Inc."), and none that holds another brand's name, as aliases that only mark (`brands::aliases`, docs/words.md, "Brands"). A name of fewer than three letters or digits is dropped, and a name claims one brand only.
- **Everyday names** (`everyday_names`): the pack's choice stands; otherwise a name whose every word is in the French or English dictionary, or of three letters or fewer ("Orange", "Action", "Visa", "Free"). The detector counts an everyday name only alone or beside the words of a service ("Orange Service client"), never inside another name ("Orange County Library").
- **First names** (`first_names`): a name of one word that Wikidata knows as a given name borne by 200 people or more (Alan, Lydia, Meta; read 14 December 2026: Alan 10,390, Lydia 2,668, Meta 521, while Eni 38, Visa 19, Temu 5, Free 1). Sioul never counts such a name standing alone: a stranger who signs "Lydia" is a person. Never a pack's name: the pack's choice stands.
- **A domain's confidence**, from 0 to 1: the weights of its sources (the pack, a brand top-level domain and a mark certificate 0.5, DINUM 0.4, Wikidata and MISP's banks 0.3, a seed and Zenodo 0.2, Phishpedia 0.1), plus 0.2 when it sends mail and 0.1 under a strict DMARC policy. A domain under another of the brand's domains is left out: the detector counts a sender under a brand's domain as the brand's.
- **A brand's confidence**: `high` for every brand of the packs, and for a brand whose best sending domain reaches 0.6 with a source besides Sioul's seeds; else `medium` from 0.4, else `low`. Only a high-confidence brand moves mail into the folder for forged mail; the others mark it.
- **Countries**: the pack's or the seed file's, and its Wikidata items' (P17). **Worldwide**: the international pack's and seeds, an item with 60 Wikipedia articles or more, or a brand both phished lists name. Sioul reads the brands of the person's countries and the worldwide ones.

## The file

`format` 1. A header (`generated`, `generator`, `licence`, `sources` with each source's address, licence, attribution and the date it was read, `shared`), then one brand a line, so that a change in one brand is one line of the diff. Each brand: `id`, `claim_names`, `everyday_names`, `first_names`, `names`, `kind` (a seed's table), `countries`, `worldwide`, `wikidata`, `domains` (each with `domain`, `tld` for a brand top-level domain, `sends`, `dmarc`, `bimi`, `esps`, the sending services found in its SPF record from `esps.toml`, `sources`, `confidence`), `phished_in`, `sources`, `confidence`.

It must stay under 512 KiB (`test_generate.py` and sioul-core's `brands::tests::the_shipped_file_stays_small` check it): Sioul carries it in every program, the phone's included. On 13 December 2026 it held 301 brands in 271 KiB, 41 KiB compressed. Past the bound, drop the `names` first, then brands of low confidence.
