package enactr

import (
	"context"
	"errors"
	"time"

	"connectrpc.com/connect"

	"github.com/enactr/sdk-go/internal/wire"
)

// authInterceptor attaches User-Agent, optional enactr-workspace, per-call
// timeout, and Bearer JWT from tokenManager, with reactive 401 retry-once.
func authInterceptor(tm *tokenManager, workspace string, timeout time.Duration) connect.UnaryInterceptorFunc {
	return func(next connect.UnaryFunc) connect.UnaryFunc {
		return func(ctx context.Context, req connect.AnyRequest) (connect.AnyResponse, error) {
			callCtx := ctx
			var cancel context.CancelFunc
			if timeout > 0 {
				callCtx, cancel = context.WithTimeout(ctx, timeout)
				defer cancel()
			}

			req.Header().Set("User-Agent", wire.UserAgent)
			if workspace != "" {
				req.Header().Set(wire.WorkspaceHeader, workspace)
			}

			jwt, gen, err := tm.get(callCtx)
			if err != nil {
				return nil, err
			}
			req.Header().Set("Authorization", "Bearer "+jwt)

			resp, err := next(callCtx, req)
			if err == nil {
				return resp, nil
			}
			if callErr := callCtx.Err(); callErr != nil {
				return nil, callErr
			}

			var cErr *connect.Error
			if errors.As(err, &cErr) && cErr.Code() == connect.CodeUnauthenticated {
				newJWT, _, refreshErr := tm.forceRefresh(callCtx, gen)
				if refreshErr != nil {
					return nil, refreshErr
				}
				req.Header().Set("Authorization", "Bearer "+newJWT)
				resp, err = next(callCtx, req)
				if err != nil && callCtx.Err() != nil {
					return nil, callCtx.Err()
				}
				return resp, err
			}
			return nil, err
		}
	}
}
