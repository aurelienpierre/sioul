# Yahoo and AOL: mail signed in on their own page

Yahoo decides for each account whether it may make an app password ([research.md](research.md), finding 92). The other way in is Yahoo's own sign-in, OAuth 2.0, whose access token opens IMAP and SMTP (SASL XOAUTH2), as Google's and Microsoft's do ([google.md](google.md), [microsoft.md](microsoft.md)).

**What is built**: the sign-in itself, in `sioul-sync`, tried against stand-ins. **What is not**: the button in Accounts and the command line's `--auth yahoo`. Yahoo gives access to mail only to applications it approved, on request, with no delay said and a refusal possible; Sioul has no approval yet, so nothing offers this sign-in, and the app password stays the way.

## The sign-in
A native application's (RFC 8252), as the two others, through the same door (`loopback.rs`):

1. The page opens in the system's browser: `https://api.login.yahoo.com/oauth2/request_auth` (AOL: `https://api.login.aol.com/…`) with `client_id`, `redirect_uri=http://127.0.0.1:<port>`, `response_type=code`, `scope=mail-w`, PKCE's S256 challenge and a random `state`.
2. Sioul waits on `127.0.0.1` for five minutes at most; Cancel stops it. An answer whose state is another sign-in's is said so in the browser, and the wait goes on.
3. The code is traded at `/oauth2/get_token`: `client_id`, `code`, `redirect_uri`, `grant_type=authorization_code`, `code_verifier`. No secret, unless the build carries one, in case Yahoo grants only an application that has one.
4. The answer does not say whose mailbox it is: the mail server's own login decides, and is tried before an account is kept.

**One scope**, `mail-w`: reading and sending. Thunderbird, K-9 Mail and FairEmail ask it alone and read mail with it.

**Yahoo and AOL are two of everything** (`yahoo::Namespace`): an application, a sign-in server, mail servers, a name in the keyring. A token of one is never sent to the other.

## The grant and its refresh
- **Where**: the system keyring only, under `yahoo-mail:<login>` or `aol-mail:<login>`: the application's id, the refresh token, the time of the sign-in. The access token stays in memory, until a minute before its end. `Debug` prints neither.
- **One at a time**: Yahoo may give a new refresh token at a refresh and end the one before it (Microsoft lets the old one live). Sioul's processes therefore refresh under one lock (`yahoo-turn` in the state folder, in which nothing is written), and each reads the grant once it holds it. Threads whose token was refused at the same time ask once.
- **Never lost**: the new token is kept before the access token is used. When the keyring refuses the write, the new one stays in memory, is used at the next refresh, and is written then.
- **Who gets a token**: the namespace's own sign-in server, over HTTPS, no redirect followed; and its mail servers, named exactly: `imap.mail.yahoo.com`, `export.imap.mail.yahoo.com`, `smtp.mail.yahoo.com`, or `imap.aol.com`, `smtp.aol.com` (`OAuth::may_reach`). An account whose settings name another server gets nothing, said.
- **Given back**: `yahoo::forget` posts the refresh token to `/oauth2/revoke`, then forgets it here whatever the answer.

## Errors, in words

| Yahoo says | Sioul says |
|---|---|
| `invalid_grant` | sign in to Yahoo again (or to AOL) |
| `access_denied`, on the page | you declined on the sign-in page |
| `invalid_client`, `unauthorized_client`, `invalid_scope` | Yahoo no longer gives this version of Sioul access to mail |
| anything else | "Yahoo: <status> <error>" |

## Not tested against Yahoo itself
Everything here: the page, the redirect to `127.0.0.1` (Yahoo registers it for each application, and granted that shape to Thunderbird in May 2026), the code, the refresh and whether the old token ends at once, IMAP and SMTP with a real token, giving the access back.

## Not built
- The window's button, the command line's sign-in, the builds' variables on the servers that make them: once Yahoo has answered.
- A large folder: Yahoo's servers start in a mode where a folder above their limit shows only part of its messages, the whole needing `UIDONLY` (RFC 9586). Whether Sioul misses old mail there needs a real account.
- Yahoo's calendars and contacts: other scopes, other approvals.

## Files
- `crates/sioul-sync/src/yahoo.rs`: the sign-in, the grant, the refresh, the refusals.
- `crates/sioul-sync/src/sasl.rs`: `OAuth::Yahoo`.
- `crates/sioul-sync/src/discover.rs`: Yahoo's and AOL's servers.

## Sources
Read on 29 December 2026.
- Yahoo Sender Hub, "Developer Access" (who may read mail) and "Yahoo IMAP/SMTP Exchange using OAUTH2" (scopes, the two namespaces, the limited mode): <https://senders.yahooinc.com/developer/developer-access/>, <https://senders.yahooinc.com/developer/documentation/>
- Yahoo Developer Network, "Authorization Code Grant Flow" (a new refresh token may end the old one): <https://developer.yahoo.com/oauth2/guide/flows_authcode/>
- Yahoo, OpenID discovery document (the endpoints, S256): <https://api.login.yahoo.com/.well-known/openid-configuration>
- Mozilla, bugs 1999291 (public client with PKCE) and 2043258 (`http://127.0.0.1` with a free port): <https://bugzilla.mozilla.org/show_bug.cgi?id=1999291>, <https://bugzilla.mozilla.org/show_bug.cgi?id=2043258>
- Thunderbird, `OAuth2Providers.sys.mjs` (the scope asked): <https://github.com/mozilla/releases-comm-central/blob/master/mailnews/base/src/OAuth2Providers.sys.mjs>
