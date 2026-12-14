# Forged mail: who it claims to be, and why it stays out of the spam training

**The question**: how should a mail client tell, set apart and show a message that is not from who it claims to be, when its own domain signs it; and should such mail teach the spam filter? Read on 12 December 2026 from the sources linked at each fact. The feature: [porch.md](../porch.md#forged-mail), [spam-filter.md](../spam-filter.md#the-labels).

## 1. Two different checks

- **Spoofing and impersonation are separate checks in the large clients.** Microsoft 365 separates spoofing (the From domain forged: SPF, DKIM, DMARC, "composite authentication") from impersonation, where "the sender or the sender's email domain in a message looks similar to a real sender or domain", and says that "impersonation can pass email authentication checks (SPF, DKIM, and DMARC) if the attacker created a lookalike domain and published valid DNS records" (learn.microsoft.com, "Anti-phishing policies in Microsoft 365", page of 5 December 2026). Google Workspace has separate settings for similar domain names, employee names, inbound mail spoofing your domain and unauthenticated mail; its default action for each is to keep the mail in the inbox with a warning (knowledge.workspace.google.com, "Advanced phishing and malware protection", 10 December 2026).
- **A signature proves the domain, not the name shown.** Big sending services sign whatever their customers send, so a fake can pass DKIM and DMARC for the domain it really comes from while its name, subject and text claim a brand.
- **So Sioul keeps both**: a DMARC failure under a policy that says so (`trust::Trust::Forged`), and a borrowed identity (`lookalike::claimed`), into one lane: one fact for the person (not who it claims to be), one rule for the training.

## 2. Reading the claim

- **Reference-based detection is the accepted method**: identify the brand a page claims, then compare it with that brand's own domains, from a reference list, with no phishing samples to train on (Lin et al., "Phishpedia", USENIX Security 2021). Sioul's packs and presets are such a list, read from text instead of logos.
- **A domain written in the display name** is a claim of that domain: SpamAssassin's FromNameSpoof plugin tests whether "From:name and From:addr owners differ" (spamassassin.apache.org, FromNameSpoof, 3.4 documentation). An initial with a dot ("E.Exemple") is no domain, and only a name under a known public suffix counts.
- **The subject's leading tag** ("[Brand] …", "Brand: …") is where a sender names itself, the shape providers already use for their own spam tags; a brand named later in a subject is weak evidence, since genuine mail names other brands all the time (a payment at a shop, a parcel by a carrier).
- **Added words beat swapped letters**: combosquatting domains (a brand plus words) were about a hundred times more common than typosquatting over six years, and growing (Kintis et al., "Hiding in Plain Sight: A Longitudinal Study of Combosquatting Abuse", ACM CCS 2017). Lookalike sender domains are planned, not built: the fakes this work answered came from unrelated domains, where only the claim points at the brand.
- **No positive proof is needed for the common case.** A BIMI record with a Verified Mark Certificate proves a trademark holder signs for a domain (support.google.com/a/answer/10911320), but its absence proves nothing, and it costs a fetch per sender. Not used.

## 3. Why forged mail stays out of the spam training

- **Spam that carries the words of legitimate mail raises those words' spam scores.** A dictionary attack "renders the filter unusable with as little as 1% control", and a focused attack on one kind of legitimate mail, guessing "only 30% of the tokens in the target", changes the classification of 60 % of the target messages (Nelson et al., "Exploiting Machine Learning to Subvert Your Spam Filter", USENIX LEET 2008). Their defence (RONI) did not work against focused attacks.
- **A fake renewal notice is an unintended focused attack** on the genuine notices it copies: learned as spam (from a Junk folder) it teaches the genuine words as spam; learned as ham (left in the inbox) it teaches the fake's. The clean fix is to keep such messages out of the spam training altogether.
- **The clients keep phishing apart from spam.** Gmail, Outlook and Fastmail report phishing apart from spam (support.google.com/mail/answer/8253; Fastmail's "Report phishing", fastmail.help), and Thunderbird's scam detection, unlike its spam filter, "does not learn or adapt based on your email flags" (support.mozilla.org, "Thunderbird's Scam Detection").
- **Sioul's way**: forged mail moves into a folder of its own on each account, apart from Junk, and the training leaves out every message with a copy there, by that folder's role alone. Since the move is on the server, every device and every other mail app sees the same separation.

## 4. What the reader shows

- **A warning helps, and does not replace setting the message apart**: across 35 providers, a visual cue for unverified mail was associated with fewer risky actions, yet a cue alone did not stop phishing (Hu and Wang, "End-to-End Measurements of Email Spoofing Attacks", USENIX Security 2018). So the message is set aside and the banner says why.
- **A link's text pointing elsewhere is the classic trap** (Thunderbird's scam detection; rspamd's phishing module, docs.rspamd.com/modules/phishing). So a forged message's link says where it goes on a first press, and opens on a second.
- **A false positive costs one press, a missed fake can cost an account**: nothing is deleted, the message stays one fold away, and **It is genuine** corrects the identity's domains for good.

## Built, and not

- Built: the lane, the folder and its first-time question, the moves after a fetch and by `sioul forged scan`, the training's exclusion, the banner with **It is genuine** and **Block**, agents' reading under the spam switch, the packs' new identities and your mail host.
- Planned: lookalike sender domains; a claim in the sign-off for sensitive identities (banks, public services, your mail host); the sites' presets as identities.
- Not now: an AI reading of the claim; BIMI certificates as proof; a third class in the model.
