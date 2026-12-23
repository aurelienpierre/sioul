# Shared availability: sources (22 December 2026)

What the design of « Temps libre commun » and « Trouver un moment… » rests on (`docs/client.md`, "Free together"). Each source was read on 22 December 2026.

- **Standard.** RFC 6350 (vCard 4.0) §6.9.1 `FBURL`, §6.9.2 `CALADRURI`, §6.9.3 `CALURI`: https://www.rfc-editor.org/rfc/rfc6350. `FBURL` points to "a snapshot of the next few weeks or months of busy time data", with the extension `.ifb`.
- **Standard.** RFC 2739, Calendar Attributes for vCard and LDAP: the same properties for vCard 3.0: https://www.rfc-editor.org/rfc/rfc2739.
- **Standard.** RFC 5545 §3.6.4 (`VFREEBUSY`, `FREEBUSY`, `FBTYPE`); RFC 4791 §7.10 (which events count as busy, tentative as busy-tentative); RFC 6638 (a request for busy time through a server, which Sioul does not make).
- **Vendor.** Google Calendar, "Find times to meet": guests' calendars compared only when they shared them: https://support.google.com/calendar/answer/6294878.
- **Vendor.** Nextcloud's manual: « Find a time » for users of the same instance only: https://docs.nextcloud.com/server/latest/user_manual/en/pim/calendar.html.
- **Vendor.** Google's People API, a contact's `calendarUrls` of type `freeBusy`: https://developers.google.com/people/api/rest/v1/people. How it maps to a card over CardDAV was not checked: whether Google's CardDAV keeps `FBURL` and `CALURI` is still to try.
- **Vendor.** Microsoft's notes on vCard read `FBURL`: https://learn.microsoft.com/en-us/openspecs/exchange_server_protocols/ms-oxvcard/.
- **Colour.** Okabe and Ito, "Color Universal Design" (2008): eight colours told apart by readers with the common colour-vision deficiencies; the seven used here leave out black.
- **Inference.** The layers' look (colours added, opacity by how many are busy), the order of the proposals, the tentative last block of a mirror and the two hours' notice rest on no study.
