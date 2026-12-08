from typing import Any

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo
from mini_me_sidecar.adapters.model_chat import chat_model_of, converse, opening_messages
from mini_me_sidecar.adapters.providers import PROVIDER_NAMES, chat_model
from mini_me_sidecar.context import CallContext, CoreRequestError

MAX_RUNS = 3

MAX_RESULT_CHARS = 32_000

PLOT_RULE = (
    "When you draw a figure, make it clear: one message per figure, a title that says what it "
    "shows, and axis labels with units. Keep it precise: true to the data, with scales that do "
    "not exaggerate differences. Keep one style across the figures of your reply. Keep a good "
    "data-ink ratio: no 3D effects, shadows, heavy gridlines or decoration that carries no "
    "data. Give context: what data, groups and number of observations it shows, in a subtitle, "
    "note or your answer. Make it accessible: colour-blind-safe colours (viridis or cividis for "
    "scales, the Okabe-Ito palette for groups), never colour alone to tell groups apart (add "
    "markers, line styles or labels), and text large enough to read. Make it pleasant to look "
    "at: balanced spacing, aligned elements, saved at 150 dpi or more."
)

CODE_RULE = (
    "Do your task by writing Python and running it with run_python, then answer from what it "
    "printed. Each run starts fresh in its own folder: the files you pass as `inputs` are "
    "copies under input/<name>, and files it writes at the top of output/ are saved as new "
    "files of your reply. It has no network and cannot start other programs. pandas, numpy, "
    "scipy, scikit-learn, statsmodels, openpyxl and matplotlib are installed; keep n_jobs=1. "
    "Print what you need. To show a table to the user, save it as a CSV file and show it with "
    "show_table by that file's asset_id, rather than printing it in full. To change an earlier "
    "figure or result, read the code run that made it with read_component and reuse its code. "
    "To show a figure, draw it with matplotlib, save it as a PNG file named for what it shows "
    "(such as yield_by_site.png) and show it with show_image by that file's asset_id. "
    + PLOT_RULE
)


class Code(Adapter):
    info = AdapterInfo(
        id="code",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        model = chat_model_of(ctx)
        # Imported here: the tools load pandas, which the sidecar starts without.
        from mini_me_sidecar.tools.model import MODEL_TOOLS, ModelTool

        tool = ModelTool(
            name="run_python",
            description=(
                f"Runs Python code and returns what it printed, its error and the files it "
                f"saved. At most {MAX_RUNS} runs per reply."
            ),
            parameters={
                "type": "object",
                "properties": {
                    "code": {"type": "string", "description": "The Python code to run."},
                    "inputs": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "IDs of the Conversation's files the code reads.",
                    },
                },
                "required": ["code"],
            },
            run=PythonRuns().run_python,
        )
        offered = {
            tool.name: tool,
            "show_table": MODEL_TOOLS["show_table"],
            "show_image": MODEL_TOOLS["show_image"],
            "hand_off": MODEL_TOOLS["hand_off"],
            "read_file": MODEL_TOOLS["read_file"],
            "read_component": MODEL_TOOLS["read_component"],
        }
        messages = await opening_messages(ctx, input, offered, rule=CODE_RULE)
        key = await ctx.secret(model.provider)
        chat = chat_model(model, key.reveal()).bind_tools([t.schema() for t in offered.values()])
        await converse(ctx, chat, messages, model, offered, key)


class PythonRuns:
    def __init__(self) -> None:
        self.made = 0

    async def run_python(
        self, ctx: CallContext, code: str, inputs: list[str] | None = None
    ) -> dict[str, Any]:
        if self.made >= MAX_RUNS:
            return {
                "error": f"You have used all {MAX_RUNS} runs. Answer from what they returned."
            }
        try:
            result = await ctx.run_code(code, inputs or [])
        except CoreRequestError as error:
            if error.code == "call_not_active":
                raise
            self.made += 1
            return {"error": f"I couldn't run the code: {error}"}
        if result.get("declined"):
            return {"declined": "The user declined to run this code."}
        self.made += 1
        return bounded(result)


def bounded(result: dict[str, Any]) -> dict[str, Any]:
    printed = str(result.get("printed") or "")
    error = result.get("error")
    traceback = str((error or {}).get("traceback") or "")
    room = max(MAX_RESULT_CHARS - len(traceback), MAX_RESULT_CHARS // 2)
    return {
        "printed": cut(printed, room),
        "error": {**error, "traceback": cut(traceback, MAX_RESULT_CHARS - room)} if error else None,
        "saved": [
            {"asset_id": asset.get("id"), "name": asset.get("name")}
            for asset in result.get("saved") or []
        ],
        "dropped": result.get("dropped") or [],
    }


def cut(text: str, limit: int) -> str:
    if len(text) <= limit:
        return text
    half = limit // 2
    left_out = len(text) - 2 * half
    return f"{text[:half]}\n… {left_out:,} characters left out …\n{text[-half:]}"
