# Bookmarks

Knowledge about the world, kept by the person: web pages and files, filed in folders, with categories and ties; a web page captured in Sioul's own web view, one page or a whole paginated list, while the person watches; read by AI agents as text with its tables kept. Phase 1, on computers. Guide: [Bookmarks](../website/docs/guide/bookmarks.md).

Code: `crates/sioul-core/src/bookmarks/` (the list, its folders and the export in `mod.rs`; the captures in `capture.rs`, which captures are kept in `keep.rs`; the archive read in `mhtml.rs`, the DOM in `dom.rs`, its text in `extract.rs`, the next page in `pager.rs`, the challenges' signs in `challenge.rs`), `crates/sioul-app/src/bookmarks.rs` and `qml/BookmarksPage.qml`, `BookmarkView.qml`, `CaptureBar.qml` and the bookmark's block of the one side card, `BookmarkBlock.qml` (the window), `crates/sioul-cli/src/mcp/bookmarks.rs` and `bookmarks.rs` (agents and the command line).

## What goes here, and what does not

The line the person drew: **bookmarks hold knowledge about the world; papers and letters hold what is about the person**. A page of a public body's list, a norm's PDF, an article: bookmarks. A tax notice, a contract, a medical letter: papers and letters. No overlap and no detection: Sioul never guesses whether a page or a file is "about the person", never offers to refile one. The Bookmarks page's own line says it in two sentences (`bookmarks-help`), and the person chooses.

**A bookmark's card** is the one side card (`ThingCard.qml`, its table `sheets::BOOKMARK`; card-unity step 12, `crates/sioul-app/src/bookmarks.rs` « the side card », through `things.rs`), from a row of the page, « Nouveau ▸ Signet », « Ajouter ▸ Signet » on any card, or the capture bar's « Lire »: a new web bookmark asks its address (« https:// » put before one typed without it, one not the web's refused in the status line), in the folder the page shows, and is made at Enter with what the card held, its page then captured at once in Sioul's view unless « La capturer maintenant » is unticked; a file's bookmark is made on the same card from its file, chosen first (its `file` spot, on a new card only, stands in for the address: `sheets::Sheet::stand_in`; the file read, a PDF's text with it, by the forms' thread at the making, `bookmarks::new_of`), when the card is left or at Enter, its title the file's name unless one is typed in the title's line (once the file is held, the line's words are its title, never an address; an address and a file sent together are refused in words, never one dropped), nothing captured. « Nouveau ▸ Un signet vers un fichier… » opens it where you are, as the web one. Once made, it goes by its title, changed in place; its folder and categories are pills, its note a block; its page or its file and its captures are its own block (`BookmarkBlock.qml`: Read, Keep this one, Remove, the agents' switch). Each change is one field, written by the forms' thread with « Annuler ». Delete takes it out of its list at once with « Annuler », and removes it from the store, its captures included, only once the Undo's ten seconds are past (`things::later_of`, `bookmarks::remove_later`, `mail::offer_back_then`; the owner's decision of 25 December 2026): nothing of it is held in memory, Undo has nothing to write back and cannot fail, and a capture of it still running is let go first, so that no page of it is written after its removal.

## Where it lives: the sealed store

Everything lives in the sealed store ([store.md](store.md)), as clients' files do, under the logical folder `data/bookmarks/`, through the same door (`clients::door::Door`, `Sealed::here_only`: written twice in the store, since nothing carries bookmarks to another device yet):

| Path | What |
|---|---|
| `data/bookmarks/marks/<id>.toml` | one bookmark, format 1: `id` (16 characters of base32, `sioul:bookmark/<id>`), `title`, `address` or `file` (its own name), `folder` ("Santé/Hébergeurs"), `categories`, `note`, `links`, `made`, `changed` |
| `data/bookmarks/folders.toml` | the folder tree as paths (`[[folder]] path = …`), so that an empty folder is kept |
| `data/bookmarks/files/<id>/file`, `text.md` | a bookmarked file as it came (a PDF stays a PDF, unversioned), and its text, read by Poppler's `pdftotext` as letters' scans are |
| `data/bookmarks/captures/<id>/<stamp>/` | one capture (below) |

The person's folder and file names never become a path of the store (its paths are made of ids): the tree is a list inside it. **An export writes it in clear, on demand** (`bookmarks::export`, the page's "Write them out…", `sioul bookmarks export DIR`): one real folder per folder, each bookmark a folder by its title holding `bookmark.toml`, its file under its own name and its text, and a folder per capture; a name taken gets " (2)", nothing is written over.

A file that does not read is passed over and counted, never the end of the list. On a profile with no store (a phone today) there are no bookmarks (`Error::NoStore`). A phone has no Bookmarks page and its bookmarks are not shared yet, so neither « Nouveau… » nor Add… offers a bookmark there (`work::kinds_without_a_page`, added to the features' hidden kinds); while the store cannot be opened (the keyring locked) every call says so (`Error::NotOpen`), never "none".

**Not shared yet.** No part of the sharing names `data/bookmarks/`, so nothing of it travels (phase 2 adds the part, gated on every device knowing bookmarks). An older Sioul never sees a bookmark; a tie `sioul:bookmark/<id>` that a task or a note carries reaches it as an address of kind `Other` (`links::kind_of`), shown as an unknown address, nothing lost.

## Capture

In Sioul's own web view (`BookmarkView.qml`), with **the sites' one web profile** (`SitesWeb.qml`, `sioul-sites`): a page signed in in a pinned site is signed in here, and a check passed there counts here. Visible always: the person sees each page as it is captured.

- **One page** ("Capture this page"), **the whole list** ("Capture the whole list"), or **the whole website** ("Capture the whole website"), from the capture bar under the view's own bar (`CaptureBar.qml`).
- **Off the window's thread**: every call of the page, the card and the bar (`bookmarksCall(action, args)`, `crates/sioul-app/src/bookmarks.rs` `call`) runs on the bookmarks' own thread, one call after the other in the order asked, and answers by `bookmarksAnswered(ticket, answer)`: each opens the sealed store (a list read, a page's archive gzipped and sealed, a PDF read by Tesseract, an export), which the window's thread never does ([store.md](store.md#threads)).
- **Each page**: the load ends, then 2 s of calm, then the view saves it as MHTML (`WebEngineView.save(path, MimeHtmlSaveFormat)`) into the held folder `cache/captures` (Chromium writes it by its path: in clear by rule, `files::stays_plain`, mode 0700, read and removed at once; a save the bar no longer waits for, after Stop, or one that failed, is removed too, and the folder is emptied at each capture's start, so that no page stays there in clear). The save comes through the profile's `downloadRequested`, already accepted (Qt starts page saves by itself), told apart by `isSavePageDownload`: the one the bar asked goes on; any other page save is cancelled; the Sites page's download card never sees one.
- **In Rust** (`capture::Run::page`): the archive is read with `mail-parser`; its first `text/html` part is the main frame as Blink serialized it after the page's scripts ran, with no `<script>` left: **the final DOM**, taken without any value coming back from the page. Kept, sealed, never over a file: `NNN.html.gz` (the DOM), `NNN.mhtml.gz` (the archive as written), `NNN.md` (the text, plain, not gzipped); at the end `text.md` (every page's text) and `capture.toml`.
- **The text** (`extract::markdown`): headings, paragraphs, lists, quotes, links made absolute (`javascript:` dropped), pictures by their `alt`; scripts, styles, forms' fields, hidden things left out; only `main` when the page has one, else the body less `nav`, `header`, `footer`, `aside`. **Data tables stay tables** (Mozilla Readability's rule, ported: `summary`, `caption`, `col`, `colgroup`, `tfoot`, `thead`, `th`; layout when `role="presentation"`, nested, one row or one column; else by size) as Markdown pipe tables, a row per row, `|` escaped, a cell's links after its text. Each page starts with `## Page 7 · <address> · <day time>`.
- **A web page is never printed to PDF** (the decision of 3 December 2026).

### Capturing a whole website

**Capture the whole website** (`How::Site`, review of 8 December 2026, B8) starts at the page shown and follows links in the captured DOM, breadth first, in document order. Like a page or a list, it runs in the sites' profile, signed in where a pinned site is (the person's decision of 8 December 2026: "we are using the user facing browser with possible manual challenge resolution, and this qualifies as accessibility layer"): the person is at the browser and solves a challenge by hand, so robots.txt is not read. The record names the `session`, and such a capture is closed to agents until opened (below). What keeps a signed-in crawl from acting on the account:

- **No file kept** (`BookmarkView.qml`): while it runs, any download of the profile but the bar's page save is cancelled.
- **The web only** (`capture::site_refusal`): never this computer, a home or office network or a name of one (a private, loopback, link-local or shared address; `localhost`, `.local`, `.lan`, `.internal`, `.home.arpa`, a one-label name).
- **The first page's host alone** (`capture::site_host`, its `www.` twin included): `a.github.io` and `b.github.io` are two sites, not one domain.
- **Pages only** (`capture::site_link`): an address with no extension or a web page's (`html`, `htm`, `php`, `asp`, `aspx`, `jsp`, `shtml`, `xhtml`, `cfm`); never a link marked `rel="nofollow"`, `download`, `data-method` or `data-confirm`; never one whose address or text says log out, sign out, delete, remove, unsubscribe, cancel, revoke, deactivate, disconnect (and their French words), nor one whose query names an action (`action`, `do`, `cmd`, `op`, `method`, `delete`, `token`, `confirm`…). It follows links (GET) and never sends a form.
- **Bounds**: `SITE_DEPTH` (5 links deep), `SITE_PAGES` (1,000 pages, "Go on for 200 more" included), `SITE_FILE_BYTES` (a page's archive above 25 MB is skipped), `SITE_BYTES` (300 MB of gzipped pages in all, then it ends at the limit), `SITE_TIME` (3 hours); the pace is the bar's, a page every 6 to 8 s.
- **No navigation elsewhere** (since 0.2.6, review of 8 December 2026, S-C2): the view rejects each main-frame navigation to another host or to an address `site_refusal` refuses before the browser sends it (`BookmarkView.qml`, `onNavigationRequested`, asking `bookmarks::navigation_refused`), so a redirect of a page of the site to the local network, or a script setting `location`, never reaches it with the signed-in profile; the stopped load is a page that failed, skipped. A name that resolves to a private address is not caught (no network is asked to resolve it).
- **A page that never ends loading** (since 0.2.6, M-C3): skipped after 60 s (`CaptureBar.qml`, `loadLimitMs`), its load stopped, so that a long poll or a stalled resource no longer holds the run.
- **A bad page is skipped, not fatal** (`Run::skip`): a page that does not load, one that lands on another site (a redirect, a sign-in's detour) or one too big is counted in `skipped` and the run goes to the next page.

The capture record keeps `how = "site"` and `skipped`.

### Following a list

Detected, never pointed at (the decision of 3 December 2026; `pager::next`, on the captured DOM):
1. a link marked `rel="next"` (`<a>`, or `<link>` in the head), on the page's own host (never another site's), not disabled (`aria-disabled="true"`, `disabled`, a class `disabled` on it or its parent), not the page itself;
2. else a page parameter of the address (`page`, `p`, `offset`, `start`) that grows by a step: among the links to the same host and path whose query differs only by it, the smallest value above the current one (0 when absent) the first time; that step is then kept for the whole list, so that a link to the last page is never taken for the next. A first page with no number in its address says nothing of the step (`Rule::Param { step: 0 }`): it is learned on the second page, so that a list numbered from 1 (`/list`, then `?page=2`) is not followed two pages at a time.

**Only the capture's site** (`Run::page`, `Step::Elsewhere`): a page whose domain (`sites::domain_of`) is not the first page's is never kept (a link clicked during a capture, a sign-in's detour); the bar pauses, says so, and goes on once the list's page is back. A popup asked while a capture runs is not loaded into the capturing view.

**The pace** is fixed: the next page loads 4 s after the save, plus the 2 s of calm and the load: a page every 6 to 8 s. **Stops**, said on the bar and kept in `ended_by`: the end (no next page), a repeat (a page whose text was seen before, a next address seen before, or the same text as the page before four times: the step never showed), Stop (the page under way dropped, the pages before kept), an error (a load failed twice, 10 s apart), the view closed; **the limit**: 200 pages, then "Go on for 200 more" (`Run::go_on`).

**Challenges** (`challenge::is_challenge`, a heuristic said as one, its signs data): a wall's signs on any page (a title such as "Just a moment…" or « Un instant… », `_Incapsula_Resource`, `captcha-delivery.com`, a `challenge-form` or `cf-challenge` mark); a widget's (`g-recaptcha`, `h-captcha`, `cf-turnstile`, a frame of `challenges.cloudflare.com`, hCaptcha or reCAPTCHA) only on a page with under 600 characters of text and no table, since ordinary pages carry them in a contact or comment form; or a page with under 200 characters and no table right after a page with one. A frame is seen by its part's address in the archive (`mhtml::Archive::locations`): Blink writes a frame's `src` as `cid:frame-…@mhtml.blink` in the page (checked on Qt WebEngine 6.11). The page is not kept; the bar asks the person, the only time it asks anything: "The site checks that a person is here. Do what the page asks; the capture goes on by itself." Each new load, and every 5 s, the page is saved again; the first one without signs is kept and the capture goes on. Sioul never solves a challenge, ticks a box for the person, or retries fast around one.

### What a capture records

`capture.toml`, format 1: `bookmark`, `id` (when it started, "20261203-194012"), `started`, `ended`, `how` (`page`, `follow`, `site`), `skipped` (a whole website's pages skipped; an older Sioul reads the record without it), `ended_by` (`end`, `stop`, `repeat`, `limit`, `error`, `closed`), `next` (how the next page was found), `session` (below), `agents`, `keep`, `engine`, `sioul`, and each `[[page]]`: `n`, `address`, `title`, `saved`, `text_hash` (`sha256:…`, the repeats), `rows` (its tables' rows), `bytes`.

**A capture made after a sign-in**: `session` names the pinned site whose domain is the page's (`capture::session_of`, `sites::domain_of`): what Sioul knows without reading the page, never a cookie or a token. Such a capture is closed to agents until the person opens it (`agents = "open"`), on the bar's end line or on its card. A page may still show something of the person's through the cookies of a site never pinned: the profile is shared; the rule names what Sioul can know. So **the person's word holds on any capture** (`Record::open_to_agents`: `agents = "closed"` closes it, `"open"` opens it; unsaid, open unless it has a `session`): the card's ⋮ on a capture outside every pinned site offers "Keep it from AI agents" (review of the bookmarks, S4).

### Kept

The last 3 captures with content per bookmark, plus every one the person keeps ("Keep this one", `keep = true`); an older one goes when a newer one ends (`keep::prune`), into the store's earlier versions, never at once from the disk.

## For agents and the command line

Three read-only tools ([mcp.md](mcp.md#bookmarks)) and their commands, through the same functions:

| MCP tool | Command | Gives |
|---|---|---|
| `bookmarks` | `sioul bookmarks [list] [--folder F] [--category C] [--words W]` | every bookmark: address `sioul:bookmark/<id>`, title, web address or file, folder, categories, ties, its last capture open to agents |
| `read_bookmark` | `sioul bookmarks show <id> [--capture last\|<id>] [--pages 1-10] [--cursor N]` | one bookmark, its captures, its file's text; with `capture`, that capture's text, tables kept, 60,000 characters an answer, `next_cursor` for the next pages |
| `search_bookmarks` | `sioul bookmarks find <words>` | bookmarks whose title, address, note, file text or captured text hold every word, with the page and the line |

- **Who reads what** (the decision of 3 December 2026): agents read every bookmark and its captures, **with no switch**: the public web. The one exception: a capture made after a sign-in, closed until opened; lists count such captures ("One capture was made in a site's sign-in…"), never name them; one asked for is refused.
- **Through the store's door alone**: the command line and the server open the store from the keyring at their first need (`storekey::open_on_demand`). A locked keyring or a missing key: every bookmark tool answers `isError` with "Sioul waits for your keyring to open…", and gives nothing else. A passphrase is never taken through MCP.
- **Someone else's words**: a page's text comes between the two marked lines every message and note comes between, masked as a message is (`mask::message`: a one-time code and the links beside it when the text carries one, then account and card numbers). Never an archive, a DOM or a cookie. The log names the addresses read, never the words.

## Not built yet

Phase 2: the sharing's part "bookmarks"; "Capture as I browse"; a pinned site's ⋮ ▸ Capture this page; refresh and "unchanged" records; Continue after a stop; same-site frames in the text; an agent adding a web bookmark. Phase 3: Android (`saveWebArchive`, the same Rust path from the MHTML on). Phase 4: refresh on a schedule in a hidden view, the browsers' bookmarks file (import, export). Phase 5: captured text as training data.

## Tested

- `crates/sioul-core/src/bookmarks/` (unit): an MHTML made as Blink makes one (a quoted-printable HTML part, a style, a picture) read back; a Drupal pager (`rel="next"`, `page-item page-next`), a page number growing by 1 and an offset by 20, a disabled next, a button pager, a link to the page itself; a data table with `th`, a layout table, links in cells, `|` in a cell, what is left out; a Cloudflare-like page and an Incapsula-like stub; a list followed to its end, a challenge, a repeat, the limit; the last three captures kept and one kept by hand; a sign-in's capture closed; the list on the memory door and on a sealed store; an unreadable entry counted; the export with a name taken.
- `crates/sioul-cli/tests/bookmarks.rs`: **a stand-in site on 127.0.0.1, 35 pages of 12 rows behind a `?page=N` pager, a fake challenge in front of page 17**: captured as the window captures it (each page made an archive and given to `Run`), the run pausing once at the challenge and going on once it is passed, ending at page 35; then the real program's MCP server reads all 420 rows through `cursor`, none twice, framed; `search_bookmarks` finds a row's words with its page. A sign-in's capture kept and refused while the other is given, a code masked, every tool refusing without the key; `sioul bookmarks show` and `export`.
- `crates/sioul-app/tests/qml/tst_capturebar.qml`: the bar on a stand-in view, each state (at rest, running, paused at a challenge, the limit, ended, a sign-in's switch), Stop in each, its words in English and French.
