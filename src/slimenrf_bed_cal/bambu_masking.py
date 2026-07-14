from __future__ import annotations


def mask_serial(serial: str) -> str:
    text = serial.strip()
    if len(text) <= 4:
        return "*" * len(text)
    if len(text) <= 8:
        return f"{text[:2]}...{text[-2:]}"
    return f"{text[:4]}...{text[-4:]}"
