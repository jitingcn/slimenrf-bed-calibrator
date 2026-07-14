# Contributing

This project is experimental. Bug reports, hardware compatibility results, and
small focused improvements are welcome.

## Before opening an issue

- Search existing issues first.
- Include the operating system, Python version, printer model and firmware,
  tracker firmware revision, and receiver firmware revision.
- Remove printer access codes, full serial numbers, certificate fingerprints,
  local IP addresses, and HID paths from logs.
- State whether the problem reproduces in GUI simulation or CLI `--dry-run`.

Use GitHub's private vulnerability reporting instead of a public issue for
security-sensitive reports. See [SECURITY.md](SECURITY.md).

## Development

Install Python 3.13 or newer and [uv](https://docs.astral.sh/uv/), then run:

```bash
uv sync --all-groups
uv run ruff check .
uv run ruff format --check .
uv run basedpyright
uv run python -m pytest
uv build
```

Tests and dry-run checks must not contact real printers or receivers. If a
change requires hardware validation, describe the exact hardware path tested
and confirm that the bed was turned off afterward.

By submitting a contribution, you agree that it is licensed under the MIT
License without additional terms.
