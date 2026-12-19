package enactr

import (
	"time"

	"google.golang.org/protobuf/types/known/durationpb"
	"google.golang.org/protobuf/types/known/timestamppb"

	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
)

func pbTime(ts *timestamppb.Timestamp) time.Time {
	if ts == nil {
		return time.Time{}
	}
	return ts.AsTime()
}

func pbDuration(d *durationpb.Duration) time.Duration {
	if d == nil {
		return 0
	}
	return d.AsDuration()
}

func flowFromProto(p *v1.Flow) *FlowInfo {
	if p == nil {
		return nil
	}
	return &FlowInfo{
		ID:              p.GetId(),
		WorkspaceID:     p.GetWorkspaceId(),
		FlowRef:         p.GetFlowRef(),
		DisplayName:     p.GetDisplayName(),
		Source:          p.GetSource(),
		Owner:           p.GetOwner(),
		Repo:            p.GetRepo(),
		Path:            p.GetPath(),
		File:            p.GetFile(),
		State:           p.GetState(),
		Health:          FlowHealth(p.GetHealth()),
		Concurrency:     p.GetConcurrency(),
		OnDefaultBranch: p.GetOnDefaultBranch(),
		Scheduled:       p.GetScheduled(),
		LastRunNumber:   p.GetLastRunNumber(),
		LastRunAt:       pbTime(p.GetLastRunAt()),
		NextScheduledAt: pbTime(p.GetNextScheduledAt()),
		CreatedAt:       pbTime(p.GetCreatedAt()),
		UpdatedAt:       pbTime(p.GetUpdatedAt()),
	}
}

func dispatchInputFromProto(p *v1.DispatchInput) *DispatchInput {
	if p == nil {
		return nil
	}
	return &DispatchInput{
		Name:        p.GetName(),
		Type:        p.GetType(),
		Description: p.GetDescription(),
		Required:    p.GetRequired(),
		Default:     p.GetDefault(),
		Options:     p.GetOptions(),
	}
}

func runFromProto(p *v1.Run) *Run {
	if p == nil {
		return nil
	}
	return &Run{
		ID:                    p.GetId(),
		FlowID:                p.GetFlowId(),
		Number:                p.GetNumber(),
		Attempt:               p.GetAttempt(),
		State:                 p.GetState(),
		IsTerminal:            p.GetIsTerminal(),
		EventName:             p.GetEventName(),
		EventAction:           p.GetEventAction(),
		Ref:                   p.GetRef(),
		RefName:               p.GetRefName(),
		RefType:               p.GetRefType(),
		SHA:                   p.GetSha(),
		Message:               p.GetMessage(),
		DefinitionSHA:         p.GetDefinitionSha(),
		DefinitionBlobSHA:     p.GetDefinitionBlobSha(),
		HeadRef:               p.GetHeadRef(),
		BaseRef:               p.GetBaseRef(),
		HeadSHA:               p.GetHeadSha(),
		PullRequestNumber:     p.GetPullRequestNumber(),
		HeadRepository:        p.GetHeadRepository(),
		Actor:                 p.GetActor(),
		TriggeringActor:       p.GetTriggeringActor(),
		Trusted:               p.GetTrusted(),
		Inputs:                p.GetInputs(),
		TriggerID:             p.GetTriggerId(),
		TriggeredAt:           pbTime(p.GetTriggeredAt()),
		Env:                   p.GetEnv(),
		MetaData:              p.GetMetaData(),
		CreatedAt:             pbTime(p.GetCreatedAt()),
		StartedAt:             pbTime(p.GetStartedAt()),
		FinishedAt:            pbTime(p.GetFinishedAt()),
		ActorUserID:           p.GetActorUserId(),
		TriggeringActorUserID: p.GetTriggeringActorUserId(),
	}
}

// ActionFromProto converts a protobuf Action to an SDK Action.
func ActionFromProto(p *v1.Action) *Action {
	if p == nil {
		return nil
	}
	fields := make([]*DispatchInput, 0, len(p.GetInputFields()))
	for _, f := range p.GetInputFields() {
		fields = append(fields, dispatchInputFromProto(f))
	}
	var res *Resources
	if r := p.GetResources(); r != nil {
		res = &Resources{CPU: r.GetCpu(), Memory: r.GetMemory()}
	}
	return &Action{
		ID:                   p.GetId(),
		RunID:                p.GetRunId(),
		Key:                  p.GetKey(),
		Label:                p.GetLabel(),
		ActionType:           p.GetActionType(),
		State:                p.GetState(),
		Command:              p.GetCommand(),
		Image:                p.GetImage(),
		AgentQuery:           p.GetAgentQuery(),
		Env:                  p.GetEnv(),
		DependsOn:            p.GetDependsOn(),
		ParentGroupID:        p.GetParentGroupId(),
		SortOrder:            p.GetSortOrder(),
		ExitCode:             p.GetExitCode(),
		AgentID:              p.GetAgentId(),
		RetryCount:           p.GetRetryCount(),
		MaxRetries:           p.GetMaxRetries(),
		Parallelism:          p.GetParallelism(),
		ParallelIndex:        p.GetParallelIndex(),
		Priority:             p.GetPriority(),
		CreatedAt:            pbTime(p.GetCreatedAt()),
		StartedAt:            pbTime(p.GetStartedAt()),
		FinishedAt:           pbTime(p.GetFinishedAt()),
		IsTerminal:           p.GetIsTerminal(),
		GeneratedByActionID:  p.GetGeneratedByActionId(),
		Timeout:              pbDuration(p.GetTimeout()),
		EnvironmentVariables: p.GetEnvironmentVariables(),
		Prompt:               p.GetPrompt(),
		InputFields:          fields,
		MatrixValues:         p.GetMatrixValues(),
		ErrorType:            p.GetErrorType(),
		ErrorReason:          p.GetErrorReason(),
		Resources:            res,
	}
}

// AnnotationFromProto converts a protobuf Annotation to an SDK Annotation.
func AnnotationFromProto(p *v1.Annotation) *Annotation {
	if p == nil {
		return nil
	}
	return &Annotation{
		ID:        p.GetId(),
		RunID:     p.GetRunId(),
		ActionID:  p.GetActionId(),
		Style:     AnnotationStyle(p.GetStyle()),
		Body:      p.GetBody(),
		CreatedAt: pbTime(p.GetCreatedAt()),
	}
}

// MetadataFromProto converts a protobuf Metadata to an SDK Metadata.
func MetadataFromProto(p *v1.Metadata) *Metadata {
	if p == nil {
		return nil
	}
	return &Metadata{
		FlowID:    p.GetFlowId(),
		Scope:     p.GetScope(),
		Key:       p.GetKey(),
		Value:     p.GetValue(),
		RunID:     p.GetRunId(),
		ActionID:  p.GetActionId(),
		CreatedAt: pbTime(p.GetCreatedAt()),
		UpdatedAt: pbTime(p.GetUpdatedAt()),
	}
}
