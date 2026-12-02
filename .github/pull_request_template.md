## What changed

<!-- Describe the user-visible outcome, not only the implementation. -->

## Why

<!-- Link the issue or explain the problem this solves. -->

## Verification

<!-- List the actual commands and end-to-end scenarios exercised. -->

- [ ] `pnpm lint`
- [ ] `pnpm typecheck`
- [ ] `pnpm test`
- [ ] `pnpm build:renderer`
- [ ] Python worker checks pass when worker code changes
- [ ] Full desktop package (`pnpm build:worker` + `pnpm build`) verified locally when packaging or bundling changes
- [ ] The original user scenario was exercised
- [ ] No credentials, private prompts, or personal History files are included

## Screenshots

<!-- Required for visual changes; include before and after when useful. -->

## Remaining limitations

<!-- State anything not verified or intentionally left out. -->
