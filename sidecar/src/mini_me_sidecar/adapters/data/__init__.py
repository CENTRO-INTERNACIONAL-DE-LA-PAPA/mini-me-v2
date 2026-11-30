"""The data Traits: the model only picks from fixed lists; pandas and pointblank compute results."""

from typing import Any

from mini_me_sidecar.adapters.base import Adapter, AdapterInfo
from mini_me_sidecar.adapters.providers import PROVIDER_NAMES
from mini_me_sidecar.context import CallContext


class ProfileData(Adapter):
    info = AdapterInfo(id="data-profile")

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported here: pandas and pointblank take a second to load, and most calls skip them.
        from mini_me_sidecar.adapters.data import replies

        await replies.profile(ctx, str(input.get("text", "")))


class ValidateData(Adapter):
    info = AdapterInfo(
        id="data-validate",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.validate(ctx, str(input.get("text", "")))


class CleanData(Adapter):
    info = AdapterInfo(
        id="data-clean",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.clean(ctx, str(input.get("text", "")))


class JoinData(Adapter):
    info = AdapterInfo(
        id="data-join",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.join_tables(ctx, str(input.get("text", "")))


class DescribeVariables(Adapter):
    info = AdapterInfo(
        id="data-describe-variables",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.describe_variables(ctx, str(input.get("text", "")))


class FindCorrelations(Adapter):
    info = AdapterInfo(
        id="data-correlations",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.find_correlations(ctx, str(input.get("text", "")))


class DetectOutliers(Adapter):
    info = AdapterInfo(
        id="data-outliers",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.detect_outliers(ctx, str(input.get("text", "")))


class FindClusters(Adapter):
    info = AdapterInfo(
        id="data-clusters",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.find_clusters(ctx, str(input.get("text", "")))


class CompareGroups(Adapter):
    info = AdapterInfo(
        id="data-compare-groups",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.compare_groups(ctx, str(input.get("text", "")))


class FindDrivers(Adapter):
    info = AdapterInfo(
        id="data-drivers",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.find_drivers(ctx, str(input.get("text", "")))


class CheckConfounders(Adapter):
    info = AdapterInfo(
        id="data-confounders",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.check_confounders(ctx, str(input.get("text", "")))


class AnalyzeTrends(Adapter):
    info = AdapterInfo(
        id="data-trends",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.analyze_trends(ctx, str(input.get("text", "")))


class PlotData(Adapter):
    info = AdapterInfo(
        id="data-plot",
        providers=tuple(PROVIDER_NAMES),
    )

    async def run(self, ctx: CallContext, input: dict[str, Any]) -> None:
        # Imported on demand; see ProfileData.run.
        from mini_me_sidecar.adapters.data import replies

        await replies.plot(ctx, str(input.get("text", "")))
