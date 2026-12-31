# The sealed store's format

What a program needs to open what Sioul seals on a computer, without Sioul: every name, every byte, every key. The design, its guarantees and its reasons are in [the sealed store](store.md). A second reader, in Python, which shares none of Sioul's code, is in the repository: `tools/open-store.py`. A test makes a store with Sioul, opens it with that program by each way back, and compares every file with what `sioul store export` writes, so that this page, the program and Sioul stay in step.

This is **format 1**, the only one so far. `store.toml` says it. A reader refuses any other number: a part that changes meaning changes that number.

## Opening a store without Sioul {#opening}

```
python3 tools/open-store.py HOME --list            the files it holds
python3 tools/open-store.py HOME --to FOLDER       every file, in clear
```

`HOME` is a home folder or a copy of one (`.config/sioul`, `.local/share/sioul`, `.local/state/sioul`, `.cache/sioul`), or a folder holding `config`, `data`, `state` and `cache`; `--config`, `--data`, `--state` and `--cache` name them one by one, for Windows' and macOS' own places. It asks for the passphrase kept in Settings ▸ Sealing, or for the recovery code with `--code`. It writes nothing into the profile. Clients' files come with `--clients`; the kept passphrases of OpenPGP keys never do. It needs Python 3.11 and PyNaCl.

With no way back kept, the key is in the system's keyring alone, and only that keyring opens the store.

## The pieces it is made of {#pieces}

All of them are published standards:

| Piece | Where it is defined | Used for |
|---|---|---|
| XChaCha20-Poly1305 (a key of 32 bytes, a nonce of 24, a tag of 16) | `draft-irtf-cfrg-xchacha`; libsodium's `crypto_aead_xchacha20poly1305_ietf` | everything sealed |
| HKDF-SHA-256 | RFC 5869 | the working keys, from the root key |
| HMAC-SHA-256 | RFC 2104 | the files' names on the disk |
| Argon2id 1.3 | RFC 9106 | a passphrase's key |
| OpenPGP | RFC 9580 | a security key's way back |
| gzip | RFC 1952 | contents, before they are sealed |

Below, `‖` joins bytes, `US` is the byte `0x1f`, `u16`, `u32` and `u64` are unsigned and big-endian, `i64` is signed and big-endian, and **sealed(key, bound, plain)** is a random nonce of 24 bytes followed by XChaCha20-Poly1305's output for `plain` with `bound` as its associated data. Base64 is the standard alphabet with its padding.

## Folders {#folders}

A profile has four folders, called **roots**: `config`, `data`, `state`, `cache`. Each holds a folder `sealed/`, where its files are. A file's **logical path** starts with its root's name and uses `/`: `config/config.toml`, `data/records/people.toml`. The store's own few files have paths starting with another word: they lie in `config`'s `sealed/`, and a reader passes them over.

Some files may lie beside, in clear, at their ordinary places: those not sealed yet when a sealing was stopped, and folders kept in clear on purpose. They are read as they are.

## `store.toml` {#store-toml}

In clear, in the `config` folder, with a second copy at `data/sealed/store.toml`:

```toml
format = 1
id = "32 hexadecimal digits"
check = "base64"

[wrapped]              # only where the system has no keyring
salt = "base64"        # 16 bytes
memory_kib = 65536
passes = 3
key = "base64"

[[ways]]               # one for each way back kept
kind = "passphrase"    # or "code", or "card"
made_ms = 1764547200000
salt = "base64"        # these three for a passphrase alone
memory_kib = 65536
passes = 3
key = "base64"
```

`check` = sealed(check key, `sioul-store check` ‖ US ‖ id, `sioul-store check 1` ‖ US ‖ id). A key that opens it is this store's.

## The ways back {#the-ways-back}

The **root key** is 32 random bytes. The system's keyring holds it under the name `Sioul store <id>`. Each way back holds it sealed under another secret:

- **Passphrase**: the wrapping key is Argon2id(passphrase in UTF-8, salt, `memory_kib`, `passes`, one lane, 32 bytes); `key` = sealed(wrapping key, `sioul-store way back` ‖ US ‖ `passphrase` ‖ US ‖ id, root key). Sioul never writes more than 65536 KiB and 3 passes: a reader refuses more.
- **Recovery code**: 52 characters of Crockford's base32 (`0123456789ABCDEFGHJKMNPQRSTVWXYZ`), 32 bytes, the last 4 bits being padding. Read in any case, spaces and dashes passed over, `O` as `0`, `I` and `L` as `1`. The wrapping key is HKDF-SHA-256(secret: those 32 bytes, salt: id, info: `sioul-store recovery code`); `key` = sealed(wrapping key, `sioul-store way back` ‖ US ‖ `code` ‖ US ‖ id, root key).
- **Security key**: `key` is an armored OpenPGP message to the card's encryption key, whose content is the root key's 32 bytes. With the card known to GnuPG: save that value in a file, then `gpg --decrypt way.asc | python3 tools/open-store.py HOME --key-stdin --to FOLDER`.
- **`[wrapped]`**: as the passphrase's, bound to `sioul-store wrapped` ‖ US ‖ id.

## The working keys {#keys}

Each is HKDF-SHA-256(secret: root key, salt: id as text, info), 32 bytes:

| Key | Info |
|---|---|
| sealing | `sioul-store 1: sealing` |
| naming | `sioul-store 1: naming` |
| lines | `sioul-store 1: lines` |
| check | `sioul-store 1: check` |

## Names {#names}

Every sealed file has a **role**, a path, a generation and a copy (0, or 1 for the second one):

| Role | Number | Its path | Its generation |
|---|---|---|---|
| A file | 1 | the logical path | the file's |
| A folder's manifest | 2 | the folder's path | 0 in the name |
| A folder's journal | 3 | the folder's path | 0 in the name |
| A file of lines | 4 | the logical path | the file's |
| A root's list | 5 | the root's name | 0 in the name |
| A lock | 6 | nothing to read | |

Its name is the base32 (RFC 4648, lower case, no padding: 52 characters) of HMAC-SHA-256(naming key, `sioul-store 1` ‖ US ‖ role as a byte ‖ US ‖ path in UTF-8 ‖ US ‖ generation as u64 ‖ US ‖ copy as a byte). It lies at `sealed/<the first two characters>/<the other fifty>`. What a disk holds beside these (`.locks`, `.aside`, unfinished writes) is passed over.

## A blob {#blob}

Files, manifests and roots' lists. A clear **header** of 28 bytes:

| Bytes | What |
|---|---|
| 0–12 | `sioul-sealed` and a line feed |
| 13 | the format, 1 |
| 14 | the role |
| 15 | the copy |
| 16–19 | the size of a piece, u32 (65536; a reader accepts 1 to 16 MiB) |
| 20–27 | the generation, u64 (for a manifest or a list, its own) |

Then **pieces**, one after the other: a u32, whose highest bit says the last piece and whose other bits give the length of what follows, then sealed(sealing key, header ‖ US ‖ `sealed` ‖ US ‖ the file's own name of 52 characters ‖ US ‖ the piece's index as u64 ‖ 1 if it is the last, else 0, content).

- **Piece 0** says what the blob is: a byte 1; a byte, 1 if the content is compressed; the path's length as u16, then the path; when it was written, in milliseconds since 1970, as i64; the length of the writer's name as a byte, then that name; zeros up to a multiple of 512 bytes.
- **The next pieces** joined are the content: a gzip stream if piece 0 says so, else the bytes themselves.
- **The last piece** is the content's size as u64, before compression. Nothing follows it.

## A file of lines {#lines}

Files that only grow, and journals. Text, each line ending with a line feed:

- the first, in clear: `sioul-lines 1 <role> <generation>`;
- then one for each line: its number, a space, and the base64 of sealed(lines key, `sioul-lines` ‖ US ‖ bound ‖ US ‖ generation as u64 ‖ US ‖ number as u64, the line). **Bound** is the file's own name of 52 characters for a file of lines, and `journal` ‖ US ‖ the folder's path for a journal.

Line 0 holds what piece 0 of a blob holds. The file's text is its lines 1, 2, 3… in order, each followed by a line feed. What follows the last line feed is a line whose writing was cut: it is dropped. A line that does not open is that line lost, no other.

## Which file is current {#manifests}

**A root's list** (role 5, two copies) is a blob holding JSON, `{"folders": ["config", "config/rules", …]}`: the newer of the two that opens.

**A folder's manifest** (role 2, two copies) is a blob holding JSON, `{"entries": {name: record, …}, "top": the highest generation given}`. A record:

| Field | What |
|---|---|
| `g` | the current generation |
| `s`, `z` | its size, and its sealed size |
| `h` | the first half of its sealed bytes' SHA-256, in hexadecimal: 32 digits |
| `t`, `o` | when it was written, in milliseconds, and by which part of Sioul |
| `k` | 1 for a file of lines (role 4), else nothing |
| `tw`, `th`, `tz` | a second copy exists (copy 1), its hash and size |
| `rm` | removed: it is no longer a file, its earlier versions alone are kept |
| `b` | the generation of the earlier version the file was read as when this content was written over a damaged current copy; the largest number when none opened; left out otherwise. The sharing takes it off once it has asked the other devices for what that version lacked. A Sioul that does not know it ignores it |
| `v` | the earlier versions, the newest first, each with `g`, `s`, `z`, `h`, `t`, `o` |
| `a` | attributes (a message's flags) |
| `d` | generations found damaged |
| `nv`, `nc` | never versioned; never compressed |
| `lc` | for a file of lines, the number of its last line |

A field missing is nought, false or empty. A field not in this table is from a later Sioul and is passed over.

**A folder's journal** (role 3) holds the changes since the manifest, a JSON object for each line: `{"P": [name, record]}`, the file as it is now; `{"D": name}`, a file gone; `{"R": [old name, new name, record]}`, a file renamed. It applies to the manifest whose generation it has. Older than the manifest, it is in it already. With no manifest and generation 0, it says everything.

**To read a file**: the blob of role 1 at generation `g`, copy 0, its bytes held to `h`; else copy 1 if `tw`; else its earlier versions, which are not the file as it was last. For `k` = 1, the lines of both copies put together.

**When a list is lost** (no copy opens, or a line of the journal does not), it is made again from the files: every file's name opens it, piece 0 or line 0 says its path, and the highest generation of a path that opens is its content.
