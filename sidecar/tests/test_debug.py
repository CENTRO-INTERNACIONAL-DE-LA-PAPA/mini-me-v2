import json
import uuid

from langchain_core.messages import HumanMessage

from mini_me_sidecar import debug
from mini_me_sidecar.adapters.providers import classify_error
from mini_me_sidecar.context import Model

MODEL = Model(provider="openai", model="some-model")


def test_a_failed_model_call_is_recorded_with_a_normalized_error_code() -> None:
    entries: list[dict] = []
    parts = debug.Parts(input=True, details=True, tools=False)
    with debug.recording(parts, entries.append, "Summarize", "Summarize"):
        handler = debug.callbacks(MODEL, classify_error)[0]
        run_id = uuid.uuid4()
        handler.on_chat_model_start({}, [[HumanMessage("Summarize it")]], run_id=run_id)
        handler.on_llm_error(Exception("429 slow down, key sk-secret123"), run_id=run_id)

    assert [e["status"] for e in entries] == ["failed"]
    assert entries[0]["error_code"] == "provider_rate_limit"
    assert "sk-secret123" not in json.dumps(entries)
