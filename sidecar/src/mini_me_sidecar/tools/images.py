from typing import Any

from mini_me_sidecar.context import CallContext
from mini_me_sidecar.tools.base import ToolError, add_component, find_asset

IMAGE_TYPES = ("image/png", "image/jpeg", "image/gif", "image/webp", "image/svg+xml")


async def show_image(ctx: CallContext, asset_id: str) -> dict[str, Any]:
    asset = await find_asset(ctx, asset_id)
    name = str(asset.get("name", ""))
    media_type = asset.get("media_type")
    if media_type not in IMAGE_TYPES:
        raise ToolError("Only PNG, JPEG, GIF, WebP and SVG files can be shown as images.")
    ctx.progress("Showing an image")
    preview = {"name": name, "media_type": media_type}
    component_id = await add_component(ctx, "image", preview, f"Image: {name}", asset_id)
    return {"component_id": component_id}
