# ADR 0013: Images are stored attachments, resolved per request

- **Status:** Accepted
- **Date:** 2026-12-23
- **Related:** `docs/guides/IMAGES_GUIDE.md`, ADR 0007, ADR 0010.
- **Note:** the comment in its migration, which must not change, says ADR 0012.

## Context

The providers could convert an image block, but nothing could create one, and
the database kept only the text of a message. Three things make images
different from text: they are large, they often show private data, and many
models silently ignore or invent what is in them.

## Decision

- **An image is copied when it is attached**, into `attachments/` next to the
  database, under names made of identifiers. The conversation holds an
  `AttachmentRef`, never the bytes.
- **The bytes are read for one request.** `resolve_images` puts them into the
  request just before it is sent, after the prompt prefix was observed. Every
  converter refuses a reference that was not resolved.
- **`plan_images` decides before every model call**, from facts gathered
  beforehand: where the provider runs, whether the model reads images, what
  the provider accepts. An image of the message being answered is sent or the
  request is refused; one of an earlier message is sent or replaced by a note.
- **Images stay local unless the user's own configuration says otherwise**
  (`[privacy] allow_images`). In doubt, a destination is remote. A fallback
  counts as another destination, even a local one.
- **Whether a model reads images is a `Cap`**, with where the value comes
  from. When nobody knows, the user is asked; the answer holds for one
  session, provider, address, model and fingerprint, and is never written.
- **Files follow their rows.** Rows are deleted in a transaction, files after
  it. Whatever that leaves behind goes at a later start.

## Consequences

- A session keeps working after a switch to a text-only model.
- A new block kind or combination still has to be handled in every converter,
  and a new entry point must go through `RequestOptions::attachments`.
- `Provider::supports_vision` is gone; `vision` takes its place.
- Deleted files are not overwritten and may stay recoverable on disk.
- That a given server really reads images is proven only by asking it:
  `crustly openai-compatible doctor <name> --vision`.
- How often `/visual-debug` is right has not been measured.
