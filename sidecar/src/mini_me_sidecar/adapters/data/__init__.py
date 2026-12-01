"""The data Traits: the model only picks from fixed lists; pandas and pointblank compute results."""

from typing import Any

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo
from mini_me_sidecar.adapters.providers import PROVIDER_NAMES
from mini_me_sidecar.context import CallContext


class DataTrait(Adapter):
    def __init__(self, id: str, reply: str, needs_model: bool = True) -> None:
        self.info = AdapterInfo(id=id, providers=tuple(PROVIDER_NAMES) if needs_model else ())
        self.reply = reply

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported here: pandas and pointblank take a second to load, and most calls skip them.
        from mini_me_sidecar.adapters.data import replies

        await getattr(replies, self.reply)(ctx, str(input.get("text", "")))


DATA_TRAITS = [
    DataTrait("data-profile", "profile", needs_model=False),
    DataTrait("data-validate", "validate"),
    DataTrait("data-clean", "clean"),
    DataTrait("data-join", "join_tables"),
    DataTrait("data-plot", "plot"),
    DataTrait("data-describe-variables", "describe_variables"),
    DataTrait("data-correlations", "find_correlations"),
    DataTrait("data-outliers", "detect_outliers"),
    DataTrait("data-clusters", "find_clusters"),
    DataTrait("data-compare-groups", "compare_groups"),
    DataTrait("data-drivers", "find_drivers"),
    DataTrait("data-confounders", "check_confounders"),
    DataTrait("data-trends", "analyze_trends"),
]
