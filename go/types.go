package enactr

import (
	"time"

	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
)

// FlowHealth is the condition of a flow's most recent run.
type FlowHealth int32

const (
	FlowHealthUnspecified FlowHealth = 0
	FlowHealthRunning     FlowHealth = 1
	FlowHealthPassing     FlowHealth = 2
	FlowHealthFailing     FlowHealth = 3
	FlowHealthBlocked     FlowHealth = 4
)

// FlowSort orders a flow listing.
type FlowSort int32

const (
	FlowSortUnspecified FlowSort = 0
	FlowSortName        FlowSort = 1
	FlowSortLastRun     FlowSort = 2
)

// FlowInfo describes a flow in a workspace.
type FlowInfo struct {
	ID              string
	WorkspaceID     string
	FlowRef         string
	DisplayName     string
	Source          string
	Owner           string
	Repo            string
	Path            string
	File            string
	State           string
	Health          FlowHealth
	Concurrency     int32
	OnDefaultBranch bool
	Scheduled       bool
	LastRunNumber   int32
	LastRunAt       time.Time
	NextScheduledAt time.Time
	CreatedAt       time.Time
	UpdatedAt       time.Time
}

// FlowPage is one page of listed flows.
type FlowPage struct {
	Flows         []*FlowInfo
	NextPageToken string
	TotalCount    int32
}

// PutFlowResult is returned by Flows.Put and Flows.PutFlow.
type PutFlowResult struct {
	Flow *FlowInfo
	SHA  string
}

// FlowSource holds a flow's raw YAML definition and content SHA.
type FlowSource struct {
	Content string
	SHA     string
}

// Resources is the Guaranteed QoS CPU and memory sizing of an action pod.
type Resources struct {
	CPU    string
	Memory string
}

// DispatchInput describes one declared top-level dispatch input or input-gate field.
type DispatchInput struct {
	Name        string
	Type        string
	Description string
	Required    bool
	Default     string
	Options     []string
}

// DispatchInputs is returned by Runs.GetDispatchInputs.
type DispatchInputs struct {
	Ref     string
	RefType string
	SHA     string
	Inputs  []*DispatchInput
}

// Run represents a single execution of a flow.
type Run struct {
	ID                    string
	FlowID                string
	Number                int32
	Attempt               int32
	State                 string
	IsTerminal            bool
	EventName             string
	EventAction           string
	Ref                   string
	RefName               string
	RefType               string
	SHA                   string
	Message               string
	DefinitionSHA         string
	DefinitionBlobSHA     string
	HeadRef               string
	BaseRef               string
	HeadSHA               string
	PullRequestNumber     int32
	HeadRepository        string
	Actor                 string
	TriggeringActor       string
	Trusted               bool
	Inputs                map[string]string
	TriggerID             string
	TriggeredAt           time.Time
	Env                   map[string]string
	MetaData              map[string]string
	CreatedAt             time.Time
	StartedAt             time.Time
	FinishedAt            time.Time
	ActorUserID           string
	TriggeringActorUserID string
}

// Action represents one compiled action within a run.
type Action struct {
	ID                   string
	RunID                string
	Key                  string
	Label                string
	ActionType           string
	State                string
	Command              string
	Image                string
	AgentQuery           map[string]string
	Env                  map[string]string
	DependsOn            []string
	ParentGroupID        string
	SortOrder            int32
	ExitCode             int32
	AgentID              string
	RetryCount           int32
	MaxRetries           int32
	Parallelism          int32
	ParallelIndex        int32
	Priority             int32
	CreatedAt            time.Time
	StartedAt            time.Time
	FinishedAt           time.Time
	IsTerminal           bool
	GeneratedByActionID  string
	Timeout              time.Duration
	EnvironmentVariables map[string]string
	Prompt               string
	InputFields          []*DispatchInput
	MatrixValues         map[string]string
	ErrorType            string
	ErrorReason          string
	Resources            *Resources
}

// ActionGraphEntry represents one node in a run's execution graph.
type ActionGraphEntry struct {
	Kind                v1.ActionGraphEntryKind
	Level               int32
	Action              *Action
	FanoutKind          v1.ActionGraphFanoutKind
	AggregateState      string
	AggregateStartedAt  time.Time
	AggregateFinishedAt time.Time
	Count               int32
	Label               string
}

// ActionGraph holds the ordered graph entries for a run.
type ActionGraph struct {
	Entries []*ActionGraphEntry
}

// AnnotationStyle is the visual severity of a run or action annotation.
type AnnotationStyle string

const (
	AnnotationInfo    AnnotationStyle = "info"
	AnnotationWarning AnnotationStyle = "warning"
	AnnotationError   AnnotationStyle = "error"
	AnnotationSuccess AnnotationStyle = "success"
)

// Annotation is a Markdown note attached to a run or action.
type Annotation struct {
	ID        string
	RunID     string
	ActionID  string
	Style     AnnotationStyle
	Body      string
	CreatedAt time.Time
}

// RunSnapshot is the full run state, graph, URLs, and annotations returned by Runs.Get.
type RunSnapshot struct {
	Run                 *Run
	Graph               *ActionGraph
	CommitURL           string
	HeadCommitURL       string
	PullRequestURL      string
	SupersededActionIDs map[string]string
	Annotations         []*Annotation
}

// RunPage is one page of listed runs.
type RunPage struct {
	Runs          []*Run
	NextPageToken string
}

// Metadata is a persistent per-flow key/value record.
type Metadata struct {
	FlowID    string
	Scope     string
	Key       string
	Value     string
	RunID     string
	ActionID  string
	CreatedAt time.Time
	UpdatedAt time.Time
}

// WorkspaceSecret is write-only metadata for a stored workspace secret.
type WorkspaceSecret struct {
	ID          string
	Name        string
	WorkspaceID string
	CreatedBy   string
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// WorkspaceSecretEvent is one audit event for a workspace secret.
type WorkspaceSecretEvent struct {
	ID           int64
	EventType    string
	SecretNames  []string
	ActorID      string
	ActionID     string
	RunID        string
	CreatedAt    time.Time
	ActorDisplay string
	FlowName     string
	RunNumber    int32
	ActionLabel  string
}

// WorkspaceVariable is a plaintext workspace variable.
type WorkspaceVariable struct {
	ID          string
	Name        string
	Value       string
	WorkspaceID string
	CreatedBy   string
	CreatedAt   time.Time
	UpdatedAt   time.Time
}

// UploadActionsResult is returned by actionctx.Context.UploadActions.
type UploadActionsResult struct {
	ActionsCreated  int32
	InsertedActions []*Action
}
