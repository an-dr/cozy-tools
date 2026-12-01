# ADR-003: Capabilities are requested by the guest and granted by the user

## Problem

A Tool can move windows and capture hotkeys, so a Tool someone else wrote is as powerful as any program. bones lets only the composition root deny a guest topics (bones ADR-042), and rejects a manifest that grants its own permissions, because a guard the guarded code writes guards nothing.

## Decision

A Tool's manifest lists the capabilities it requests. `bones-consent` shows the request to the user, stores the answer per guest and request, and produces the deny-list for everything not granted. The composition root gives that deny-list to the guest host. A new Tool, or one whose request changes, waits until the user answers. `bones-consent` names neither Lua nor cozy-tools, so it serves the WASM host as well and can move into bones.

## Rationale

The manifest asks and the user decides, so the guard is still set by the composition root, on the user's behalf. Keeping consent in its own crate lets bones adopt it beside `bones-module-lua`; that move needs a bones ADR extending ADR-042 with user-approved requests.

## Rejected alternatives

- Full trust: simplest, but a downloaded Tool could do anything.
- Enforcing the manifest without asking: catches mistakes, not malice.
- Consent inside the app only: simpler, but not reusable by bones or other apps.

## Since

The crate moved into bones as `bones-kernel-consent`, behind the `consent` feature ([bones ADR-050](https://github.com/an-dr/bones/blob/main/docs/adr/ADR-050-guests-request-capabilities-and-the-user-grants-them.md)); cozy-tools uses it as `bones_kernel::consent`.
