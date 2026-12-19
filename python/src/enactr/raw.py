"""Layer 0 authenticated unary ConnectRPC clients (sync & async) for client.raw."""

from __future__ import annotations

from enactr.proto.enactr.runtime.v1 import action_context_pb2
from enactr.proto.enactr.v1 import flow_pb2, metadata_pb2, run_pb2, secret_pb2, variable_pb2
from enactr.transport import AsyncConnectTransport, SyncConnectTransport


class RawFlowService:
    def __init__(self, transport: SyncConnectTransport) -> None:
        self._t = transport

    def get_flow(self, req: flow_pb2.GetFlowRequest, *, timeout: float | None = None) -> flow_pb2.GetFlowResponse:
        return self._t.unary("enactr.v1.FlowService/GetFlow", req, flow_pb2.GetFlowResponse, idempotent=True, timeout=timeout)

    def list_flows(self, req: flow_pb2.ListFlowsRequest, *, timeout: float | None = None) -> flow_pb2.ListFlowsResponse:
        return self._t.unary("enactr.v1.FlowService/ListFlows", req, flow_pb2.ListFlowsResponse, idempotent=True, timeout=timeout)

    def get_flow_source(self, req: flow_pb2.GetFlowSourceRequest, *, timeout: float | None = None) -> flow_pb2.GetFlowSourceResponse:
        return self._t.unary("enactr.v1.FlowService/GetFlowSource", req, flow_pb2.GetFlowSourceResponse, idempotent=True, timeout=timeout)

    def put_flow(self, req: flow_pb2.PutFlowRequest, *, timeout: float | None = None) -> flow_pb2.PutFlowResponse:
        return self._t.unary("enactr.v1.FlowService/PutFlow", req, flow_pb2.PutFlowResponse, idempotent=False, timeout=timeout)

    def delete_flow(self, req: flow_pb2.DeleteFlowRequest, *, timeout: float | None = None) -> flow_pb2.DeleteFlowResponse:
        return self._t.unary("enactr.v1.FlowService/DeleteFlow", req, flow_pb2.DeleteFlowResponse, idempotent=False, timeout=timeout)

    def disable_flow(self, req: flow_pb2.DisableFlowRequest, *, timeout: float | None = None) -> flow_pb2.DisableFlowResponse:
        return self._t.unary("enactr.v1.FlowService/DisableFlow", req, flow_pb2.DisableFlowResponse, idempotent=False, timeout=timeout)

    def enable_flow(self, req: flow_pb2.EnableFlowRequest, *, timeout: float | None = None) -> flow_pb2.EnableFlowResponse:
        return self._t.unary("enactr.v1.FlowService/EnableFlow", req, flow_pb2.EnableFlowResponse, idempotent=False, timeout=timeout)


class RawRunService:
    def __init__(self, transport: SyncConnectTransport) -> None:
        self._t = transport

    def create_run(self, req: run_pb2.CreateRunRequest, *, timeout: float | None = None) -> run_pb2.CreateRunResponse:
        return self._t.unary("enactr.v1.RunService/CreateRun", req, run_pb2.CreateRunResponse, idempotent=False, timeout=timeout)

    def get_run(self, req: run_pb2.GetRunRequest, *, timeout: float | None = None) -> run_pb2.GetRunResponse:
        return self._t.unary("enactr.v1.RunService/GetRun", req, run_pb2.GetRunResponse, idempotent=True, timeout=timeout)

    def list_runs(self, req: run_pb2.ListRunsRequest, *, timeout: float | None = None) -> run_pb2.ListRunsResponse:
        return self._t.unary("enactr.v1.RunService/ListRuns", req, run_pb2.ListRunsResponse, idempotent=True, timeout=timeout)

    def cancel_run(self, req: run_pb2.CancelRunRequest, *, timeout: float | None = None) -> run_pb2.CancelRunResponse:
        return self._t.unary("enactr.v1.RunService/CancelRun", req, run_pb2.CancelRunResponse, idempotent=False, timeout=timeout)

    def retry_run(self, req: run_pb2.RetryRunRequest, *, timeout: float | None = None) -> run_pb2.RetryRunResponse:
        return self._t.unary("enactr.v1.RunService/RetryRun", req, run_pb2.RetryRunResponse, idempotent=False, timeout=timeout)

    def approve_run(self, req: run_pb2.ApproveRunRequest, *, timeout: float | None = None) -> run_pb2.ApproveRunResponse:
        return self._t.unary("enactr.v1.RunService/ApproveRun", req, run_pb2.ApproveRunResponse, idempotent=False, timeout=timeout)

    def unblock_action(self, req: run_pb2.UnblockActionRequest, *, timeout: float | None = None) -> run_pb2.UnblockActionResponse:
        return self._t.unary("enactr.v1.RunService/UnblockAction", req, run_pb2.UnblockActionResponse, idempotent=False, timeout=timeout)

    def set_meta_data(self, req: run_pb2.SetMetaDataRequest, *, timeout: float | None = None) -> run_pb2.SetMetaDataResponse:
        return self._t.unary("enactr.v1.RunService/SetMetaData", req, run_pb2.SetMetaDataResponse, idempotent=False, timeout=timeout)

    def get_meta_data(self, req: run_pb2.GetMetaDataRequest, *, timeout: float | None = None) -> run_pb2.GetMetaDataResponse:
        return self._t.unary("enactr.v1.RunService/GetMetaData", req, run_pb2.GetMetaDataResponse, idempotent=True, timeout=timeout)

    def create_annotation(self, req: run_pb2.CreateAnnotationRequest, *, timeout: float | None = None) -> run_pb2.CreateAnnotationResponse:
        return self._t.unary("enactr.v1.RunService/CreateAnnotation", req, run_pb2.CreateAnnotationResponse, idempotent=False, timeout=timeout)

    def get_dispatch_inputs(self, req: run_pb2.GetDispatchInputsRequest, *, timeout: float | None = None) -> run_pb2.GetDispatchInputsResponse:
        return self._t.unary("enactr.v1.RunService/GetDispatchInputs", req, run_pb2.GetDispatchInputsResponse, idempotent=True, timeout=timeout)


class RawMetadataService:
    def __init__(self, transport: SyncConnectTransport) -> None:
        self._t = transport

    def get_metadata(self, req: metadata_pb2.GetMetadataRequest, *, timeout: float | None = None) -> metadata_pb2.GetMetadataResponse:
        return self._t.unary("enactr.v1.MetadataService/GetMetadata", req, metadata_pb2.GetMetadataResponse, idempotent=True, timeout=timeout)

    def list_metadata(self, req: metadata_pb2.ListMetadataRequest, *, timeout: float | None = None) -> metadata_pb2.ListMetadataResponse:
        return self._t.unary("enactr.v1.MetadataService/ListMetadata", req, metadata_pb2.ListMetadataResponse, idempotent=True, timeout=timeout)

    def delete_metadata(self, req: metadata_pb2.DeleteMetadataRequest, *, timeout: float | None = None) -> metadata_pb2.DeleteMetadataResponse:
        return self._t.unary("enactr.v1.MetadataService/DeleteMetadata", req, metadata_pb2.DeleteMetadataResponse, idempotent=False, timeout=timeout)


class RawSecretService:
    def __init__(self, transport: SyncConnectTransport) -> None:
        self._t = transport

    def put_secret(self, req: secret_pb2.PutSecretRequest, *, timeout: float | None = None) -> secret_pb2.PutSecretResponse:
        return self._t.unary("enactr.v1.SecretService/PutSecret", req, secret_pb2.PutSecretResponse, idempotent=False, timeout=timeout)

    def list_secrets(self, req: secret_pb2.ListSecretsRequest, *, timeout: float | None = None) -> secret_pb2.ListSecretsResponse:
        return self._t.unary("enactr.v1.SecretService/ListSecrets", req, secret_pb2.ListSecretsResponse, idempotent=True, timeout=timeout)

    def delete_secret(self, req: secret_pb2.DeleteSecretRequest, *, timeout: float | None = None) -> secret_pb2.DeleteSecretResponse:
        return self._t.unary("enactr.v1.SecretService/DeleteSecret", req, secret_pb2.DeleteSecretResponse, idempotent=False, timeout=timeout)

    def list_secret_events(self, req: secret_pb2.ListSecretEventsRequest, *, timeout: float | None = None) -> secret_pb2.ListSecretEventsResponse:
        return self._t.unary("enactr.v1.SecretService/ListSecretEvents", req, secret_pb2.ListSecretEventsResponse, idempotent=True, timeout=timeout)


class RawVariableService:
    def __init__(self, transport: SyncConnectTransport) -> None:
        self._t = transport

    def put_variable(self, req: variable_pb2.PutVariableRequest, *, timeout: float | None = None) -> variable_pb2.PutVariableResponse:
        return self._t.unary("enactr.v1.VariableService/PutVariable", req, variable_pb2.PutVariableResponse, idempotent=False, timeout=timeout)

    def get_variable(self, req: variable_pb2.GetVariableRequest, *, timeout: float | None = None) -> variable_pb2.GetVariableResponse:
        return self._t.unary("enactr.v1.VariableService/GetVariable", req, variable_pb2.GetVariableResponse, idempotent=True, timeout=timeout)

    def list_variables(self, req: variable_pb2.ListVariablesRequest, *, timeout: float | None = None) -> variable_pb2.ListVariablesResponse:
        return self._t.unary("enactr.v1.VariableService/ListVariables", req, variable_pb2.ListVariablesResponse, idempotent=True, timeout=timeout)

    def delete_variable(self, req: variable_pb2.DeleteVariableRequest, *, timeout: float | None = None) -> variable_pb2.DeleteVariableResponse:
        return self._t.unary("enactr.v1.VariableService/DeleteVariable", req, variable_pb2.DeleteVariableResponse, idempotent=False, timeout=timeout)


class RawActionContextService:
    def __init__(self, transport: SyncConnectTransport) -> None:
        self._t = transport

    def upload_actions(self, req: action_context_pb2.UploadActionsRequest, *, timeout: float | None = None) -> action_context_pb2.UploadActionsResponse:
        return self._t.unary("enactr.runtime.v1.ActionContextService/UploadActions", req, action_context_pb2.UploadActionsResponse, idempotent=False, timeout=timeout)

    def set_metadata(self, req: action_context_pb2.SetMetadataRequest, *, timeout: float | None = None) -> action_context_pb2.SetMetadataResponse:
        return self._t.unary("enactr.runtime.v1.ActionContextService/SetMetadata", req, action_context_pb2.SetMetadataResponse, idempotent=False, timeout=timeout)


class RawServices:
    """Layer 0 escape hatch exposing all 5 authenticated public unary services synchronously."""

    def __init__(self, transport: SyncConnectTransport) -> None:
        self.flow = RawFlowService(transport)
        self.run = RawRunService(transport)
        self.metadata = RawMetadataService(transport)
        self.secret = RawSecretService(transport)
        self.variable = RawVariableService(transport)


class AsyncRawFlowService:
    def __init__(self, transport: AsyncConnectTransport) -> None:
        self._t = transport

    async def get_flow(self, req: flow_pb2.GetFlowRequest, *, timeout: float | None = None) -> flow_pb2.GetFlowResponse:
        return await self._t.unary("enactr.v1.FlowService/GetFlow", req, flow_pb2.GetFlowResponse, idempotent=True, timeout=timeout)

    async def list_flows(self, req: flow_pb2.ListFlowsRequest, *, timeout: float | None = None) -> flow_pb2.ListFlowsResponse:
        return await self._t.unary("enactr.v1.FlowService/ListFlows", req, flow_pb2.ListFlowsResponse, idempotent=True, timeout=timeout)

    async def get_flow_source(self, req: flow_pb2.GetFlowSourceRequest, *, timeout: float | None = None) -> flow_pb2.GetFlowSourceResponse:
        return await self._t.unary("enactr.v1.FlowService/GetFlowSource", req, flow_pb2.GetFlowSourceResponse, idempotent=True, timeout=timeout)

    async def put_flow(self, req: flow_pb2.PutFlowRequest, *, timeout: float | None = None) -> flow_pb2.PutFlowResponse:
        return await self._t.unary("enactr.v1.FlowService/PutFlow", req, flow_pb2.PutFlowResponse, idempotent=False, timeout=timeout)

    async def delete_flow(self, req: flow_pb2.DeleteFlowRequest, *, timeout: float | None = None) -> flow_pb2.DeleteFlowResponse:
        return await self._t.unary("enactr.v1.FlowService/DeleteFlow", req, flow_pb2.DeleteFlowResponse, idempotent=False, timeout=timeout)

    async def disable_flow(self, req: flow_pb2.DisableFlowRequest, *, timeout: float | None = None) -> flow_pb2.DisableFlowResponse:
        return await self._t.unary("enactr.v1.FlowService/DisableFlow", req, flow_pb2.DisableFlowResponse, idempotent=False, timeout=timeout)

    async def enable_flow(self, req: flow_pb2.EnableFlowRequest, *, timeout: float | None = None) -> flow_pb2.EnableFlowResponse:
        return await self._t.unary("enactr.v1.FlowService/EnableFlow", req, flow_pb2.EnableFlowResponse, idempotent=False, timeout=timeout)


class AsyncRawRunService:
    def __init__(self, transport: AsyncConnectTransport) -> None:
        self._t = transport

    async def create_run(self, req: run_pb2.CreateRunRequest, *, timeout: float | None = None) -> run_pb2.CreateRunResponse:
        return await self._t.unary("enactr.v1.RunService/CreateRun", req, run_pb2.CreateRunResponse, idempotent=False, timeout=timeout)

    async def get_run(self, req: run_pb2.GetRunRequest, *, timeout: float | None = None) -> run_pb2.GetRunResponse:
        return await self._t.unary("enactr.v1.RunService/GetRun", req, run_pb2.GetRunResponse, idempotent=True, timeout=timeout)

    async def list_runs(self, req: run_pb2.ListRunsRequest, *, timeout: float | None = None) -> run_pb2.ListRunsResponse:
        return await self._t.unary("enactr.v1.RunService/ListRuns", req, run_pb2.ListRunsResponse, idempotent=True, timeout=timeout)

    async def cancel_run(self, req: run_pb2.CancelRunRequest, *, timeout: float | None = None) -> run_pb2.CancelRunResponse:
        return await self._t.unary("enactr.v1.RunService/CancelRun", req, run_pb2.CancelRunResponse, idempotent=False, timeout=timeout)

    async def retry_run(self, req: run_pb2.RetryRunRequest, *, timeout: float | None = None) -> run_pb2.RetryRunResponse:
        return await self._t.unary("enactr.v1.RunService/RetryRun", req, run_pb2.RetryRunResponse, idempotent=False, timeout=timeout)

    async def approve_run(self, req: run_pb2.ApproveRunRequest, *, timeout: float | None = None) -> run_pb2.ApproveRunResponse:
        return await self._t.unary("enactr.v1.RunService/ApproveRun", req, run_pb2.ApproveRunResponse, idempotent=False, timeout=timeout)

    async def unblock_action(self, req: run_pb2.UnblockActionRequest, *, timeout: float | None = None) -> run_pb2.UnblockActionResponse:
        return await self._t.unary("enactr.v1.RunService/UnblockAction", req, run_pb2.UnblockActionResponse, idempotent=False, timeout=timeout)

    async def set_meta_data(self, req: run_pb2.SetMetaDataRequest, *, timeout: float | None = None) -> run_pb2.SetMetaDataResponse:
        return await self._t.unary("enactr.v1.RunService/SetMetaData", req, run_pb2.SetMetaDataResponse, idempotent=False, timeout=timeout)

    async def get_meta_data(self, req: run_pb2.GetMetaDataRequest, *, timeout: float | None = None) -> run_pb2.GetMetaDataResponse:
        return await self._t.unary("enactr.v1.RunService/GetMetaData", req, run_pb2.GetMetaDataResponse, idempotent=True, timeout=timeout)

    async def create_annotation(self, req: run_pb2.CreateAnnotationRequest, *, timeout: float | None = None) -> run_pb2.CreateAnnotationResponse:
        return await self._t.unary("enactr.v1.RunService/CreateAnnotation", req, run_pb2.CreateAnnotationResponse, idempotent=False, timeout=timeout)

    async def get_dispatch_inputs(self, req: run_pb2.GetDispatchInputsRequest, *, timeout: float | None = None) -> run_pb2.GetDispatchInputsResponse:
        return await self._t.unary("enactr.v1.RunService/GetDispatchInputs", req, run_pb2.GetDispatchInputsResponse, idempotent=True, timeout=timeout)


class AsyncRawMetadataService:
    def __init__(self, transport: AsyncConnectTransport) -> None:
        self._t = transport

    async def get_metadata(self, req: metadata_pb2.GetMetadataRequest, *, timeout: float | None = None) -> metadata_pb2.GetMetadataResponse:
        return await self._t.unary("enactr.v1.MetadataService/GetMetadata", req, metadata_pb2.GetMetadataResponse, idempotent=True, timeout=timeout)

    async def list_metadata(self, req: metadata_pb2.ListMetadataRequest, *, timeout: float | None = None) -> metadata_pb2.ListMetadataResponse:
        return await self._t.unary("enactr.v1.MetadataService/ListMetadata", req, metadata_pb2.ListMetadataResponse, idempotent=True, timeout=timeout)

    async def delete_metadata(self, req: metadata_pb2.DeleteMetadataRequest, *, timeout: float | None = None) -> metadata_pb2.DeleteMetadataResponse:
        return await self._t.unary("enactr.v1.MetadataService/DeleteMetadata", req, metadata_pb2.DeleteMetadataResponse, idempotent=False, timeout=timeout)


class AsyncRawSecretService:
    def __init__(self, transport: AsyncConnectTransport) -> None:
        self._t = transport

    async def put_secret(self, req: secret_pb2.PutSecretRequest, *, timeout: float | None = None) -> secret_pb2.PutSecretResponse:
        return await self._t.unary("enactr.v1.SecretService/PutSecret", req, secret_pb2.PutSecretResponse, idempotent=False, timeout=timeout)

    async def list_secrets(self, req: secret_pb2.ListSecretsRequest, *, timeout: float | None = None) -> secret_pb2.ListSecretsResponse:
        return await self._t.unary("enactr.v1.SecretService/ListSecrets", req, secret_pb2.ListSecretsResponse, idempotent=True, timeout=timeout)

    async def delete_secret(self, req: secret_pb2.DeleteSecretRequest, *, timeout: float | None = None) -> secret_pb2.DeleteSecretResponse:
        return await self._t.unary("enactr.v1.SecretService/DeleteSecret", req, secret_pb2.DeleteSecretResponse, idempotent=False, timeout=timeout)

    async def list_secret_events(self, req: secret_pb2.ListSecretEventsRequest, *, timeout: float | None = None) -> secret_pb2.ListSecretEventsResponse:
        return await self._t.unary("enactr.v1.SecretService/ListSecretEvents", req, secret_pb2.ListSecretEventsResponse, idempotent=True, timeout=timeout)


class AsyncRawVariableService:
    def __init__(self, transport: AsyncConnectTransport) -> None:
        self._t = transport

    async def put_variable(self, req: variable_pb2.PutVariableRequest, *, timeout: float | None = None) -> variable_pb2.PutVariableResponse:
        return await self._t.unary("enactr.v1.VariableService/PutVariable", req, variable_pb2.PutVariableResponse, idempotent=False, timeout=timeout)

    async def get_variable(self, req: variable_pb2.GetVariableRequest, *, timeout: float | None = None) -> variable_pb2.GetVariableResponse:
        return await self._t.unary("enactr.v1.VariableService/GetVariable", req, variable_pb2.GetVariableResponse, idempotent=True, timeout=timeout)

    async def list_variables(self, req: variable_pb2.ListVariablesRequest, *, timeout: float | None = None) -> variable_pb2.ListVariablesResponse:
        return await self._t.unary("enactr.v1.VariableService/ListVariables", req, variable_pb2.ListVariablesResponse, idempotent=True, timeout=timeout)

    async def delete_variable(self, req: variable_pb2.DeleteVariableRequest, *, timeout: float | None = None) -> variable_pb2.DeleteVariableResponse:
        return await self._t.unary("enactr.v1.VariableService/DeleteVariable", req, variable_pb2.DeleteVariableResponse, idempotent=False, timeout=timeout)


class AsyncRawActionContextService:
    def __init__(self, transport: AsyncConnectTransport) -> None:
        self._t = transport

    async def upload_actions(self, req: action_context_pb2.UploadActionsRequest, *, timeout: float | None = None) -> action_context_pb2.UploadActionsResponse:
        return await self._t.unary("enactr.runtime.v1.ActionContextService/UploadActions", req, action_context_pb2.UploadActionsResponse, idempotent=False, timeout=timeout)

    async def set_metadata(self, req: action_context_pb2.SetMetadataRequest, *, timeout: float | None = None) -> action_context_pb2.SetMetadataResponse:
        return await self._t.unary("enactr.runtime.v1.ActionContextService/SetMetadata", req, action_context_pb2.SetMetadataResponse, idempotent=False, timeout=timeout)


class AsyncRawServices:
    """Layer 0 escape hatch exposing all 5 authenticated public unary services asynchronously."""

    def __init__(self, transport: AsyncConnectTransport) -> None:
        self.flow = AsyncRawFlowService(transport)
        self.run = AsyncRawRunService(transport)
        self.metadata = AsyncRawMetadataService(transport)
        self.secret = AsyncRawSecretService(transport)
        self.variable = AsyncRawVariableService(transport)
