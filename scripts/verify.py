#!/usr/bin/env python3
"""Independent verifier for the proof log. Uses none of the product code.

Format: one JSON line {"payload": "<JSON>", "sig": "<hex>"} per record.
Signed: b"auditable-local-agent/log/v1\\n" + payload (UTF-8), Ed25519.
Each payload has "seq" (1, 2, ...) and "previous" = SHA-256 of the signed bytes
of the previous record (64 zeros in the first one).
"""
import argparse
import hashlib
import json
import sys

DOMAIN = b"auditable-local-agent/log/v1\n"


def fail(message):
    print("FAILED:", message)
    sys.exit(1)


def main():
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("log")
    a.add_argument("--key", required=True, help="file with the public key in hex")
    a.add_argument("--fingerprint", required=True,
                   help="SHA-256 of the public key, noted OUT OF BAND (not shipped with the log)")
    a.add_argument("--receipt", help="N:hash saved earlier; detects truncation of the end of the log")
    a.add_argument("--document", help="document to check against its commitment")
    a.add_argument("--disclosures", help="disclosures.jsonl (nonces), used with --document")
    a.add_argument("--entries", help="entries.jsonl to check against the chain")
    o = a.parse_args()

    try:
        from cryptography.exceptions import InvalidSignature
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    except ImportError:
        fail("a library is missing. Run: sudo apt install -y python3-cryptography")

    raw = bytes.fromhex(open(o.key).read().strip())
    if hashlib.sha256(raw).hexdigest() != o.fingerprint.lower():
        fail("the public key does not match the given fingerprint")
    key = Ed25519PublicKey.from_public_bytes(raw)

    text = open(o.log, "rb").read().decode("utf-8")
    if text and not text.endswith("\n"):
        fail("last line is incomplete")
    previous, hashes, events = "0" * 64, [], []
    for n, line in enumerate(text.split("\n")[:-1], 1):
        try:
            record = json.loads(line)
            signed = DOMAIN + record["payload"].encode("utf-8")
            key.verify(bytes.fromhex(record["sig"]), signed)
            event = json.loads(record["payload"])
        except InvalidSignature:
            fail(f"line {n}: signature does not match")
        except (ValueError, KeyError, TypeError):
            fail(f"line {n}: invalid format")
        if event.get("seq") != n or event.get("previous") != previous:
            fail(f"line {n}: broken chain")
        previous = hashlib.sha256(signed).hexdigest()
        hashes.append(previous)
        events.append(event)

    if not events:
        fail("an empty log proves nothing")

    if o.entries:
        proven = sorted(e.get("entry", "") for e in events
                        if e.get("kind") == "result" and e.get("result") == "executed")
        try:
            lines = open(o.entries, "rb").read().split(b"\n")
        except FileNotFoundError:
            lines = []
        if sorted(hashlib.sha256(line).hexdigest() for line in lines if line) != proven:
            fail("the entries file does not match the chain")

    if o.receipt:
        number, _, h = o.receipt.partition(":")
        if not number.isdigit() or not 0 < int(number) <= len(hashes) or hashes[int(number) - 1] != h:
            fail("the receipt is not in the chain: the log was truncated or rebuilt")

    if o.document:
        if not o.disclosures:
            fail("--document needs --disclosures")
        content = open(o.document, "rb").read()
        found = set()
        for line in open(o.disclosures):
            r = json.loads(line)
            c = hashlib.sha256(b"doc/v1\0" + bytes.fromhex(r["nonce_doc"]) + content).hexdigest()
            found |= {e["seq"] for e in events
                      if e.get("proposal_id") == r["proposal_id"] and e.get("doc") == c}
        if not found:
            fail("that document does not appear in the chain")
        print("Document present in records:", sorted(found))

    if not o.entries and any(e.get("result") == "executed" for e in events):
        print("WARNING: the entries file was NOT checked (use --entries).")
    print(f"PASSED: {len(events)} records, signatures and chaining match.")
    print(f"Current receipt (keep it off this machine): {len(hashes)}:{hashes[-1]}")


if __name__ == "__main__":
    main()
