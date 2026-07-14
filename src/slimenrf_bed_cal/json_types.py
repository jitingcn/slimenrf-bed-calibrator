from __future__ import annotations

from typing import Final

from pydantic import TypeAdapter, ValidationError

type JsonValue = None | bool | int | float | str | list["JsonValue"] | dict[str, "JsonValue"]
type JsonObject = dict[str, JsonValue]

_JSON_OBJECT: Final = TypeAdapter(JsonObject)


def parse_json_object(raw: bytes | str) -> JsonObject | None:
    try:
        return _JSON_OBJECT.validate_json(raw)
    except ValidationError:
        return None
