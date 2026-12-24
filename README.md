# Auditable Local Agent

An agent that runs inside the company, reads sensitive documents without sending them to a third-party cloud, prepares the task, acts only within limited permissions and with human approval, and leaves signed proof of every step.

Status: initial setup. The design must be validated before product code. The future demo uses synthetic documents only.

Planned owner command, once the MVP exists:

```bash
./scripts/dev.sh
```

It must start locally, with no external API, and print the URL to open in the browser.
