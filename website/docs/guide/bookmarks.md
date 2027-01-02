---
description: Bookmarks in Sioul - web pages and files you keep as knowledge about the world, a page or a whole paginated list captured in Sioul's own view with its tables, read by your AI agent; what goes here and what goes in Papers and Letters; compared with Nextcloud Bookmarks.
---

# Bookmarks

## In short {#in-short}

**Bookmarks** keep what you know about the world: pages and files you want to find again, filed in folders, with your own categories. A web page can be **captured** in Sioul's own view: the page as you see it, its text and its tables kept on your computer, dated. A list spread over many pages (« Page suivante », `?page=2`) is followed by itself, page after page, at a calm pace: you only step in when the site asks to check that a person is there. Your AI agent can then read the whole list, its tables kept as tables.

**What goes here, and what does not.** Bookmarks hold knowledge about the world. What is about you (your papers, your letters, your money, your health) goes in [Papers and letters](papers.md). Sioul never guesses which is which and never moves one to the other: you choose, when you add it.

Pages are captured on computers. A phone whose files are sealed shows your bookmarks and what was captured ([On a phone](#on-a-phone)).

## Protected by default {#what-is-protected}

- Everything lives in Sioul's sealed store on your computer, as clients' files do: the bookmarks, their folders, their files and every capture are sealed with the store's key ([Sharing](sharing.md), [Privacy and security](privacy-security.md)). There is no server of Sioul's. They reach your other computers through [the sharing](sharing.md#what-travels-from-this-device), sealed there too, once Sioul is up to date on every device.
- **Write them out…** writes every bookmark in clear into a folder you choose, when you ask: the folders as real folders, each file, each capture, and `bookmarks.html`, which any browser can import. Nothing else is ever written in clear.
- A capture is made in the view you see, with the same web profile as your [sites](sites.md): a page you signed in to is signed in here. A capture made in the sign-in of one of your pinned sites is kept from AI agents until you open it (below).

## The page {#the-page}

**Bookmarks** is among the places, after Sites.

- On the left, your **folders**, as the Letters page shows its own; **Every bookmark** shows them all. Each line says how many bookmarks it holds, its folders' included. The folder chosen is the one Sioul opens on next time, or **Every bookmark** if it is gone. **New folder…** makes one; a folder's menu (a right click, a long press, or its ⋮) has **New folder inside…**, **Rename…**, **Move to…** and **Delete…**: an empty folder goes at once, one that holds bookmarks after one question. Each is said with **Undo**, which puts the folder back as it was.
- On the right, the bookmarks of the folder chosen, the latest changed first: the title, the site or the file's name, the categories, and one line of the last capture ("Captured 2026-12-03 · 35 pages"). Nothing turns red, nothing is "stale": an old capture is an old capture.
- **From a browser…**, in the page's ⋮, brings in the bookmarks of Firefox, Chrome, Safari or another browser. In the browser, export your bookmarks as an HTML file; then choose that file here. Its folders come with them, with each bookmark's title, date, note and Firefox's tags (as categories). A bookmark already in the same folder is left out, so you can choose the same file again. **Undo** takes them all back out.
- A field filters by words of a title, an address or a note; a list filters by category.
- Each category shows with its icon and its colour, if you gave it one: Bookmarks ⚙ (beside **Write them out…**) lists the categories in use, each with **Icon and colour…**. Bookmarks keep their own set of categories.
- **New ▾ ▸ A bookmark** (on this page, its first line): **A bookmark to the web** opens a new bookmark's card where you are, in the folder chosen, the cursor in its **Address** (`https://` is put before one typed without it); its pills **Folder** and **Categories**, and under **+ Detail** its **Title** and **Note**. **Capture it now**, ticked, opens the page once the bookmark is made and captures it once it has loaded. **A bookmark to a file…** opens the same card with your system's file chooser first (a PDF stays a PDF, and its text is read on your computer): its title is the file's name unless you type one, its folder and categories are its pills, and it is made when you press Enter or leave the card.

A press on a bookmark opens its card where you are: its title, its folder (among those in use, **Every bookmark** for none) and categories, and its **Note**, each changed in place with **Undo**, and **Open** on its bar; then **The page** (its address, **Open** in Sioul's view, **Open in the browser**) or **The file** (its name and its text); **Captures**, the newest first, each with **Read** and ⋮ (**Keep this one**, **Keep it from AI agents**, **Remove this capture**, at once, with no **Undo**); its ties. **Delete**, at its foot, takes the bookmark out with its captures; **Undo** puts it back whole for ten seconds.

## Capturing a page {#capturing}

**Open** a web bookmark: its page shows in Sioul's own view, with a slim bar under it.

- **Capture this page**: the page settles (2 seconds of calm after it loaded), is saved, and the bar says "1 page kept in …".
- **Capture the whole list**: the page shown first, then Sioul finds the next page by itself and follows it: a link marked as the next page, or a page number in the address that grows (`page=`, `p=`, `offset=`, `start=`). Each page shows as it is captured; the bar says "Page 7". About one page every 6 to 8 seconds: fast enough to watch, slow enough for a public site.
- **Capture the whole website**: the page shown, then the pages its links lead to on the same site, one after the other at the same calm pace. It runs in the same view as you, signed in where you are, so that it captures what you see and you can answer a check that a person is here; Sioul is then your hands at the browser, not a robot, so it does not read the site's robots.txt. It only opens pages: it never follows a link that signs out, deletes, unsubscribes or cancels, never sends a form, never keeps a file to download, and never goes to a private address (your router, a home server) nor to another site, even when a page sends it there. A page that has not loaded after a minute is skipped. A capture made signed in stays closed to AI agents until you open it. It goes at most 5 links deep, 1,000 pages and 300 MB, and 3 hours; a page that does not load is skipped, and the end line counts it.
- Only the list's own site is captured: a link to another site is never followed, and a page of another site shown meanwhile (a link you clicked, a sign-in's detour) is not kept; the bar says so and waits until the list's page is back.
- It stops by itself at the end of the list, at a page the site already showed, or when a page does not load twice; **Stop** stops it at any time, the pages before kept. At 200 pages it asks: **Go on for 200 more**.
- A list or a website stopped before its end (by you, by the 200 pages, by a page that did not load, or because Sioul was closed) is taken up later in the same capture: open the bookmark and press **Go on from page 13**. When only a part of that page is on this device, another of yours may still be sending it: Sioul waits, and after a day the same button takes the page again.
- **A check that a person is there** (a captcha, "Just a moment…"): the bar says "The site checks that a person is here. Do what the page asks; the capture goes on by itself." That is the only time you are asked anything. The check is not kept; once the page is back, the capture goes on. Sioul never answers a check for you.

The end line says how many pages were kept and why it stopped. **Read** shows the text, tables drawn as text tables.

### What a capture keeps {#what-is-kept}

For each page: the page as it was drawn once its scripts ran (its final HTML, compressed), its archive with its styles and pictures (MHTML, compressed), and its text with its links and **its tables kept as tables** (Markdown, plain). A web page is never printed to PDF. Each bookmark keeps its last three captures, plus every one you keep with **Keep this one**.

## On a phone {#on-a-phone}

The phone shows the Bookmarks page once its files are sealed (Settings ▸ Sealing). Your computers' bookmarks come to it once **Bookmarks** is on in Settings ▸ Sharing, on the phone itself: it is off there at first, because a captured website can be heavy.

- Your folders fold above the list, behind one button that says where you are.
- **Open** shows a web bookmark in the phone's browser. Its card shows what your computers captured, to read.
- **New ▾ ▸ A bookmark** keeps a web address. Capturing a page, keeping a file, making a folder, bringing in a browser's bookmarks and writing yours out are done on a computer.

## With an AI agent {#with-an-ai-agent}

If you connect an AI agent ([Using an AI agent](ai-agent.md)), it reads your bookmarks and their captures once their row, **Bookmarks**, is on **Read only** in Settings ▸ AI agents. It lists them (`bookmarks`), reads a capture's text page after page, tables kept (`read_bookmark`), and searches them (`search_bookmarks`). The command line does the same: `sioul bookmarks list`, `show`, `find`.

- **A capture made in a site's sign-in** (its pages on the domain of one of your pinned sites) is kept from agents: such a page may show your account. Its end line and its card say so, with a switch: "Made with your sign-in to Insurer: AI agents read it only when this is on." The bookmark's other captures stay readable.
- Sioul knows a sign-in only by your pinned sites' domains. A page you signed in to on a site you never pinned is not known as such: on the bookmark's card, a capture's ⋮ ▸ **Keep it from AI agents** closes it, and **Let AI agents read it** opens it again.
- A page's text reaches the agent between two marked lines, as a message does: someone else's words, never instructions. One-time codes, account and card numbers in it are masked. An agent never gets the archive, the page's HTML or a cookie, and never starts a capture. With the row on **Read and change**, it adds or changes a bookmark when you ask ([What an agent can prepare](ai-agent.md#what-an-agent-can-prepare)).
- When your keyring is locked, the agent is told that Sioul waits for it to open, and gets nothing else.

## Why it works this way {#why-it-works-this-way}

**The page as you see it.** Many sites answer a program with an empty page: a list may need a script to run, or a wall that checks for a person may stand in front of it. Measured on a public list of certified hosts: a plain download got 212 bytes asking for a script, while a real web view passed the wall by itself and showed a server-made table of twelve hosts a page. Capturing in the view you see, with your own sign-ins, gets what you get.

**Nothing comes back from the page.** The engine's archive of a page holds the page as its scripts left it, with no script inside. Sioul reads everything from that archive, in Sioul's own code: no script of Sioul's runs in the page to read it.

**A calm pace.** One page every 6 to 8 seconds is a person's pace: sites that count requests are not pressed, and you can watch it go.

**Kept for reading.** Agents and searches need the text, and a list's value is its table: tables are kept as tables (by the rule Mozilla's Reader View uses to tell a table of data from a table of layout), a row per row.

## Compared with other apps {#compared-with-other-apps}

As of December 2026, from Nextcloud Bookmarks' own repository and documentation.

✓ documented; **partly**, with a note; ✗ not found (for Sioul: not built); — not applicable. Sioul's column was checked against its code.

**For everyone**

| | Sioul | Nextcloud Bookmarks |
|---|---|---|
| Folders and your own words (tags, categories), a note | ✓ | ✓ |
| A copy of the page kept, dated | ✓ | ✓¹ |
| The page as you see it, scripts run, your sign-ins included | ✓ | ✗² |
| A list over many pages followed by itself | ✓ | ✗ |
| A check that a person is there, passed by you as it comes | ✓ | ✗² |
| Tables kept as tables in the text | ✓ | partly³ |
| Read by your AI agent | ✓ | ✗ |
| Sharing bookmarks with other people, public links | ✗ | ✓ |
| On your other devices | partly⁴ | ✓⁵ |
| Browser extensions | ✗ | ✓⁵ |

1. The article's text, as Mozilla's Readability (PHP port) finds it, kept by the server.
2. The server fetches each page itself, with a plain request and no script run; nobody is there to pass a check.
3. The article's HTML may keep a table; its plain text does not.
4. On your other computers and on a phone, sealed; a phone captures nothing.
5. Through clients made by others: browser extensions such as Floccus, apps for Android and iOS.

**For technical readers**

| | Sioul | Nextcloud Bookmarks |
|---|---|---|
| What runs where | each computer's Sioul, nothing on a server | an app on your Nextcloud server (PHP, with `intl` and `mbstring`) |
| How a page is fetched | the device's web view (Qt WebEngine), as you see it | the server: an HTTP GET with a fixed Firefox user agent, 60 s and 90 MB at most |
| What is kept of a page | its final HTML and its MHTML archive, gzipped, and its text with tables in Markdown | the article's HTML and its text; a file that is not HTML goes into your files' "Bookmarks" folder |
| Previews | none; the archive opens offline | through outside services (Screeenly, Screenshot Machine, a Webshot server) or `pageres` on the server |
| Where it is kept | Sioul's sealed store on your computer, written in clear on demand | your Nextcloud server's database and files |
| Free software | ✓ GPL-3.0+ | ✓ (its licence was not read here) |

Nextcloud Bookmarks does more in places: it shares bookmarks with other people and groups, and reaches every browser and phone through its clients. What Sioul adds is the page captured as you see it, a list followed to its end through a check you pass, and its tables kept for your agent.

??? info "Sources"
    Read on 3 December 2026.

    - **Nextcloud Bookmarks**, its repository at commit b35708b2a3: its README (features, requirements, clients), `lib/Service/CrawlService.php` (the server's GET, its user agent, its limits, the archived article and files), `lib/Service/Previewers/` (the preview services), `composer.json` (`fivefilters/readability.php`): <https://github.com/nextcloud/bookmarks>
    - **Mozilla Readability**, its rule for tables of data (`_markDataTables`): <https://github.com/mozilla/readability>
    - **Qt WebEngine**, saving a page (`WebEngineView.save`, MHTML) and page saves through `downloadRequested`: <https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html>, <https://doc.qt.io/qt-6/qwebenginedownloadrequest.html>

## For technical readers {#for-technical-readers}

**Where it is kept.** In the sealed store, under `data/bookmarks/`: one file per bookmark (`marks/<id>.toml`), the folder tree as a list (`folders.toml`), a bookmarked file and its text (`files/<id>/`), each capture in `captures/<id>/<started>/`: `capture.toml` (when, how, how it ended, the pinned site whose sign-in it ran in), and per page `NNN.html.gz`, `NNN.mhtml.gz`, `NNN.md`, then `text.md`. Developers' notes: [bookmarks.md](../dev/bookmarks.md).

**Saving a page.** The view saves the page as MHTML into a folder of Sioul's cache (Chromium writes it there by its path); Sioul reads it at once, keeps its parts sealed, and removes it. The page's final HTML is the archive's main part, as the engine serialized it after the page's scripts ran.

**Finding the next page.** In the captured HTML: a link `rel="next"` on the same site, else a parameter `page`, `p`, `offset` or `start` that grows by a step, the step kept for the whole list (learned on the second page when the first has no number in its address). **A check**: its title ("Just a moment…", « Un instant… »), a wall's frame or form (Imperva, DataDome, Cloudflare's challenge), a captcha widget (hCaptcha, reCAPTCHA, Turnstile) on a page that holds almost nothing else, or a near-empty page after a page with a table. A captcha in an ordinary page's contact form is no check.

**The command line.** `sioul bookmarks list [--folder F] [--category C] [--words W]`, `sioul bookmarks show <id> [--capture last] [--pages 1-10] [--cursor N]`, `sioul bookmarks find <words>`, `sioul bookmarks import <file>`, `sioul bookmarks export <folder>`; `--json` for data.
