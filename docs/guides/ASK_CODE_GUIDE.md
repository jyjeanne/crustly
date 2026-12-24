# Ask and Code

Crustly answers each message in one of two modes.

- **Ask** reads, analyses, explains and proposes. It cannot change a file, run
  a command or use the network.
- **Code** also implements and verifies, with the usual approvals. It is the
  default, and what Crustly has always done.

Changing mode keeps the conversation and never grants a permission.

## Choosing the mode

| Type | Effect |
|---|---|
| `/ask <text>` | Send this message in Ask |
| `/code <text>` | Send this message in Code |
| `/ask`, `/chat-mode ask` | Switch the session to Ask |
| `/code`, `/chat-mode code` | Switch the session to Code |
| `/mode` | Show the mode and where it comes from |
| `/mode reset` | Go back to the configured default |

The border of the input shows the mode of your next message, `Ask` or `Code`.
The status bar shows what is running: `Ask · read-only`,
`Code, this message · Interactive`, `Code, plan · AutoPlan`. Answers given in Ask are marked `ask`.

- The mode is fixed when you send a message. Switching while a request runs
  affects the next one; `Esc` stops the current one.
- Skills follow the mode: `/ask /review 42` reviews without being able to edit.
- Attached [images](IMAGES_GUIDE.md) go with `/ask <text>` and `/code <text>`.
  `/visual-debug` follows the session's mode, except `/visual-debug fix`, which
  runs in Code.
- `Shift+Tab` still changes the Auto Mode in Ask, but it has no effect until a
  Code request.

The session remembers its mode. To start in Ask:

```bash
crustly --mode ask
crustly run --mode ask "How does authentication work?"
```

or, for every new session and `crustly run`:

```toml
[agent]
default_mode = "ask"

[agent.ask]
max_tool_rounds = 12      # rounds of tool calls before Ask must answer
```

`--mode` comes first, then the session's own mode, then `default_mode`. A
repository's configuration can only set `"ask"` and a lower `max_tool_rounds`.

## From an answer to a change

Agreeing in words ("go ahead", "yes, do it") starts nothing: Ask stays Ask.
Two commands do.

**`/code <what to do>`** implements it now. Crustly keeps the last question and
answer in the context, reads the files again from disk, and asks before each
edit as in any Code message.

**`/architect --from-chat [text]`** prepares a [proposal](ARCHITECT_GUIDE.md) to
review first. It suits several files, or a change worth checking. The architect
does not see your conversation: Crustly writes a brief of what was discussed in
Ask since your last Code message. Your own messages are copied word for word; the
model summarises the rest, and Crustly marks the files that do not exist or that
changed. The review shows the brief in full. **Read it**: if it lost something,
`Tab` asks for changes. A discussion of one short exchange is passed as it is.

## What Ask can use

Reading and searching files, the repo map, documents, skills, long-term memory
(reading only), sub-agents (read-only too), and two tools of its own:

- `git_inspect`: status, branches, changed files, diff, log and one commit. It
  starts no program, so nothing in a repository's Git configuration runs. It
  leaves out the files your `deny_paths` hide.
- `read_diagnostics`: what the project's [checks](VERIFICATION_GUIDE.md) last
  found, and whether files changed since. It never runs one: use `/verify`.

There is no shell, not even for `ls` or `cargo test`: a build writes files and
runs the project's code. If a model tries something else, the call is refused and
one line under the answer says so.

### MCP tools

They are refused in Ask unless you list them, by name, in **your own**
configuration:

```toml
[[mcp.servers]]
name = "okf"
command = "okf-mcp"
read_only_tools = ["explore"]
```

**This list rests on your word.** Crustly cannot check what a server does with a
call: it may write files or send your code elsewhere, whatever it says about
itself. A listed tool therefore asks before each call in Ask, `FullAuto`
included, and shows everything it is about to be sent.

## Limits

- Ask protects your files and keeps your code from being sent through a tool.
  The conversation, with the files that are read, still goes to your model's
  provider.
- Crustly writes its own files in `.crustly/` and its database in both modes.
- In Code, `web_fetch` and `web_search` run without asking, as before.
- On small models, how good the answers and briefs are has not been measured.

See the [security model](SECURITY_MODEL.md) and the
[specification](../ask-code-modes.md).
