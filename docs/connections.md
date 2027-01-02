# The connection log

What left this device through Sioul: which server, what was sent in plain words, whether it went through, why not, how much and how long (30 December 2026). A press on the status line's sentence opens the last twenty; `sioul connections` prints them. It is there so that a person can check what Sioul sends, and tell a server that does not answer from a sign-in refused.

It is not the [list of problems](issues.md), which says what needs fixing and closes by itself: here every request has its place, whether it went through or not, and nothing is asked of the reader.

## What a line is

- **One line per request** for what is asked once: the weather, a place searched, an icon, a map's tile, a sign-in.
- **One line per round** for what repeats (`connections::Round`): a round of the calendars, an exchange of the sharing, the checks of the senders of the mail received, its requests counted by kind (`PROPFIND` ×1, `GET` ×3).
- **One line per session** with a mail server, once signed in, or when the sign-in fails; one that waits for new mail writes what passed each time some comes (`passage::Passage`).
- **A failure always has a line of its own**, at once, also in a round.
- **What Sioul held back** is a line too (`not-sent`): a server that asked to wait, or refused the same password before.

| Field | What it says |
|---|---|
| `at`, `ms` | When it began, and how long it took |
| `part` | The part of Sioul that asked (`connections::PARTS`); its name and what it carries are the messages `connection-part-*` and `connection-carries-*` |
| `whose` | The account's login, or the extension's id |
| `host`, `to` | The server's name (and its port when it is not HTTPS's), and the one a redirect led to |
| `how` | What was asked, by kind, with how many |
| `up`, `down` | The bytes of the bodies sent and received; all that passed, for a mail server |
| `status`, `err`, `detail` | The answer's status; why it failed (`connections::ERRORS`); the server's or the library's words |
| `sent` | The words typed, for a part that looks them up (`Said::asking`: a place, an address) |
| `names` | The names asked of the DNS |
| `model`, `tokens_in`, `tokens_out` | An AI's model, and the tokens it counted |

Lines that follow each other and differ only by their time and sizes are shown as one, with how many times; a failure never is.

## What it never holds

A password, a token, a key, a cookie, a header, a request's body, the path of an address nor its other parameters: a line is made from the server's name alone (`http::asked`, `Line::at_host`), so that a secret address (a subscribed calendar's, a picture's) never shows. A server's words lose the account's own secrets, and the addresses they quote are cut to their server's name (`Line::failed`). A map's tile says the tile server, never which tile, which would say the place.

**Kept on this device alone**: `<state>/connections/connections.jsonl`, one JSON line each, sealed with the profile ([store.md](store.md)), in no part of the sharing. Past 4 MB (1 MB on a phone) it is set beside as `connections.old.jsonl`, in the place of the one before. **Where the profile is not sealed**, a line is kept in its private form (`Line::private`): without the login, the words typed, the names asked nor the server's words; the lines written before the seal was taken off are brought to that form at the next line written.

One thread writes the lines, in their order (`Log::write`): no request waits for the log, nor fails by it. A line that cannot be written is dropped, and so is one that finds 2,000 others waiting. A program that ends, a phone's step and a reader wait for the lines given before, two seconds at most (`connections::settle`). Each line is one write on a file opened to append, so the window, a phone's steps and `sioul sync` write to the same file.

## Where it is written

At the [doors](servers.md#what-each-connection-trusts-and-its-door-061), never by what asks:

- **HTTP** (`sioul_sync::http`): the door's middleware. A request says more in its extensions: `Whose`, `Sent` (its body's size), a `Round`. An answer's body is read through a counter, so its line is written when the body ends, fails or is let go; the length an answer said is asked of `http::content_length`, which the counter would hide.
- **IMAP** (`imap::connect`) and **SMTP** (`send::send`), their bytes counted as they pass.
- **The DNS**: the checks of the senders (`verify`) and an account's discovery. A question that had no answer at all is not counted among the senders' checks.
- **freshclam**, the one other program that reaches the network for Sioul.
- **The sign-in pages** Sioul opens: in the browser, a line once it came back (`passage::page`); in the sign-in window, a line per page (`SignInWindow.qml`), its host alone.
- **The map's tiles** pass through this device's own relay (`tiles`) and the HTTP door.

A new way out fails the scan of `network_doors_tests` until it goes through a door. A new part is named in `connections::PARTS`, with its two messages in each language.

**Not written**: the Sites, where Sioul is a browser and a site's own requests are the site's; the links opened in the person's browser; what a sign-in page loads itself; a sign-in page opened on a phone's own screen (`SignIn.java`), for now; a whole site captured by the web view for a bookmark.

## Reading it

| Reader | What it gives |
|---|---|
| **The status line** (`ConnectionsPopup.qml`) | A press on its sentence: that sentence whole, then the last twenty, the newest first. A long press on a touch screen still says the sentence whole. |
| **Settings ▸ Problems ▸ Last connections…** | The same, when nothing is said in the line. |
| `sioul connections` | The same in the terminal. `-n`, `--failed`, `--part`, `--host`, `--json` |
| **An AI agent**, `connections` ([mcp.md](mcp.md#connections)) | The same behind the settings' row, without the words typed, the names asked nor the server a message or a bookmark names |
| `connections::json` | The rows for a program |

The window reads it off its own thread (`sioul.ask("connections")`).

## Tests

`connections::tests` (two lines for a failure then a success; lines alike are one row; a round; no secret nor address in an error; the private form; the file set beside), `http::tests` (`a_failure_then_a_success_write_two_lines`, `a_request_s_line_holds_no_secret`), `tiles::tests` (a tile through the relay writes one line, never which tile), and the window's `tst_linepopups.qml` and `tst_issues.qml`.
