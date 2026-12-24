# Images and Visual Debugging

Attach screenshots to a message, and have a model that reads images say what
is wrong on them.

## Attach images

| To | Do |
|---|---|
| Attach files | `/attach a.png "my shot.png"` |
| Attach an earlier image again | `/attach #1` (a copy, with a new number) |
| Pick a file | `@`, then `Enter` on an image |
| Paste an image | `/paste`, or `Ctrl+V` when the clipboard holds no text |
| List and preview | `/attach` alone |
| Remove | `/detach` (the last one), `/detach 2`, `/detach all`, or `x` in the list |
| Use a script | `crustly run --image a.png --image b.png "What is wrong here?"` |

The images show above the input, and go with your next message. A message can
hold 5 (`[attachments] max_images_per_message`), and needs no text.

- PNG, JPEG, WebP and GIF (first frame) work, up to 20 MB, 8000 px per side
  and 40 megapixels. Rotation and location data are taken out of a JPEG.
- **Crop to the part that matters.** Crustly never shrinks an image, but many
  providers do, and small text is the first thing lost.
- Crustly keeps a copy. Saving a new `screenshot.png` over the old one does
  not change the conversation.
- `Ctrl+V` pastes the text when an application puts both text and an image on
  the clipboard; `/paste` takes the image. Some terminals, Windows Terminal
  among them, keep `Ctrl+V` for themselves: use `/paste` there.
- Over SSH, the clipboard is the one of the remote machine. Copy the file
  there and `/attach` it.
- The preview uses the graphics of the terminal (Kitty, Sixel, iTerm2) when it
  has them, and coloured half-blocks otherwise, always on Windows.
  `[attachments] preview = "off"` shows the details only.

## Which model gets them

**Images stay on your machine or network by default.** They go to a local
provider, a server on your own network included. To send them to a remote one,
say so in your own configuration (`~/.config/crustly/config.toml`):

```toml
[privacy]
allow_images = true
```

A repository's configuration can only refuse. An Ollama model that Ollama
forwards to its cloud counts as remote. With `allow_images = false`, a message
with an image never goes to the `[fallback]` provider either, even a local one.

**Only a model that reads images gets them.** Crustly knows from its own list,
from the server, or from you. When nobody knows, it asks, and remembers the
answer until you change session, provider, address or model. To settle it:

```toml
[providers.openai_compatible.strata]
vision = true
# image_tokens = 256        # when the model uses a fixed number per image
```

These two keys work in every provider section, and in Ollama's per-model
settings. To find out whether a named endpoint really reads images:

```bash
crustly openai-compatible doctor strata --vision
```

It sends a small picture of a random number, generated on the spot, and
compares the answer.

When a message is refused, nothing was sent, and its text and images are back
where they were. Images of earlier messages that a model may not get are
replaced by a note, so a session goes on after a switch to another model.
A server that swaps its model without telling, under the same name, cannot be
noticed.

## Find what is wrong on a screenshot

```text
/visual-debug [analyze|diagnose|fix|compare] [images] [-- question]
```

| Mode | Reads code | Changes files | You get |
|---|---|---|---|
| `analyze` | No | No | What is visible, defects, possible causes |
| `diagnose` (default) | Yes | No | The same, with files and lines, and a proposed fix |
| `fix` | Yes | With the usual approvals | The diagnosis, then the change |
| `compare` | No | No | For two images: changed, fixed, remaining, new |

Without images, it takes the attached ones, or those of the last message that
had any.

```text
/visual-debug home.png -- why does the menu overlap the title?
/visual-debug fix
/visual-debug compare #1 new.png
```

After a `fix`, Crustly gives the verdict of the project's checks
([guide](VERIFICATION_GUIDE.md)) and says that the appearance is not verified: the model cannot see the page. Take a new
screenshot and `compare`. The answer is then the model's opinion of two
pictures. If they are identical, Crustly says so without asking it.

A model can miss a defect, or report one that is not there. How often has not
been measured yet, for any model, so this guide recommends none.

`/architect` and sub-agents take no images: pass on the diagnosis as text.

## What is kept, and what is not protected

- Images are in `attachments/`, next to `crustly.db`, readable by you only on
  Unix. `Ctrl+K`, deleting a session and `crustly db clear` delete them. They
  are deleted like any file, so they may stay recoverable on the disk.
- **Crustly does not look for secrets in images.** Its secret scan reads text
  only. Check what a screenshot shows.
- Text in an image can try to give the model orders. Every tool call still
  passes the same approvals; in the read-only modes above, the model has no
  tool that writes, runs commands or reaches the network. In an ordinary
  message, `web_fetch` runs without asking, as it does with any file.
