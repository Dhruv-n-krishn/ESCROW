# Escrow · two-party approval demo

A local Rust and Axum API for studying how two approvals change a transaction. SQLite keeps the original terms and an ordered event history. The server derives the status from those events on every read.

**Educational simulation only.** No funds move. A trusted demo operator receives both bearer tokens at creation and can exercise both roles. Tokens prove possession only. Participant UUIDs are labels, and approval is not a digital signature. Keep this service on localhost, use fictional data, and keep tokens and database files private.

## Start

Use stable Rust with edition 2024 support and a C compiler for bundled SQLite.

```sh
cargo run --locked
```

The default address is http://127.0.0.1:3000. Set ESCROW_PORT to change the port and ESCROW_DB to choose a writable SQLite file (default escrow.sqlite3). Use a file, since each request opens a connection.

## Try both roles

From another terminal in this directory, use Python 3. The example keeps tokens in memory and prints only the status and history.

```sh
python3 - <<'PY'
import json
from urllib.request import Request, urlopen
from pathlib import Path

url = "http://127.0.0.1:3000/lockbox"
def call(url, method, token=None, body=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    with urlopen(Request(url, body, headers, method=method)) as response:
        return json.load(response)

box = call(url, "POST", body=Path("body.json").read_bytes())
path = url + "/" + box["id"]
for role in ("buyer", "seller"):
    result = call(path + "/" + role + "-sign", "POST", box[role + "_token"])
    print(role, result["status"])
print(call(path + "/history", "GET", box["buyer_token"]))
PY
```

Expect buyer LOCKED, seller UNLOCKED, then three events in sequence. The sample discards access tokens on exit. For ongoing use, retain the creation response securely. Tokens cannot be retrieved later.

## HTTP contract

| Method and path | Access | Result |
| --- | --- | --- |
| POST /lockbox | Local operator | 201, terms, status and both tokens |
| GET /lockbox/:id | Either token | Current status and terms |
| GET /lockbox/:id/history | Either token | Ordered creation and approval events |
| POST /lockbox/:id/buyer-sign | Buyer token | Updated lockbox |
| POST /lockbox/:id/seller-sign | Seller token | Updated lockbox |

**Migration from the initial prototype.** Signing now requires the header `Authorization: Bearer <role_token>`. Creation returns 201 instead of 200. The original body.json still works. Prior in-memory data cannot be recovered.

Use distinct nonzero buyer_id and seller_id UUIDs, a positive integer amount in agreed minor units and an optional future RFC 3339 deadline. The default is seven days. Either party may approve first. Incomplete lockboxes expire at the deadline. Expiration is derived on read, so no background timer or expiration event is needed. Completed lockboxes stay unlocked.

Invalid terms return 400, missing or incorrect tokens 403, unknown IDs 404, duplicate approvals 409 and late first approvals 410. Axum handles malformed input separately.

## Verify

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
python3 tests/api.py
```

Tests launch isolated servers on random local ports with temporary databases. They exercise both approval orders, restarts, role separation, input validation, expiration and competing writes.
