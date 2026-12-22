"""Ai2 remote OCR client for extracting Markdown from PDF bytes in bounded page chunks."""

import asyncio
import base64
import sys
from dataclasses import dataclass
from typing import Any

import httpx

from mini_me_sidecar.context import CallContext, CoreRequestError, TraitError

AI2 = "ai2"
OCR_MODEL = "mistral-ocr-latest"
OCR_CHUNK_PAGES = 50
MAX_OCR_PAGES = 200
OCR_TIMEOUT_S = 120.0
RETRY_DELAYS_S = (2.0, 5.0)


@dataclass(frozen=True)
class OcrResult:
    markdown: str
    page_count: int
    truncated: bool


def _ocr_config() -> tuple[str, dict[str, str]]:
    # Imported here so the sidecar starts quickly and sessions without Asta never load it.
    from asta.utils.config import get_api_config
    from asta.utils.headers import identity_headers

    base_url = str(get_api_config("remote-ocr")["base_url"]).rstrip("/")
    return f"{base_url}/", dict(identity_headers())


async def ai2_token(ctx: CallContext) -> str:
    """Fetches the Ai2 token via `ctx.secret`, mapping missing sign-in to a Mini-Me error."""
    try:
        return (await ctx.secret(AI2)).reveal()
    except CoreRequestError as error:
        if error.code == "secret_unavailable":
            raise TraitError(
                "secret_unavailable",
                "I need you to sign in to your Ai2 account in Settings before I can extract text "
                "from PDFs.",
            ) from None
        raise


async def extract_pdf_markdown(
    ctx: CallContext,
    pdf_bytes: bytes,
    filename: str,
    token: str,
    client: httpx.AsyncClient,
) -> OcrResult | None:
    """Extracts Markdown from `pdf_bytes` via Ai2 remote OCR in 50-page chunks up to 200 pages.
    Returns None when `ctx.cancelled` is set."""
    endpoint, base_headers = _ocr_config()
    headers = {**base_headers, "Authorization": f"Bearer {token}"}
    pdf_b64 = base64.standard_b64encode(pdf_bytes).decode("ascii")
    document = {
        "type": "document_url",
        "document_url": f"data:application/pdf;base64,{pdf_b64}",
    }

    markdown_parts: list[str] = []
    total_pages = 0
    truncated = False

    for start_page in range(0, MAX_OCR_PAGES, OCR_CHUNK_PAGES):
        if ctx.cancelled.is_set():
            return None
        chunk_size = min(OCR_CHUNK_PAGES, MAX_OCR_PAGES - start_page)
        end_page = start_page + chunk_size
        ctx.progress(f"Extracting text from {filename} (pages {start_page + 1}-{end_page})…")
        body = {
            "model": OCR_MODEL,
            "document": document,
            "pages": list(range(start_page, end_page)),
        }
        pages = await _post_chunk(ctx, client, endpoint, headers, body, allow_empty=start_page > 0)
        if pages is None:
            return None
        if not pages:
            break
        total_pages += len(pages)
        for page in pages:
            if isinstance(page, dict) and isinstance(page.get("markdown"), str):
                text = page["markdown"].strip()
                if text:
                    markdown_parts.append(text)
        if len(pages) < chunk_size:
            break
        if end_page >= MAX_OCR_PAGES:
            truncated = True

    return OcrResult(
        markdown="\n\n".join(markdown_parts),
        page_count=total_pages,
        truncated=truncated,
    )


async def _post_chunk(
    ctx: CallContext,
    client: httpx.AsyncClient,
    endpoint: str,
    headers: dict[str, str],
    body: dict[str, Any],
    *,
    allow_empty: bool,
) -> list[Any] | None:
    """Sends one OCR chunk request; returns the `pages` list, `[]` when out-of-range after page 0,
    or None if cancelled."""
    for delay in (*RETRY_DELAYS_S, None):
        if ctx.cancelled.is_set():
            return None
        try:
            response = await _until_cancelled(
                ctx,
                client.post(
                    endpoint,
                    headers=headers,
                    json=body,
                    timeout=OCR_TIMEOUT_S,
                    follow_redirects=True,
                ),
            )
        except httpx.TimeoutException as error:
            print(
                f"[pdf-library] remote OCR timed out: {type(error).__name__}",
                file=sys.stderr,
                flush=True,
            )
            raise _unavailable_error() from None
        except httpx.HTTPError as error:
            print(
                f"[pdf-library] remote OCR request failed: {type(error).__name__}",
                file=sys.stderr,
                flush=True,
            )
            if delay is not None and not await _cancelled_within(ctx, delay):
                continue
            raise _unavailable_error() from None

        if response is None:
            return None
        try:
            return await _handle_response(ctx, response, delay=delay, allow_empty=allow_empty)
        except _RetryChunk:
            continue
    raise _unavailable_error()


async def _handle_response(
    ctx: CallContext,
    response: httpx.Response,
    *,
    delay: float | None,
    allow_empty: bool,
) -> list[Any] | None:
    status = response.status_code
    if status in (401, 403):
        print(f"[pdf-library] remote OCR auth failed (HTTP {status})", file=sys.stderr, flush=True)
        raise TraitError(
            "ai2_auth",
            "Ai2 did not accept your sign-in. Sign in to your Ai2 account again in Settings.",
        )
    if allow_empty and status in (400, 422):
        return []
    if status == 429 or status >= 500:
        print(
            f"[pdf-library] remote OCR transient failure (HTTP {status})",
            file=sys.stderr,
            flush=True,
        )
        if delay is not None and not await _cancelled_within(ctx, delay):
            raise _RetryChunk
        raise _unavailable_error()
    if not response.is_success:
        print(f"[pdf-library] remote OCR failed (HTTP {status})", file=sys.stderr, flush=True)
        raise _unavailable_error()
    try:
        data = response.json()
    except ValueError:
        print("[pdf-library] remote OCR returned invalid JSON", file=sys.stderr, flush=True)
        raise _unavailable_error() from None
    pages = data.get("pages") if isinstance(data, dict) else None
    if not isinstance(pages, list):
        print("[pdf-library] remote OCR response missing pages list", file=sys.stderr, flush=True)
        raise _unavailable_error()
    return pages


class _RetryChunk(Exception):
    """Internal signal to retry a transient chunk error."""


def _unavailable_error() -> TraitError:
    return TraitError(
        "asta_unavailable",
        "I couldn't reach Ai2's PDF extraction service or it returned an error. Try again later.",
    )


async def _cancelled_within(ctx: CallContext, seconds: float) -> bool:
    try:
        await asyncio.wait_for(ctx.cancelled.wait(), seconds)
        return True
    except TimeoutError:
        return False


async def _until_cancelled[T](ctx: CallContext, coroutine: Any) -> T | None:
    job = asyncio.ensure_future(coroutine)
    stop = asyncio.ensure_future(ctx.cancelled.wait())
    done, _ = await asyncio.wait({job, stop}, return_when=asyncio.FIRST_COMPLETED)
    if job in done:
        stop.cancel()
        return job.result()
    job.cancel()
    job.add_done_callback(lambda finished: None if finished.cancelled() else finished.exception())
    return None
