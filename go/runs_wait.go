package enactr

import (
	"context"
	"math/rand/v2"
	"time"

	"github.com/enactr/sdk-go/internal/wire"
)

// WaitOptions configures adaptive polling in Runs.Wait.
type WaitOptions struct {
	Timeout         time.Duration
	MaxPollInterval time.Duration
	StopOnBlocked   bool
	OnStateChange   func(*RunSnapshot)
	OnBlockedAction func(*Action)
}

// Wait adaptively polls GetRun (1s -> 2s -> 5s with +-20% jitter) until the run
// reaches a terminal state, hits a blocked state (when StopOnBlocked is true),
// times out, or ctx is canceled.
func (c *RunClient) Wait(ctx context.Context, flowRef string, runNumber int32, opts WaitOptions) (*RunSnapshot, error) {
	if err := validateFlowRefAndRun(flowRef, runNumber); err != nil {
		return nil, err
	}
	waitCtx := ctx
	var cancel context.CancelFunc
	if opts.Timeout > 0 {
		waitCtx, cancel = context.WithTimeout(ctx, opts.Timeout)
		defer cancel()
	}

	started := time.Now()
	prevRunState := ""
	prevActionStates := make(map[string]string)
	seenBlocked := make(map[string]bool)

	for {
		snap, err := c.Get(waitCtx, flowRef, runNumber)
		if err != nil {
			return nil, err
		}

		changed := false
		if snap.Run != nil && snap.Run.State != prevRunState {
			prevRunState = snap.Run.State
			changed = true
		}

		hasBlockedAction := false
		if snap.Graph != nil {
			for _, e := range snap.Graph.Entries {
				if e.Action == nil {
					continue
				}
				if prevActionStates[e.Action.ID] != e.Action.State {
					prevActionStates[e.Action.ID] = e.Action.State
					changed = true
				}
				if e.Action.State == "blocked" {
					hasBlockedAction = true
					if opts.OnBlockedAction != nil && !seenBlocked[e.Action.ID] {
						seenBlocked[e.Action.ID] = true
						opts.OnBlockedAction(e.Action)
					}
				}
			}
		}

		if changed && opts.OnStateChange != nil {
			opts.OnStateChange(snap)
		}

		if snap.Run != nil && snap.Run.IsTerminal {
			return snap, nil
		}
		if opts.StopOnBlocked && ((snap.Run != nil && snap.Run.State == "blocked") || hasBlockedAction) {
			return snap, nil
		}

		delay := adaptivePollDelay(time.Since(started), opts.MaxPollInterval)
		if err := wire.Sleep(waitCtx, delay); err != nil {
			return nil, err
		}
	}
}

func adaptivePollDelay(elapsed, maxInterval time.Duration) time.Duration {
	var base time.Duration
	switch {
	case elapsed < 30*time.Second:
		base = 1 * time.Second
	case elapsed < 2*time.Minute:
		base = 2 * time.Second
	default:
		base = 5 * time.Second
	}
	if maxInterval > 0 && base > maxInterval {
		base = maxInterval
	}
	// Apply +-20% jitter, bounded by maxInterval when set.
	factor := 0.8 + 0.4*rand.Float64()
	delay := time.Duration(float64(base) * factor)
	if maxInterval > 0 && delay > maxInterval {
		delay = maxInterval
	}
	return delay
}
