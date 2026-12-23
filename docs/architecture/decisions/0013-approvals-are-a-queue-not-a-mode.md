# ADR 0013: Approval requests are a queue shown over any screen, not a mode

- **Status:** Accepted
- **Date:** 2026-12-23
- **Related:** `docs/tui-redesign.md` §6, ADR 0010.

## Context

A permission request used to be `AppMode::ToolApproval` plus one
`pending_approval` slot. Any other change of mode hid it, the answer always
led to the chat, and a second request replaced the first, whose run then
waited for its five minutes. A letter typed for the chat could approve a
command that had just appeared.

## Decision

- `tui/approvals.rs` holds a queue. Its first request takes the place of the
  input, over whatever screen is open. `AppMode::ToolApproval` no longer
  exists.
- A request carries its session and who asks (`Requester`). A sub-agent's
  names the user's session it works for.
- Letters answer once the card has been on screen for 500 ms and no key was
  pressed for as long; until then they go to the draft. `Esc` denies at once.
  `Enter` never approves.
- What does not fit on the card cannot be approved from it: `y` opens the
  details. Characters a terminal would hide or reorder are written out.
- The five minutes start when a request reaches the front of the queue.
- Each session has its own cancellation token, and cancelling a run removes
  its requests.

## Consequences

- The interface still decides nothing: `llm::agent::authorization::gate` says
  whether a call asks. The card appears for any request that arrives, whatever
  the mode, `FullAuto` included.
- A new screen needs no code for approvals. A key handler must not assume that
  its screen receives every key: `handle_key_event` gives them to the card
  first.
