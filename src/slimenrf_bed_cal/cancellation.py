from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from typing import override

type CancelCheck = Callable[[], bool]


@dataclass(frozen=True, slots=True)
class RunCancelledError(Exception):
    @override
    def __str__(self) -> str:
        return "operation cancelled"


def never_cancelled() -> bool:
    return False


def raise_if_cancelled(cancel_check: CancelCheck) -> None:
    if cancel_check():
        raise RunCancelledError
