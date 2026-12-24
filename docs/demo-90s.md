# 90-second demo

Before: `./scripts/dev.sh --reset`, open the printed link, close the guide. Everything is synthetic.

| Time | On screen | Say |
|---|---|---|
| 0–10s | Green/red band | "It reads one folder and prepares an entry. It does not pay, send, leave the folder, or use the internet." |
| 10–25s | Clean: walk through the fields | "Each field shows the line it came from. Here it is a rule, not an AI model yet." |
| 25–40s | Uncertain: confirm the 3 fields | "When in doubt it stops. It only proceeds after a person confirms." |
| 40–58s | Malicious: Test the limit > Simulate compromised agent | "Assume the reader was fooled: Linux denies the folder and kills the process that opens the network." |
| 58–70s | Asks for action: Approve and record | "The document says to pay without approval. Nothing changes without the click, and the click is signed." |
| 70–82s | Audit: Tamper with a copy | "Touch the record and verification fails. The verifier is a separate script." |
| 82–90s | Test relaxed rule | "Your correction becomes a test. A version that gets worse does not ship." |

Do not say: that there are customers, that there is AI, that it is unbreakable, that the approver is
authenticated, or that it runs on Windows/macOS.
