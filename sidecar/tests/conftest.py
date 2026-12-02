import json
from pathlib import Path

import pytest

FIXTURE = Path(__file__).parents[2] / "src-tauri" / "fixtures" / "sidecar-frames.json"
FRAMES: dict[str, list[dict]] = json.loads(FIXTURE.read_text(encoding="utf-8"))

FIELDS_BY_TYPE: dict[str, set[str]] = {}
for example in FRAMES["sidecar_to_core"]:
    FIELDS_BY_TYPE.setdefault(example["type"], set()).update(example)


class SentFrames:
    """A link that keeps every frame sent to the core, failing on one the fixture lacks."""

    def __init__(self) -> None:
        self.sent: list[dict] = []

    def send(self, frame: dict) -> None:
        fields = FIELDS_BY_TYPE.get(frame["type"])
        assert fields is not None, f"{frame['type']} has no example in {FIXTURE.name}"
        unknown = set(frame) - fields
        assert not unknown, f"{frame['type']} sends {sorted(unknown)}, not in {FIXTURE.name}"
        self.sent.append(frame)


@pytest.fixture
def link() -> SentFrames:
    return SentFrames()


@pytest.fixture
def frames() -> dict[str, list[dict]]:
    return FRAMES
