import pytest

from mini_me_sidecar.adapters.providers import _reported, provider_error
from mini_me_sidecar.context import CallContext, Model, Requests

MODEL = Model(provider="openrouter", model="some/model")


class StatusError(Exception):
    def __init__(self, status_code: int, text: str):
        super().__init__(text)
        self.status_code = status_code


@pytest.mark.parametrize(
    "text",
    [
        "No endpoints found that support tool use, key sk-secret123",
        "maximum context length exceeded for key sk-secret123",
        "Incorrect API key provided: sk-secret123",
        "boom sk-secret123",
    ],
)
def test_no_message_carries_provider_text(text):
    assert "sk-secret123" not in str(provider_error(StatusError(400, text), MODEL))


def test_every_model_invocation_is_reported_in_frames_the_core_reads(link) -> None:
    ctx = CallContext(link, Requests(link), "call-1", {}, "run-1")
    with _reported(ctx, MODEL) as outcome:
        outcome.usage = {"input_tokens": 5, "output_tokens": 2}
    with pytest.raises(StatusError), _reported(ctx, MODEL):
        raise StatusError(429, "slow down, key sk-secret123")

    finished = [f for f in link.sent if f["type"] == "model_call.finished"]
    assert [f["status"] for f in finished] == ["success", "failed"]
    assert finished[0]["tokens_in"] == 5
    assert "sk-secret123" not in str(link.sent)
