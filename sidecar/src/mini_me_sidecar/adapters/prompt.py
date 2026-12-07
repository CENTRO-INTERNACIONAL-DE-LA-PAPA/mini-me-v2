"""Runs prompt-based Traits: the model chats with every tool that has a form for models."""

from typing import Any

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo
from mini_me_sidecar.adapters.model_chat import chat_model_of, converse, opening_messages
from mini_me_sidecar.adapters.providers import PROVIDER_NAMES, chat_model
from mini_me_sidecar.context import CallContext
from mini_me_sidecar.tools import DEFAULT_TOOLS, MODEL_TOOL_NAMES


class Prompt(Adapter):
    info = AdapterInfo(
        id="prompt",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        model = chat_model_of(ctx)
        # Imported here: the tools load pandas, which the sidecar starts without.
        from mini_me_sidecar.tools.model import MODEL_TOOLS

        names = (*DEFAULT_TOOLS, *MODEL_TOOL_NAMES)
        offered = {n: MODEL_TOOLS[n] for n in names if n in MODEL_TOOLS}
        messages = await opening_messages(ctx, input, offered)
        key = await ctx.secret(model.provider)
        chat = chat_model(model, key.reveal()).bind_tools([t.schema() for t in offered.values()])

        await converse(ctx, chat, messages, model, offered, key)
