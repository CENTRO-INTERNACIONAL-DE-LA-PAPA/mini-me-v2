"""How each variant of a data Mini-Me is built from the app's built-in one."""

from collections.abc import Callable

from library import Plan, builtin_plan
from variants.code import code_plan
from variants.files import files_plan
from variants.persona import persona_plan

VARIANTS: dict[str, Callable[[str], Plan]] = {
    "fixed": builtin_plan,
    "code": code_plan,
    "persona": persona_plan,
    "files": files_plan,
}


def plan_for(variant: str, mini_me: str) -> Plan:
    build = VARIANTS.get(variant)
    if build is None:
        raise ValueError(f"There is no variant called {variant!r}; known: {sorted(VARIANTS)}.")
    return build(mini_me)
