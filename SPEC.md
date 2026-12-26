# Offline: specification

Written 2026-12-26 from `offline-tools-platform-idea.md` and the owner's answers of that day. Section 10 says in which order it is built; milestone 1 is done.

Release 1 is specified in full: sync with Planfile as the first client, accounts with recovery keys, and an MCP server inside the same app, with which an AI assistant works on the boards a person connects. What comes after it is outlined in section 13.

MUST, SHOULD and MAY are requirements in the usual sense.

## 1. What this is

Offline is a small service and a set of parts for tools that work without it. A tool such as Planfile is one HTML file that keeps its data on the person's device. Offline adds sync between devices, a copy kept elsewhere, and a way for AI assistants to work with the same data.

Three rules decide every doubtful case:

1. **The tool works without the service.** Nothing a tool does today may start to need an account or a connection. Saving to a file or to one's own storage stays free and complete.
2. **The service stores only data, and cannot read a Private workspace.** It never holds an app or HTML from a user. A Connected workspace (9.1) can be read by the service, because its owner chose that.
3. **Losing work is the worst failure.** When two devices disagree, both sides are merged. When something cannot be saved, the person is told and the work stays on the device.

### Not in release 1

A sign-in with OAuth for AI clients, connectors to other services, an MCP server for boards that are not on Offline, a hosted copy of the tools, the offidia plugin, sharing with other people, attachments, payments, passkeys and two-factor sign-in.

## 2. Decisions

| # | Decision | By |
| --- | --- | --- |
| D1 | The service lives at `offline.2f8e.com` and hosts sync data. Apps are not stored per user | Owner |
| D2 | 100 MB free. More, "maybe 1g or more", is paid later | Owner |
| D3 | The MCP server is built into Offline: a part of the same app and container, not a program of its own. It is open source, and running the image is enough to have it, without cloning anything | Owner |
| D4 | Each workspace is Private or Connected, chosen by the person. Private is the default. The MCP server sees Connected workspaces only | Owner |
| D5 | Somebody who loses the password, the recovery key and every connected device loses the synced copy of a Private workspace for good. **Strong warnings say so** (section 6) | Owner |
| D6 | The server is built with Laravel for Rust | Owner |
| D7 | Release 1 is sync and the MCP server | Owner |
| D8 | Versions are year.month.release, as in Planfile | Owner |
| D9 | A person's password never reaches the server, not even at sign-up | Proposed |
| D10 | A connected tool keeps only the key of its own workspace, not of the account (5.4). It costs one password entry per workspace | Owner ("I'd think yes") |
| D11 | **No code of any tool is in this repository.** Each tool publishes an agent file of its own; Offline has a list of allowed ones and an engine that runs them (9.3) | Owner |
| D18 | An assistant is offered only the actions of tools whose workspaces the person ticked for it (9.2) | Owner |
| D19 | Later, other people can add tools of their own. How is outlined in 9.8, so that nothing built before stands in the way | Owner; the outline is proposed |
| D12 | SQLite for accounts and versions, files or S3 for encrypted bodies | Proposed |
| D13 | The service is a Docker app by default. It runs on the owner's Docker host behind their reverse proxy, and is deployed and updated through Dockge (7.8). They also have S3 storage of their own | Owner |
| D14 | The server's source is public too. Everything is MIT | Owner |
| D15 | Seven days of versions are free, and starting an account again waits seven days | Owner |
| D16 | Planfile gets to save to a file and to Offline at the same time (13.6) | Owner |
| D17 | Sign-up is by invitation at first | Owner |

Proposed decisions hold unless the owner changes them. Section 14 lists what is still open.

## 3. Repositories and parts

```
offline/                     new repository
  SPEC.md
  server/                    Laravel for Rust: API, MCP, account pages, periodic jobs
  client/                    offline-client.js: keys, envelope, API calls. No dependencies
  Dockerfile                 builds the server image
  compose.yaml               the stack to paste into Dockge, with .env.example
  tests/                     end-to-end tests over the parts

planfile/                    existing repository
  src/platform/offline.js    the new place to save (section 8)
  src/platform/offline-client.js   vendored from client/
  planfile-agent.js          built from its source, attached to each release (9.4)
```

- `offline-client.js` uses only what browsers and Node 22 share: `fetch`, `crypto.subtle`, `CompressionStream`. It touches no `window`, `document` or `localStorage`. The account pages and Planfile use this one file. The server has a second implementation of the envelope in Rust, for Connected workspaces only; the same test vectors hold both together.
- **Vendoring.** Planfile keeps a copy of `offline-client.js` with the version and SHA-256 it came from, and its tests fail when the copy differs. It is never edited by hand.
- Work in `planfile/` follows that repository's rules: no dependencies, the 2 MB build limit, tests by milestone, and an entry in `docs/DECISIONS.md` for each choice.
- **Laravel for Rust is a beta (0.5.0 in the reader project).** Pin the exact version. Do not write framework code from memory: read the Markdown docs bundled in the crate first. Where they disagree with this file about the framework, they win.

## 4. What the encryption protects

| Somebody who has | Can | Cannot |
| --- | --- | --- |
| The server's database and files | See e-mail addresses, times, sizes, the number of workspaces and devices, IP addresses in logs; guess weak passwords offline, slowly | Read a workspace or its name. For Connected ones that holds as long as `CONNECT_KEY` (7.8), which is in neither, is not known too |
| The network | See that somebody uses the service | Read or change anything (https) |
| Control of the running server | All of the first row; read Connected workspaces; refuse service, delete data, hand out an older version; serve altered account pages that steal a password typed there | Read data without such a page, or forge a version |
| A connected device | Read and change the workspaces connected there | Reach the account's other workspaces |
| The e-mail account only | Start a reset, which waits 7 days and can be cancelled (5.6) | Read anything |

The altered account page is a real limit of encryption in web pages. The privacy text on the site MUST name it. Planfile itself comes from its own release, so a sign-in typed into Planfile does not depend on pages from the server.

A workspace on the device is not encrypted by Offline, exactly as a Planfile file on disk is not.

## 5. Accounts and keys

### 5.1 The keys

| Key | What it is | Where it is |
| --- | --- | --- |
| Password | Chosen by the person, at least 12 characters | Their memory. Never sent |
| Account key | 32 random bytes | On the server, wrapped twice: by the password and by the recovery key |
| Recovery key | 20 random bytes, shown once | Wherever the person keeps it |
| Workspace key | 32 random bytes, one per workspace | On the server, wrapped by the account key; on each device connected to that workspace |

### 5.2 Derivation

All of it is WebCrypto. PBKDF2 is chosen over Argon2 because browsers offer it without a library.

```
root      = PBKDF2-HMAC-SHA256(NFKC(password), salt, iterations, 32 bytes)
authKey   = HKDF-SHA256(root, info "offline/1 password auth", 32 bytes)      sent to the server
wrapKey   = HKDF-SHA256(root, info "offline/1 password wrap", 32 bytes)      never sent

recAuth   = HKDF-SHA256(recovery bytes, info "offline/1 recovery auth", 32 bytes)
recWrap   = HKDF-SHA256(recovery bytes, info "offline/1 recovery wrap", 32 bytes)

wsWrap    = HKDF-SHA256(account key, info "offline/1 workspace wrap", 32 bytes)
```

- `salt` is 16 random bytes per account, new with every password. HKDF uses an empty salt.
- `iterations` starts at 600,000. The client MUST refuse fewer than 600,000 and more than 10,000,000, whatever the server says: a hostile server could otherwise ask for a cheap derivation, or freeze the page.
- The server stores `authKey` (base64url, 43 characters, so within bcrypt's 72 bytes) as a bcrypt hash, and `recAuth` as a SHA-256 hash, which is enough for a random value.
- Keys are wrapped with AES-256-GCM and a random 12-byte IV. The additional data is `"offline/1 " + purpose + " " + id`. For the account key, `id` is the account id, which the client makes at sign-up. For a workspace key it is the workspace id.
- The recovery key is written as 32 characters of Crockford base32 in groups of four, plus a ninth group that is a checksum. Reading it ignores case, spaces and hyphens, and takes `O` for `0` and `I` or `L` for `1`. A wrong checksum is reported as a typing mistake before anything is sent.

### 5.3 Signing up and signing in

**Sign-up** happens on the account pages:

1. The person opens an invitation link (below), and gives an e-mail address and a password. Common passwords and those that contain the address are refused.
2. The page makes all keys, shows the recovery key, and passes warning W1 (section 6).
3. Only then does it send the address, salt, iterations, `authKey`, `recAuth` and both wrapped copies of the account key.
4. A link in an e-mail confirms the address. Until then no workspace can be made. The page gives the same answer for an address that already has an account; that address gets an e-mail saying so.

**Invitations.** `offline invite [--days 14]`, a command in the container (`docker compose exec offline offline invite`, or the terminal in Dockge), prints a link with a random code. A code makes one account and is stored as a SHA-256 hash. `SIGNUP=invite` is the default setting and `SIGNUP=open` drops the need for a code. Without a valid code the sign-up page says that sign-up is by invitation, and the API answers 403.

**Sign-in**, in any client:

1. `POST /sessions/params` with the address gives salt and iterations. An unknown address gets a stable made-up salt (an HMAC of the address with a server secret), so the answer does not tell who has an account.
2. The client derives `authKey` and sends it. The server checks it in the same time for unknown addresses.
3. The answer holds a short-lived **session token** (1 hour) and the account key wrapped by the password. The client unwraps it and keeps both in memory only.

### 5.4 Connections: what a device keeps

A tool does not stay signed in to the account. It signs in once, the person picks a workspace, and the client then makes a **connection**:

- a token for that workspace only, with the right to `read` or to `write`;
- the key of that workspace.

These two are kept on the device. An AI client gets a connection too, of kind `agent`: a token without a key, which works at the MCP address only (9.2). The password, the account key and the session token are forgotten when the sign-in form closes.

The reason is where Planfile runs: every page opened from disk shares one `localStorage` in some browsers (Planfile decision 44). An account key there would open every workspace to any HTML file the person opens. A connection opens one.

What follows from it:

- Connecting a second workspace asks for the password again.
- A connected device cannot restore the account key or show a new recovery key. It still holds its own workspace in full, so after a reset it can put that workspace back (5.6).

Tokens are `ofl_` and 32 random bytes in base64url. The server stores the SHA-256. A connection not used for 180 days ends. The account pages list connections by name, workspace, right and last use, and end any of them at once.

Ending a connection stops further access. It cannot take back what the device already has, and the page says so.

### 5.5 Changing the password, making a new recovery key

Both need the current password, on the account pages. The account key stays; it is wrapped again. The replaced wrapped copy and hash are deleted. A changed password ends all sessions but leaves connections, and the page offers to end those too.

### 5.6 Forgotten password

| The person still has | What happens |
| --- | --- |
| The recovery key | A link by e-mail, then the recovery key, then a new password and a new recovery key. Nothing is lost |
| Neither, but a connected device | The account is **started again** (below). The device keeps its workspace and offers to upload it under the new account key |
| Nothing | The account is started again. The synced copies are gone for good |

**Starting again** MUST be hard to do by accident and useless to somebody who only has the e-mail account:

1. A link by e-mail leads to warning W4. The person types `DELETE MY SYNCED COPIES`.
2. The account waits 7 days. An e-mail goes out at once and on day 6, each with a link to cancel. Signing in with the password or using the recovery key cancels too. Sync goes on as before during the wait.
   Every connected tool shows the pending deletion with its date, because the mailbox may be in the wrong hands. The server sends the date with each answer to a connection (`Offline-Restart-At`). A connection cannot cancel it, but the notice says how to, and offers "Save a copy on this device".
3. After it, all workspaces, versions, wrapped keys and connections are deleted. The person sets a new password and gets a new recovery key.

An e-mail link alone MUST never give access to a wrapped key, a body or a token.

## 6. The warnings

The owner asked for strong warnings (D5). They are part of the product, tested like any other feature. Each one says what is lost, when, and what prevents it. None of them can be dismissed by a stray click or Enter.

| # | Where | What it takes to go on |
| --- | --- | --- |
| W1 | Sign-up, with the recovery key | Copy, download or print it; then type two of its groups, picked at random; then tick the sentence below |
| W2 | Making a Private workspace, or connecting the first one | A button that names the consequence. The form offers "Save a copy on this device" next to it |
| W3 | Showing a new recovery key | As W1. The page says that the old key no longer works |
| W4 | Forgotten password without a recovery key | The typed sentence and the 7 days of 5.6 |
| W5 | Ending the last connection of a workspace, or deleting a workspace | The name of the workspace, typed. The account page says when its last version was saved |
| W7 | Making a workspace Connected | A button that names the consequence: "The service can read this workspace from now on, also the versions of the last 7 days and what is in backups. What an AI assistant reads goes to its provider." |
| W6 | Account pages, always visible | One line with the date the recovery key was made, and "Check my recovery key", which tests a typed key without changing anything |

W1 reads:

> **We cannot recover this for you.**
> Your workspaces are encrypted with keys that only you have. If you lose your password and this recovery key, and no device is still connected, the synced copies are gone for good. Nobody can bring them back, and that includes us.
> Keep the recovery key somewhere other than this device: on paper, or in a password manager.
>
> ☐ I understand that nobody can restore my synced workspaces without my password or this key.

W4 reads:

> **This deletes every synced workspace in your account.**
> Without your password or recovery key they cannot be read, by you or by us. Copies saved as files on your devices are not touched. If a device is still connected, open the workspace there first and save a copy.

The e-mail that confirms an address repeats the first paragraph of W1. No e-mail ever contains or asks for a recovery key.

## 7. The server

### 7.1 The envelope

A body is what the server stores for one version of a workspace: binary, made by the client.

```
bytes 0-3     "OFL1"
byte  4       algorithm: 1 = AES-256-GCM
byte  5       flags: bit 0 = the plain text is gzip
bytes 6-9     epoch, unsigned, big-endian: which workspace key. Always 1 in release 1
bytes 10-17   revision, unsigned, big-endian
bytes 18-29   IV, random
bytes 30-     ciphertext and tag
```

- Additional data: bytes 0 to 29, then `"offline/1 body " + workspace id` in UTF-8. A body moved to another workspace, or given another revision, does not decrypt.
- The plain text is a tool's data text, for Planfile the JSON of `docs/FORMAT.md` section 3. The server is told a `tool` id (`planfile`) and nothing else about it.
- A client MUST refuse an unknown algorithm or flag, and stop unpacking at 64 MB.
- The workspace's name is encrypted separately with the workspace key, so that a list can be shown without loading bodies.

### 7.2 Tables

| Table | Fields |
| --- | --- |
| `accounts` | `id`, `email` (unique, lower case), `verified_at`, `salt`, `iterations`, `auth_hash`, `rec_auth_hash`, `key_by_password`, `key_by_recovery`, `recovery_made_at`, `restart_at` (5.6), `quota_bytes` (default 100,000,000) |
| `invitations` | `code_hash`, `expires_at`, `used_at` |
| `sessions` | `id`, `account_id`, `token_hash`, `expires_at` |
| `workspaces` | `id` (random, made by the client, never used twice), `account_id`, `tool`, `mode` (`private` or `connected`), `server_key` (Connected only: the workspace key, wrapped with `CONNECT_KEY`), `epoch`, `wrapped_key`, `name_enc`, `rev`, `body_id`, `size`, `saved_at` |
| `connections` | `id`, `account_id`, `token_hash`, `name`, `kind` (`app` or `agent`), `time_zone` (`agent` only), `last_used_at` |
| `connection_workspaces` | `connection_id`, `workspace_id`, `can_write`. One row for an `app`, one or more for an `agent` |
| `versions` | `id`, `workspace_id`, `rev`, `body_id`, `size`, `saved_at`, `connection_id` |

SQLite with WAL. Bodies are objects named by a random `body_id` on a disk of the framework's storage module: local files or S3. A body is never changed after it is written.

### 7.3 The API

Under `https://offline.2f8e.com/api/v1`. JSON, except bodies. **Auth** says which token: S a session, C a connection.

| Request | Auth | Does |
| --- | --- | --- |
| `POST /accounts` | invitation code | Sign up |
| `POST /accounts/verify` | | Confirm the address with the code from the link |
| `POST /sessions/params`, `POST /sessions` | | Sign in (5.3) |
| `DELETE /sessions/current` | S | Sign out |
| `GET /account` | S | Quota, use, date of the recovery key, waiting restart |
| `PUT /account/password`, `PUT /account/recovery` | S and `authKey` again | 5.5 |
| `POST /recovery/mail`, `/recovery/open`, `/recovery/finish` | code from the link | Recovery with the recovery key. `open` wants `recAuth` and only then gives the wrapped key |
| `POST /restart`, `DELETE /restart` | code from the link | Start again, cancel it (5.6) |
| `DELETE /account` | S and `authKey` again | Delete the account at once, after W5 |
| `GET /workspaces`, `POST /workspaces` | S | List; create with `{ id, tool, wrapped_key, name_enc }` |
| `PUT /workspaces/{id}/connected`, `DELETE …/connected` | S and `authKey` again | Give the server the key of this workspace; make it Private again (9.1) |
| `DELETE /workspaces/{id}` | S and `authKey` again | Delete with all versions |
| `GET /connections`, `POST /connections`, `DELETE /connections/{id}` | S | 5.4 |
| `DELETE /connections/current` | C | A device disconnects itself |
| `HEAD`, `GET`, `PUT /workspaces/{id}/body` | C | 7.4 |
| `PUT /workspaces/{id}/name` | C, write | Replace `name_enc` |
| `GET /workspaces/{id}/versions`, `GET …/versions/{rev}` | C | Kept versions, and the body of one |

An error is `{ "error": { "code": "…", "message": "…" } }`. A workspace that belongs to somebody else answers 404, like one that does not exist.

### 7.4 Reading and writing a body

- **The version** is the revision, and the id of the body, as a strong ETag: `"r42-<body id>"`. The body id matters: after a restore from backup the server can reach revision 42 a second time with other content, and a device that remembers the first one must not take it for the same. A new workspace has revision 0 and no body: `GET` and `HEAD` answer 404.
- **`PUT` MUST carry a condition**: `If-Match` with the whole ETag, or `If-None-Match: *` for the first body. Without one it is 428.
- The revision inside the envelope MUST be one more than the current one, else 422. The server reads bytes 0 to 17 and nothing after them.
- **The check and the change are one step.** The server writes the new body object, then runs in one transaction `update workspaces set rev = 43, body_id = <new> where id = … and rev = 42 and body_id = <the one in If-Match>` and adds the row in `versions`. No row changed means 412, and the new object is deleted. Reading the revision first and writing it afterwards is a bug even when it passes the tests.
- `GET` with `If-None-Match` answers 304 when nothing changed.
- Answers with a body are `application/octet-stream` with `Cache-Control: no-store, no-transform`, so that no proxy compresses them and changes the ETag. (Planfile met this with Apache: its decision 46.)

| Status | Means | In Planfile |
| --- | --- | --- |
| 401 | The connection was ended | `E_SERVER_AUTH` |
| 403 | A read-only connection tried to write | `E_SERVER_REFUSED` |
| 404 | No such workspace, or no body yet | `E_SERVER_GONE` |
| 412 | Somebody else saved | `E_SERVER_MOVED` |
| 413, 507 | Body too large; quota used up | `E_SERVER_FULL` |
| 429, 5xx | Try later; `Retry-After` is honoured | `E_SERVER_DOWN` |

### 7.5 Where the framework's defaults do not fit

| Default | Needed |
| --- | --- |
| Bodies up to 2 MB | `LimitBody` of 16 MB on the body route. Planfile promises 10 MB of data text, and gzip usually makes it much smaller |
| 30 seconds per request | `Timeout` of 2 minutes there, as Planfile's clients wait |
| No exposed CORS headers | Expose `ETag`, `Retry-After` and `Offline-Restart-At` |
| CORS allows any header | Name them: `Authorization`, `Content-Type`, `If-Match`, `If-None-Match`. A literal `*` does not cover `Authorization` in browsers. Test it with a real browser |
| Session cookies | None on the API. A page from disk has the origin `null`, so any origin is allowed, `credentials` is `false`, and access rests on the bearer token alone (a `RequestGuard`) |

The account pages are the server's own pages. They have a strict Content Security Policy with no third-party script, font or image, and cannot be framed.

**The reverse proxy** in front of the server MUST:

- pass `ETag`, `If-Match`, `If-None-Match`, `Authorization`, `Origin` and `Retry-After` unchanged, and leave the CORS headers to the application, so that none is sent twice;
- not compress, cache or rewrite answers under `/api/`;
- take bodies of 16 MB, and wait 2 minutes;
- set `X-Forwarded-For` and `X-Forwarded-Proto`. Its address or Docker network goes into `TRUSTED_PROXIES`, which feeds `trust_proxies`. The default trusts nobody, and then the limits per IP count everybody as one visitor, so the server warns in its log when it sees forwarded headers from an address it does not trust. `"*"` is not used: anybody who reaches the port directly could then claim any address;
- keep the `Authorization` header and the query of links out of its own logs.

The checks of 11.2 on `ETag`, CORS and body size run once more through the real proxy before launch.

**Bodies on the owner's S3.** This is safe although that storage ignores `If-Match` (Planfile decision 55): every body has a new random name and is never written twice, and the check for a newer version is in the database. Bodies start on the server's disk, which is one thing less that can be down, and moving them later is a setting and a copy.

### 7.6 Quota and versions

- The quota counts the current body of every workspace. Kept versions do not count against it.
- When it is used up, saving is refused with 507. Reading, versions and deleting always work. The tool says how much is used and that the work is safe on the device.
- Versions kept: one per 5 minutes for the last hour, one per hour for a day, one per day for 7 days. Within each of these spans the latest is kept. The step from 5 minutes is applied at the save itself, a periodic job (7.8) does the rest. So a workspace has at most about 45 versions, however often it saves.
- All versions of an account together may take five times its quota. Above that the oldest go first.
- Restoring an old version is a merge or a separate copy in the tool, never a silent replacement: in a merge the later change wins, so an old version does not undo newer work. The tool opens it as a separate workspace.

### 7.7 Limits, logs, backups

- Rate limits: sign-in, parameters and recovery 5 per minute per address and 20 per minute per IP; `PUT` 60 per minute and `HEAD` 60 per minute per connection.
- Logs hold no address, token, key, code or body. IP addresses are kept for 14 days. `Authorization` is redacted.
- **Backups**: a nightly copy of the database first, then of the bodies, to two places: the owner's S3 storage, and an S3 storage somewhere else. The first stands in the same place as the Docker host, so fire, theft or a power surge can take both; it is there for quick restores. The two are written independently, so one that fails does not stop the other. A place that has had no good backup for 48 hours is reported by e-mail to the operator. The key for the second place may add objects but not delete them where the provider allows that, and old backups are then removed by a rule of the storage. Bodies are encrypted already; the database copy is encrypted before it leaves the server, with a key that is also kept off it. Objects that are no longer used are deleted 48 hours later, so every body a database copy names still exists. Backups are kept for 30 days, and the privacy text says that deleted data stays in them that long. A restore is rehearsed before launch.
- After a restore the server can be behind its clients. Because the ETag names the body (7.4), a client always notices: it reads, merges and saves, and nothing is thrown away. When the revision is lower than one it has seen, it also says so once.

### 7.8 Running it: one container

Deploying is pasting a compose file into Dockge and filling in an `.env`. Updating is Dockge's "Update" button, which pulls the image and recreates the container.

```yaml
services:
  offline:
    image: ghcr.io/2f8e/offline-server:${OFFLINE_VERSION:-latest}
    restart: unless-stopped
    env_file: .env
    ports:
      - "${OFFLINE_PORT:-8080}:8000"
    volumes:
      - data:/data
    read_only: true
    tmpfs:
      - /tmp
    cap_drop:
      - ALL
    security_opt:
      - no-new-privileges:true
    stop_grace_period: 40s
volumes:
  data:
```

| In `.env` | |
| --- | --- |
| `APP_URL` | `https://offline.2f8e.com` |
| `APP_KEY` | Made once with `docker compose run --rm offline key` |
| `CONNECT_KEY` | Made once like `APP_KEY`. Wraps the keys of Connected workspaces. Not in any backup |
| `TRUSTED_PROXIES` | The address or network of the reverse proxy |
| `SIGNUP` | `invite` (default) or `open` |
| `MAIL_…` | The mail provider |
| `BACKUP_S3_…`, `BACKUP2_S3_…` | The two places backups go to (7.7). With fewer than two, a warning in the log at every start |
| `BACKUP_KEY` | Encrypts the database copy |
| `OPERATOR_EMAIL` | Gets the reports about failed backups |
| `OFFLINE_VERSION`, `OFFLINE_PORT` | Optional |

Rules:

- **One container, one process.** SQLite needs no database container. Periodic work (thinning versions, ending old connections, the 7-day wait, backups) runs as the framework's ticks inside the server, so there is no cron and no second service. A tick starts counting anew at every restart, so each job keeps the time of its last run in the database and asks every few minutes whether it is due.
- **Never two at once.** The server holds a lock on `/data/offline.lock` and refuses to start while another one has it. The stack must not be scaled.
- **Everything to keep is in `/data`**: the database and the bodies. `/data` is on a local disk of the Docker host, not on a network share, where SQLite's WAL does not work reliably. The container writes nowhere else. It is a named volume and not a folder beside the compose file: Docker makes a missing folder as root, and the container, which runs as user 1000, could not write to it. A named volume takes its owner from the image. Deleting the stack together with its volumes deletes the data, and the README says so in bold.
- **Starting**: check the settings and name each one that is missing or wrong; copy the database when there are migrations to run, and keep the last five copies; run the migrations; serve. If a migration fails the server does not start, and the copy is untouched.
- **Going back**: set `OFFLINE_VERSION` to the earlier version. Migrations only go forward, so the release notes say in their first line when an earlier version cannot read the new database; then the copy made at the start has to be put back as well, and what was saved since is merged in again by the devices.
- **The image**: built in stages, a slim final image with the binary, `public/` and `resources/views/`; it runs without root; no secret is in any layer. It has a `HEALTHCHECK` that calls `/up` through a subcommand of the binary, so no `curl` is needed. `/up` does not look at the database by itself, so a failing database is found at the start.
- **Publishing**: a release, which is a tag such as `v2026.12.1`, builds the image on GitHub and pushes it as `<year.month.release>` and `latest`, for amd64 and arm64. Nothing is compiled on the Docker host. A push that is no release publishes nothing.
- An update interrupts the service for some seconds. Clients see `E_SERVER_DOWN`, keep the work and try again (8.2). Requests that are running get 30 seconds to finish (`SERVER_SHUTDOWN_TIMEOUT=30`, below the grace period above).
- Logs go to the container's output, where Dockge shows them, by the rules of 7.7.

## 8. Planfile as a client

### 8.1 A new place to save

`src/platform/offline.js` is one more service of `createCloud()`. The engine sees a file handle with the contract of `dav.js`: `getFile()` with `rev`, `createWritable()`, `server`, `pace`, and `E_SERVER_MOVED` when somebody else saved.

The engine works on whole HTML files, and Offline stores only data. The handle translates:

- **Reading:** decrypt, unpack, then `renderFile` with the app of the page that is running. The engine gets a complete file and never sees a different app in it.
- **Writing:** `extractDataText` from the HTML it is given, pack, encrypt with revision + 1, `PUT` with `If-Match`.

A lost answer needs no special case. If a `PUT` arrived but its answer did not, the retry gets 412, reads its own data back and finds nothing to merge.

**`createCloud()` needs a third kind of service.** Today it keeps one sign-in per service, under `planfile:cloud-app:<id>` and `planfile:cloud-auth:<id>`, and a direct service must give a `key` and a `secret`. Offline has one connection per workspace and a session that is thrown away. So:

| Member | For Offline |
| --- | --- |
| `begin(id, { email, password })` | Signs in and holds the session and account key in a closure. Stores nothing |
| `list` | The workspaces of that session. Without one it is `E_SERVER_AUTH`, and the form asks for the password |
| `finish` | Makes the connection for the picked or new workspace, stores it, and drops the session and account key |
| Stored | `planfile:offline:<workspace id>` in `localStorage`: `{ token, connection, key, name }`. `planfile:cloud-file:…` says which workspace a page belongs to, as today |
| `info` | The connections kept in this browser, instead of one `signedIn` |
| "Forget" | Per connection: ends it on the server, then removes the entry and, if asked, the local copy. Without a network it removes them here and says that the connection still has to be ended on the account page |

The page "Connections" lists each connection as a row of its own. The forms of the other services do not change.

Differences from the other services:

- `pace` is `{ save: 1500, max: 6000, again: 1500, poll: 10000 }`.
- The list of workspaces comes from the session of the sign-in form. The filter for `.html` names in `cloud.list()` must not apply to it.
- `If-Match` is known to work here, so the proof of decision 46 is not needed.
- A workspace saved by a newer schema is refused as today (`E_NEWER_SCHEMA`), with the way to update.
- **A new Planfile version.** `updateApp()` refuses a remote file, and Offline holds no app to update. The page offers a copy with the newer app instead, as it does today for a file in the cloud (`downloadCopy({ app })`). The copy carries the workspace's id, so opened in the same browser it finds its connection.
- When the workspace is renamed, the handle also sends the new encrypted name.

### 8.2 Starting without a connection

This is the one thing today's cloud services do not do. When a page's cloud file cannot be reached at boot, Planfile shows what the page was loaded with, which for an empty file is an empty board. For a tool named after working offline that is not acceptable.

So the handle keeps a **local copy**: the last data text read or written, with its revision, in IndexedDB (`planfile-offline`), under the workspace id.

- `getFile()` asks the server. If that ends in `E_SERVER_DOWN` and there is a local copy, it returns the local copy with its revision, and marks the handle as `stale`.
- Work done meanwhile is kept as a draft, as today, and saves are retried. When the server answers again, the engine reads, merges and saves.
- The status line says "Offline. Your changes are kept on this device" and never "Saved" while something is not on the server.
- 401 and 404 are not "down": the page says that the connection was ended or the workspace deleted, keeps the local copy, and offers to save it as a file.
- Disconnecting asks whether to remove the local copy.

How the pieces meet, from reading `file.js`: an empty page boots under a draft key of its own, so the lookup at boot does not find work done offline. `findCloud()` then opens the kept workspace, and `open()` ends in `findDraft()` again, now under the workspace's id. That one finds it. So little or no change to the engine is expected, but nobody has run this path yet. Milestone 3 tries it before anything is built on it.

### 8.3 What a person sees

1. Settings, "Connections", "Offline": sign in, or a link to sign up.
2. "Put this workspace on Offline", or a list of workspaces to open. W2 is shown here.
3. From then on it saves by itself, as with the other services.
4. The same page has: the state, the last save, "Save a copy on this device", kept versions, and "Disconnect".

As today, a page saves to one place at a time. Saving to a file and to Offline at once comes after release 1 (13.6).

## 9. AI access: the MCP server in Offline

### 9.1 Connected workspaces

A workspace is Private until its owner makes it Connected on the account pages. After W7 the page, which holds the account key during the session, unwraps the workspace key and sends it to the server. The server wraps it with `CONNECT_KEY` and stores it. It is unwrapped for one request at a time, and is never logged.

Devices notice nothing: they go on encrypting with the same key.

**Making it Private again** removes the server's copy of the key, takes the workspace out of all `agent` connections, and gives the workspace a new key: the page loads the body, encrypts it with the new key at `epoch` + 1 and saves it with the usual condition; kept versions under the old key are deleted. Other devices are told that the key has changed and connect once more. The page says that what the service could read before, it has been able to read.

An AI cannot reach a Private workspace. That is what Private means, and the account page says so where a person would look for it.

### 9.2 Connecting an assistant

On the account pages: "Connect an assistant", give it a name, and tick the Connected workspaces it may use, each "read only" (the default) or "read and change". The page shows once:

- the address `https://offline.2f8e.com/mcp`;
- a token, to be given as `Authorization: Bearer ofl_…`, with the lines to paste for Claude Code and what to enter in Claude's connector dialog.

It is a connection of kind `agent` (5.4), listed with its workspaces and its last use, ended with one button, over after 180 days without use.

**What the assistant is offered** follows from the ticks and from nothing else:

- `tools/list` is made for each request from the ticked workspaces: which tools they belong to, and the actions of those tools. Somebody with only Planfile boards is offered only Planfile's actions, however many tools Offline knows.
- Actions that change something are listed for a tool only if at least one of its ticked workspaces may be changed.
- Names are `<tool>_<action>`, such as `planfile_move_card`. Offline adds a parameter `workspace` to every action. One action of its own, `offline_workspaces`, gives the ids, names and tools of the ticked workspaces, and whether each may be changed.
- It is a rule and not only a list: every call is checked against the ticks, and a workspace goes only to the file of its own tool.
- New workspaces are never ticked by themselves. Taking a tick away works at the next call. A new tick shows when the client asks for the list again, for many clients in a new conversation.
- A tool has at most 25 actions. The page counts the actions while workspaces are ticked, and above 60 suggests a second connection.

[Claude's documentation](https://claude.com/docs/connectors/custom/add-unlisted) says its connector dialog takes a fixed `Authorization` header. So release 1 needs no OAuth. That such a connector also works in the mobile apps is not confirmed there; the owner's tablet is the test (milestone 4). If it does not, or for clients that offer only OAuth, that comes next (13.1).

### 9.3 A tool's agent file

What an assistant can do with a tool, and how it is done, is the tool's business. The tool publishes it as **one JavaScript file**, a module without imports, of at most 1 MB. A tool that only syncs has none and needs nothing here.

It exports two functions. All arguments and results are text:

| Function | Gives |
| --- | --- |
| `describe()` | JSON: `contract` (1), `tool`, `version`, `instructions`, and `actions`, each with `name`, `description`, `inputSchema`, `changes` (true or false) and the MCP hints |
| `act(data, action, args, context)` | JSON: `answer`, and `data` with the new text if something changed; or `error`, a sentence the assistant can act on. `context` is JSON with `timeZone` |

There is no function for merging: when somebody else saved in between, the action is done again on the newer data (9.5). Syncing and merging stay between the devices.

**The list of allowed files** is `server/resources/tools.json`: for each tool its id, the version, the address of the file and its SHA-256. The server downloads a file when a person first connects a workspace of that tool, checks it against the hash and keeps it in `/data/tools`. It is fetched from there afterwards, so a tool whose site is gone goes on working. If it cannot be had, the actions of that tool are missing and `offline_workspaces` says why; syncing is not affected. A new version is a changed entry, never automatic, because the file reads Connected workspaces.

**The engine** is QuickJS-NG, compiled into the program through the crate `rquickjs` (`server/src/services/engine.rs`). Built and tested in milestone 1:

- It has no network, files or other modules. The time and a seed of 128 random bits belong to the call: `Date` and `Math.random` use them, so the same call gives the same result.
- Each call gets a fresh engine that is thrown away. Nothing of one workspace reaches another.
- 256 MB of memory, 10 seconds, two calls at once, on threads for blocking work. The program remembers that it refused memory or stopped a call, and discards the result even if the tool caught the error.
- It has no `Intl`. Using it ends the call in the same way, with a sentence that names it.

Still to build in milestone 4: `Date` in the person's time zone. "Today" is the person's day, not the server's, and a repeating Planfile card depends on it. The connection keeps the zone of the browser it was made in, and the page can change it.

A workspace of more than 8 MB of data is refused, with a sentence that says so; syncing it is not affected. Measured on 2026-12-26 with Planfile's code in this engine, for a run of changes and a merge: 12,000 cards (6.5 MB) took 2 s and 123 MB; 30,000 cards (16 MB) ran out of 256 MB. The results were the same bytes as in Node, except where `Intl` was used.

**For whoever writes a tool:** `offline tool:check <file> <example data>`, a command in the image, runs the file in this engine: `describe()` keeps to the contract, reading actions change nothing, the same call gives the same result, the limits hold, and nothing missing is used. A tool runs it before each release.

### 9.4 What Planfile offers

Specified here until Planfile's repository has it. `planfile-agent.js` is built there from the same modules the board uses, tested there, and attached to each release.

| Action | Does | Hints |
| --- | --- | --- |
| `list_boards` | The boards of the workspace, their lists, labels and members | read only |
| `get_board` | The cards of a board in order, paged | read only |
| `search_cards` | By text, label, member, list, due date, done | read only |
| `get_card` | One card with description, checklist, comments, links | read only |
| `create_list`, `create_card` | Add | not destructive |
| `update_card` | Title, description, dates, labels, members, done, estimate | destructive (replaces text) |
| `move_card` | To a list, before or after a card | not destructive |
| `set_checklist_item` | Add, reword, tick | destructive (replaces text) |
| `add_comment` | | not destructive |
| `archive_card`, `unarchive_card` | | not destructive, idempotent |

- They go through the functions Planfile's own board uses, so a repeating card gets its next one and a "done" list completes what is moved into it.
- **Nothing deletes.** No action removes a record, and `maintain()`, which purges old ones, is never called.
- A workspace of a newer schema than the file knows is refused with a sentence that says so. One of an older schema can be read but not changed, because the person's Planfile might no longer open it.
- Planfile cuts texts over 500 characters with `Intl.Segmenter`. The actions refuse longer ones beforehand.
- Offline checks arguments against the action's schema. Results are `structuredContent`, with the same JSON as text.
- What is on a board is written by people and other programs. The instructions of the server mark it as data. This does not stop an AI from following text on a card, which is why reading only is the default and nothing deletes.

### 9.5 Saving

1. Load the current body and its revision; unwrap the key; decrypt.
2. Run `act` in the engine. It changes the data as the tool itself would, and returns the answer and the new text. An action that is described as only reading, or a workspace that may only be read, never leads to a save.
3. Encrypt it with revision + 1 and save it by the one step of 7.4.
4. If somebody else saved in between, start again from 1, at most five times, then say that nothing was changed.

A save by the AI is an ordinary new revision. An open page of the tool sees it at its next look and merges it with work that is not saved yet, as it does for another device. The version before the change is always kept for 7 days, whatever 7.6 would thin out, so that a person can go back.

### 9.6 "Made by the AI" in Planfile

The mark has to survive merging and need no new field, so it goes where Planfile already records who wrote a value: the client id in the stamp.

- **Format:** client ids that start with `0ai` are reserved for AI writers: `0ai0` to `0aiz`, the last character random per call. Ids that start with `0` are reserved already, and older apps treat every stamp alike, so no schema change is needed. This is an addition to Planfile's `docs/FORMAT.md` section 6, with an entry in `docs/DECISIONS.md`, released before the first AI write.
- **On the board:** a card whose latest change, or a comment whose text, has such a stamp shows "AI" with the time. This is a small change in Planfile's card dialog and comments.
- **Comments** also have an author: a member "AI" with the fixed id `u_offline_ai`, made with the first comment. This member also appears where a card's members are picked. That is accepted, as a card can then be assigned to the AI, and it gets its own entry in `docs/DECISIONS.md`.

The mark shows who wrote a value last. When a person edits the same field later, the mark goes, which is correct.

### 9.7 Protocol

One address, `POST /mcp`, for revision 2026-07-28 and for clients of 2025-11-25. The framework has no MCP support of its own; the parts used are small and written in Rust.

| Subject | Rule |
| --- | --- |
| Token | Checked before anything else. Missing or wrong: 401 with `WWW-Authenticate: Bearer`. Never taken from the address |
| `Origin` | If there is one, it must be the service's own or on a short list in the settings; else 403. CORS stays closed at this address |
| Answers | Plain `application/json`, one per request. No streams, no sessions, no session id |
| `GET`, `DELETE` | 405 |
| Notifications | 202 without a body |
| Which revision | `initialize`, or no `_meta` with a version: the old way. `_meta` with `io.modelcontextprotocol/protocolVersion`: the new way. Nothing is remembered between requests |
| New way, headers | `MCP-Protocol-Version`, `Mcp-Method`, and for `tools/call` `Mcp-Name` MUST be there and match the body. Else 400 with `-32020` |
| New way, body | `_meta` MUST also have `io.modelcontextprotocol/clientCapabilities`. Missing: `-32602` |
| Unknown version | 400 with `-32022` and `data: { supported, requested }` |
| `server/discover` | `resultType`, `supportedVersions`, `capabilities`, `ttlMs`, `cacheScope`, `instructions` |
| Results, new way | `resultType: "complete"` in every one; `ttlMs: 0` and `cacheScope: "private"` in `server/discover` and `tools/list`; `serverInfo` in `_meta` |
| Old way | `initialize` answers 2025-11-25; `ping` is answered with `{}`; results have none of the new fields. A missing `MCP-Protocol-Version` is accepted |
| Failures | Unknown method: `-32601`, with 404 the new way. Unknown tool or malformed request: `-32602`. Bad arguments, a board that is gone, no right to change: a result with `isError: true` and a sentence the AI can act on |
| Limits | 60 calls per minute per token; 1 MB per request |

Sources, to be read again before the code is written: [HTTP transport](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http.md), [versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning.md), [tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools.md), [schema](https://modelcontextprotocol.io/specification/2026-07-28/schema.md), and for older clients [transports](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports.md) and [lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle.md).

### 9.8 Tools by other people

Not in release 1. It is outlined here because the parts above have to fit it.

**Syncing needs no trust in the tool's maker.** Any tool can use `offline-client.js` and the API, the person signs in and picks a workspace, and the server stores what it cannot read. None of the maker's code runs on the server. What the person trusts is the tool itself, as with any program they open. To make this possible, a tool id is `<maker>/<tool>`, where the maker is a name registered with Offline; ids without a slash are kept for the service's own list.

**The agent file is code by strangers.** There are three steps, each more open than the last:

1. **The service's list** (release 1): entries made by the operator.
2. **For oneself:** a maker adds a file to their own account. It works with their own workspaces only. This is how a tool is tried out.
3. **The directory:** a maker submits a version. `tool:check` runs, a person looks at it, and then everybody can use it. The page names the maker, and shows the actions before a person connects anything.

**Rules for files Offline does not control**

- **The server keeps its own copy**, named by its hash. A maker who changes or deletes theirs, or disappears, changes nothing.
- **A version never changes.** Updates are new versions, sent in by the maker with a key that only they have. One with the same actions and permissions goes through the check and becomes active after a review. One that adds actions or begins to change data is off until each person agrees.
- **The operator can stop a version at once**, for everybody. Syncing goes on.
- **It does not run beside the server's secrets.** The engine is written in C, and a mistake in it could let a file out into the process that holds `CONNECT_KEY`. For the service's own list that is accepted. Steps 2 and 3 MUST NOT open before files run behind a second wall: the engine as WebAssembly inside the program, or a process of its own without keys, network or `/data`. To try first: WebAssembly, which keeps one container and one process.
- **It sees one workspace at a time, of its own tool**, and has no network, so it can send data nowhere by itself.
- **It can still speak to the assistant.** Descriptions and answers are text the assistant reads, and a bad file could use them to ask for what is in the workspaces of other tools. This cannot be ruled out by the engine. So: tools that were not looked at by the operator get a connection of their own, with no other tool in it; descriptions have a length limit and are part of the review; a changed description counts as a changed action.
- **It can damage its own workspace.** The version before each change is kept for 7 days (9.5).
- **Fair use:** time and memory are counted per tool and per account, and one tool never takes both places in the engine.

To decide before step 3: who reviews, how makers prove who they are, and what the terms say about tools of others.

## 10. Milestones

Each one ends with its checks passing, and leaves something that works.

| # | What | Done when |
| --- | --- | --- |
| 1 | **The base.** The Laravel for Rust app in its container with the compose file; `offline-client.js` with keys, envelope and recovery key; the engine for agent files | One `up` gives a server that answers `/up`. Fixed test vectors give the same bytes in Node, Rust, Chromium, Firefox and WebKit, and a changed byte anywhere in an envelope makes it fail. A made-up tool runs in the engine and cannot get past its limits |
| 2 | **Sync.** Accounts, invitations, sessions, connections, bodies, versions, quota, plain account pages | The checks of 11.2 pass against the container |
| 3 | **Planfile client.** First a trial of 8.2, then the rest. In Planfile also `0ai` and the "AI" mark (9.6) | The checks of 11.3 pass, and Planfile's own tests still do |
| 4 | **Connected workspaces and MCP.** The list, `tool:check`, and in Planfile's repository `planfile-agent.js` | The checks of 11.1 pass. From Claude Code and from the owner's tablet a card is changed, and an open Planfile page shows it, marked "AI" |
| 5 | **Account pages and warnings, finished** | Every row of 5.6 and of section 6 is walked through by a browser test |
| 6 | **Launch.** Deployment, backups, privacy text | A restore was rehearsed from the second backup alone, on another machine, and the list of section 12 is done |

## 11. Checks

### 11.1 MCP server and Connected workspaces

- The same script of calls passes the new way and the old way.
- An assistant and a page change different fields of one card at the same moment, 200 times: no change is lost.
- A page has unsaved work while the AI saves: both are there afterwards.
- A read-only token changes nothing, whatever is called. A token reaches the ticked workspaces and no other, and no `agent` token works at `/api`.
- With two tools known and only one ticked, nothing of the other appears in any answer, and calling its actions by name is refused. A tick taken away works at the next call.
- An agent file with another hash than the list says is not run. With the download address dead, a file that was fetched before still works, and syncing works in any case.
- A Private workspace cannot be reached by any token at `/mcp`, and the database holds no key for it.
- After "Make private again" the key the server had opens neither the new body nor any kept version.
- The database and the bodies together, without `CONNECT_KEY`, do not open a Connected workspace.
- A tool that runs too long or takes too much memory is stopped, and the server goes on serving others.
- Ending a connection stops the assistant at its next call.
- Planted secrets and card texts are found in no log.

### 11.2 Server

- 50 clients `PUT` with the same `If-Match`: one gets 200 and 49 get 412, 100 times in a row.
- A connection reaches its own workspace and no other; read only stays read only; an ended one gets 401 at once.
- The database, the bodies and the logs after a full test run contain neither the password, the plain text, a workspace name, a key nor a token.
- Known and unknown addresses get the same answers, and take the same time within the noise of the test.
- Bodies of 15.9 MB pass and of 16.1 MB get 413. The quota refuses with 507 and reading still works.
- A real browser page from `file://` can read the `ETag` and send `Authorization` and `If-Match`.
- Without an invitation, or with one that is used or expired, no account can be made. Two sign-ups with one code at the same moment make one account.
- An empty folder with `compose.yaml` and `.env` becomes a working server with one `up`. A missing setting is named in the log.
- Updating from the previous release's image keeps every account and body. A migration that fails leaves the old database as it was.
- The container works as another user than root, with a read-only root file system and only `/data` writable.
- Clients that save during an update lose nothing.
- The versions left after 10 simulated days are those of 7.6, also when a client saved once a second.
- **Restore:** two devices at revision 50, the server put back to 45, one device saves up to 50 again. The other merges, and overwrites nothing.

### 11.3 Planfile

- Two pages edit different cards, and different fields of one card: both end with both changes.
- **Offline start:** connect, close, cut the network, open the same empty file. The workspace is there. Edit, close, open again: the edit is offered back. Restore the network: the edit reaches the server and a second device.
- Work done offline on two devices is merged when both return.
- The server hands out an older version: the page says so, and nothing in memory is lost.
- An ended connection and a deleted workspace leave the work on the screen, with a way to save it as a file.
- `localStorage` never holds the password, the account key or a session token.
- No request goes out before the person connects, apart from the version check there is today.
- The build stays under 2 MB.

## 12. What only the owner can do

- Point `offline.2f8e.com` at the Docker host, add it to the reverse proxy with the rules of 7.5, make the stack in Dockge with its `.env`, and give a bucket and key for backups. Keep `APP_KEY`, `CONNECT_KEY` and `BACKUP_KEY` somewhere outside the server too.
- Allow public packages in the organisation's settings and make the image `offline-server` public on GitHub, so that Dockge can pull it without a login.
- Get a bucket at an S3 provider elsewhere for the second backup. The bodies in it are encrypted, and so is the database copy.
- Set the DNS of `offline.2f8e.com` (the domain's name servers are Porkbun's).
- Set up a mail provider with SPF, DKIM and DMARC for the domain.
- Read and publish the privacy text and terms, with a contact address. The service stores e-mail addresses of other people, so get advice on the duties that brings.

## 13. After release 1

Outlines only. Each gets its own specification.

### 13.1 More ways for assistants

- **Boards that are not on Offline**: files on a computer, or in a person's own S3 storage. The program planned for that at first is not built (D3).
- **OAuth**, for clients that offer nothing else and so that no token has to be pasted: protected resource metadata, authorization server metadata, PKCE and client ID metadata documents, as the MCP specification asks.
- A log of what an assistant read and changed.
- **Tools by other people** (9.8).
- **Connectors** to other services, for Connected workspaces.

### 13.2 Hosted tools

`planfile.offline.2f8e.com` serves the released Planfile, one copy for everybody. It needs a service worker so that the page itself opens offline; the data part is done by 8.2. One subdomain per tool, because pages of one origin share browser storage. HTML from users is never served.

### 13.3 The offidia plugin

offidia's plugins (API 1) run in a sandboxed frame. They can reach a declared address (`net:https://offline.2f8e.com`), keep secrets in the browser, read pages with `doc:read` and change them with `doc:write` in edit mode. From its documentation there is no access to the document as a whole, and no way to change it outside edit mode. So a plugin may only be able to sync pages, not whole documents.

First a trial of a day: can a plugin round-trip a page without loss, and does `crypto.subtle` work in that frame? Then talk to the author (cr545l, MIT) before building, since a small addition to offidia may serve better than a plugin.

### 13.4 The skeleton

Taken out of Planfile when a second tool exists, not before: with one user nobody can tell which parts are general. Candidates: `src/core` with the record types as a parameter (today they are fixed in `registry.js`), `src/platform`, `tools/build.mjs`, the test stand-ins, the release workflow and the Settings window.

### 13.5 Payments

Sync stays free up to 100 MB. Text rarely reaches that, so what is sold would be longer version history, Connected workspaces, teams and attachments, with more space alongside.

### 13.6 Saving to a file and to Offline at once

Wanted by the owner (D16), and the first thing to build after release 1, because it is the best protection against losing a Private workspace: the file on the device needs no key. offidia has the same ("also save to this HTML file"); Planfile left it out (its decision 43).

The engine has one handle, one base and one state today. To specify: a second target with a base and state of its own, which of the two a page boots from, how the status line speaks of two places, and what happens when one of them holds a change the other has not seen. Merging covers the last point; the rest is work in `file.js`, the most delicate module Planfile has.

## 14. Still open

The owner answered the first round of questions on 2026-12-26 (D10, D13 to D17), and D11, D18 and D19 later that day. What is left stops nothing before milestone 6:

- Which provider gets the second backup. The owner's S3 storage is in the same place as the Docker host (answered 2026-12-26), so one is needed.
- When sign-up opens to everybody. Proposed: after a month without losing anything.
