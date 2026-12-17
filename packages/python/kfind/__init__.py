"""한국어 문자열 검색과 질의 재사용."""

from __future__ import annotations
from typing import TYPE_CHECKING
from ._version import __version__ as __version__

__all__ = [
    "Engine",
    "Matcher",
    "Match",
    "Result",
    "Summary",
    "search",
    "KfindError",
    "QueryError",
    "ResourceError",
    "PolicyError",
    "NativeError",
    "ArgumentError",
]
if TYPE_CHECKING:
    from .api import (
        Engine,
        Matcher,
        Match,
        Result,
        Summary,
        search,
        KfindError,
        QueryError,
        ResourceError,
        PolicyError,
        NativeError,
        ArgumentError,
    )


def __getattr__(name: str) -> object:
    if name in __all__:
        from . import api

        return getattr(api, name)
    raise AttributeError(name)
