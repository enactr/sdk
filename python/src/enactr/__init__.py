"""Official Python SDK for Enactr."""

from __future__ import annotations

import importlib
from typing import TYPE_CHECKING, Any

from enactr._version import SDK_VERSION as __version__

if TYPE_CHECKING:
    from enactr.action import ActionContext, AsyncActionContext
    from enactr.client import AsyncEnactrClient, EnactrClient
    from enactr.errors import (
        ConfigError,
        EnactrError,
        FailedPreconditionError,
        FlowValidationError,
        InvalidArgumentError,
        NotFoundError,
        PermissionDeniedError,
        ResourceExhaustedError,
        UnauthenticatedError,
        UnavailableError,
    )
    from enactr.types import (
        ActionGraph,
        ActionGraphEntry,
        ActionGraphEntryKind,
        ActionGraphFanoutKind,
        Annotation,
        DispatchInput,
        DispatchInputs,
        FlowHealth,
        FlowInfo,
        FlowPage,
        FlowSort,
        FlowSource,
        Metadata,
        PutFlowResult,
        Resources,
        Run,
        RunAction,
        RunPage,
        RunSnapshot,
        UploadActionsResult,
        WorkspaceSecret,
        WorkspaceSecretEvent,
        WorkspaceVariable,
    )

_LAZY_EXPORTS: dict[str, tuple[str, str]] = {
    "ActionContext": ("enactr.action", "ActionContext"),
    "AsyncActionContext": ("enactr.action", "AsyncActionContext"),
    "AsyncEnactrClient": ("enactr.client", "AsyncEnactrClient"),
    "EnactrClient": ("enactr.client", "EnactrClient"),
    "ConfigError": ("enactr.errors", "ConfigError"),
    "EnactrError": ("enactr.errors", "EnactrError"),
    "FailedPreconditionError": ("enactr.errors", "FailedPreconditionError"),
    "FlowValidationError": ("enactr.errors", "FlowValidationError"),
    "InvalidArgumentError": ("enactr.errors", "InvalidArgumentError"),
    "NotFoundError": ("enactr.errors", "NotFoundError"),
    "PermissionDeniedError": ("enactr.errors", "PermissionDeniedError"),
    "ResourceExhaustedError": ("enactr.errors", "ResourceExhaustedError"),
    "UnauthenticatedError": ("enactr.errors", "UnauthenticatedError"),
    "UnavailableError": ("enactr.errors", "UnavailableError"),
    "ActionGraph": ("enactr.types", "ActionGraph"),
    "ActionGraphEntry": ("enactr.types", "ActionGraphEntry"),
    "ActionGraphEntryKind": ("enactr.types", "ActionGraphEntryKind"),
    "ActionGraphFanoutKind": ("enactr.types", "ActionGraphFanoutKind"),
    "Annotation": ("enactr.types", "Annotation"),
    "DispatchInput": ("enactr.types", "DispatchInput"),
    "DispatchInputs": ("enactr.types", "DispatchInputs"),
    "FlowHealth": ("enactr.types", "FlowHealth"),
    "FlowInfo": ("enactr.types", "FlowInfo"),
    "FlowPage": ("enactr.types", "FlowPage"),
    "FlowSort": ("enactr.types", "FlowSort"),
    "FlowSource": ("enactr.types", "FlowSource"),
    "Metadata": ("enactr.types", "Metadata"),
    "PutFlowResult": ("enactr.types", "PutFlowResult"),
    "Resources": ("enactr.types", "Resources"),
    "Run": ("enactr.types", "Run"),
    "RunAction": ("enactr.types", "RunAction"),
    "RunPage": ("enactr.types", "RunPage"),
    "RunSnapshot": ("enactr.types", "RunSnapshot"),
    "UploadActionsResult": ("enactr.types", "UploadActionsResult"),
    "WorkspaceSecret": ("enactr.types", "WorkspaceSecret"),
    "WorkspaceSecretEvent": ("enactr.types", "WorkspaceSecretEvent"),
    "WorkspaceVariable": ("enactr.types", "WorkspaceVariable"),
}

__all__ = [
    "ActionContext",
    "ActionGraph",
    "ActionGraphEntry",
    "ActionGraphEntryKind",
    "ActionGraphFanoutKind",
    "Annotation",
    "AsyncActionContext",
    "AsyncEnactrClient",
    "ConfigError",
    "DispatchInput",
    "DispatchInputs",
    "EnactrClient",
    "EnactrError",
    "FailedPreconditionError",
    "FlowHealth",
    "FlowInfo",
    "FlowPage",
    "FlowSort",
    "FlowSource",
    "FlowValidationError",
    "InvalidArgumentError",
    "Metadata",
    "NotFoundError",
    "PermissionDeniedError",
    "PutFlowResult",
    "ResourceExhaustedError",
    "Resources",
    "Run",
    "RunAction",
    "RunPage",
    "RunSnapshot",
    "UnauthenticatedError",
    "UnavailableError",
    "UploadActionsResult",
    "WorkspaceSecret",
    "WorkspaceSecretEvent",
    "WorkspaceVariable",
    "__version__",
]


def __getattr__(name: str) -> Any:
    target = _LAZY_EXPORTS.get(name)
    if target is None:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    module_name, attr_name = target
    module = importlib.import_module(module_name)
    value = getattr(module, attr_name)
    globals()[name] = value
    return value


def __dir__() -> list[str]:
    return sorted(set(globals()) | set(__all__))
