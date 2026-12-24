---
{
  "type": "agent",
  "name": "cc-unofficial-agent",
  "description": "An unofficial agent that runs Claude Code.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Agent",
    "description": "What the agent runs: the model, how it thinks, and which of Claude\nCode's built-in tools are on. No credential is an argument.",
    "type": "object",
    "properties": {
      "model": {
        "description": "The model to run.",
        "type": "string"
      },
      "keyring_manager": {
        "description": "Whether the agent itself may change the credentials it signs\nin with: set the API key, and list, add and delete OAuth\ntokens. With `false` it signs in from its keyring and cannot\nchange what is in it.",
        "type": "boolean"
      },
      "use_install_cache": {
        "description": "Whether Claude Code's install is kept in the database, for every\nagent of this image to unpack: with `true`, the first container to\nstart installs Claude Code from npm and keeps it, and the others\nunpack what was kept; with `false`, every container installs it\nfrom npm as it starts, and nothing is kept.",
        "type": "boolean"
      },
      "tools": {
        "description": "Claude Code's built-in tools to switch on. Each one left out\nor `false` is off, and with `tools` left out all of them are\noff. The tools Diverge serves the agent, and `Skill`, are\nalways on.",
        "$ref": "#/$defs/Tools",
        "default": {}
      },
      "thinking": {
        "description": "Whether to think before answering.",
        "type": [
          "boolean",
          "null"
        ]
      },
      "effort": {
        "description": "How much effort to spend thinking. It means something only\nwith `thinking` on.",
        "anyOf": [
          {
            "$ref": "#/$defs/Effort"
          },
          {
            "type": "null"
          }
        ]
      }
    },
    "required": [
      "model",
      "keyring_manager",
      "use_install_cache"
    ],
    "$defs": {
      "Tools": {
        "description": "Claude Code's built-in tools, each a switch: `true` is on, and one\nleft out or `false` is off.",
        "type": "object",
        "properties": {
          "bash": {
            "description": "`Bash`: runs a command, with an optional timeout and\noptionally in the background.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "read": {
            "description": "`Read`: reads a file by absolute path, with `offset` and `limit`\nfor large files and `pages` for PDFs.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "write": {
            "description": "`Write`: writes a whole file, overwriting.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "edit": {
            "description": "`Edit`: exact-string replacement in a file.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "notebook_edit": {
            "description": "`NotebookEdit`: replaces, inserts or deletes one Jupyter cell.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "glob": {
            "description": "`Glob`: file pattern matching.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "grep": {
            "description": "`Grep`: ripgrep over the workspace (ripgrep ships with the\nbinary).",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task": {
            "description": "`Task` (also spelled `Agent`): launches a sub-agent. Its chunks\nreach the run's stream attributed by `parent_tool_call_id`.\nLocal sub-agents only: `isolation: remote` needs a cloud\nenvironment the container has no account for.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "send_message": {
            "description": "`SendMessage`: messages a running named agent.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "list_agents": {
            "description": "`ListAgents`: lists addressable agents.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task_output": {
            "description": "`TaskOutput`: reads the output of a background task, blocking\nor not.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task_stop": {
            "description": "`TaskStop`: stops a background task by id.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "monitor": {
            "description": "`Monitor`: watches a command's stdout lines or a WebSocket's\nframes as events.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "workflow": {
            "description": "`Workflow`: runs a deterministic multi-agent orchestration\nscript.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "todo_write": {
            "description": "`TodoWrite`: the session's structured todo list.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task_create": {
            "description": "`TaskCreate`: creates an entry on the session's task board.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task_get": {
            "description": "`TaskGet`: reads one task board entry.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task_update": {
            "description": "`TaskUpdate`: updates one task board entry.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "task_list": {
            "description": "`TaskList`: lists the task board.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "report_findings": {
            "description": "`ReportFindings`: reports code-review findings as a typed list.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "repl": {
            "description": "`REPL`: runs JavaScript with persistent state and top-level\nawait.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "web_fetch": {
            "description": "`WebFetch`: fetches a URL and runs a prompt over the content.\nNeeds outbound network from the container.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "web_search": {
            "description": "`WebSearch`: searches the web, with domain allow and block\nlists. Needs outbound network from the container.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "enter_worktree": {
            "description": "`EnterWorktree`: creates or switches into a git worktree. Needs\nthe workspace to be a git repository.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "exit_worktree": {
            "description": "`ExitWorktree`: leaves the worktree, keeping or removing it.",
            "type": [
              "boolean",
              "null"
            ]
          },
          "sleep": {
            "description": "`Sleep`: waits.",
            "type": [
              "boolean",
              "null"
            ]
          }
        }
      },
      "Effort": {
        "description": "How much effort the model should spend before answering.",
        "oneOf": [
          {
            "description": "Least.",
            "type": "string",
            "const": "low"
          },
          {
            "description": "Balanced.",
            "type": "string",
            "const": "medium"
          },
          {
            "description": "More.",
            "type": "string",
            "const": "high"
          },
          {
            "description": "Above high, below max.",
            "type": "string",
            "const": "xhigh"
          },
          {
            "description": "As much as the model will spend.",
            "type": "string",
            "const": "max"
          }
        ]
      }
    }
  },
  "memory": 536870912,
  "disk": 1073741824,
  "mode": "lazy",
  "chat": {
    "prompt_modalities": {
      "image": true,
      "audio": false,
      "file": false
    }
  },
  "structured_decisions": false
}
---
# Claude Code agent (unofficial)

An agent that runs **Claude Code**, with the tools Diverge serves the
agent.

This image is not made, endorsed or supported by Anthropic. Claude
Code's own terms apply to you.

## Before you start

- **A way for Claude Code to sign in**, one or both of:
  - a Claude subscription: on any machine where you are signed in, run
    `claude setup-token`. It prints a token that lasts a year;
  - an Anthropic API key.
- **A provider that reaches the npm registry.** The image does not
  contain Claude Code: an agent fetches it as it starts. With
  `use_install_cache` `true` only the first agent to start fetches it,
  and takes longer to start; with `false` every agent does, each time
  it starts.

## Setting it up

### 1. Make the agent

```bash
diverge run agents templates create '{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/cc-unofficial-agent"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"model": "claude-opus-5-5", "keyring_manager": false, "use_install_cache": true}
}'
# {"created":"<agent template id>"}
diverge run agents create '{"template":"<agent template id>","name":"<name>"}'
```

| argument | what it is |
|---|---|
| `model` | The model to run, as Claude Code names it. Required. |
| `keyring_manager` | `true` or `false`: whether the agent itself may change the credentials it signs in with. Required. |
| `use_install_cache` | `true` or `false`: whether Claude Code's install is kept for every agent of this image to unpack (`true`), or installed from npm each time an agent starts (`false`). Required. |
| `tools` | Claude Code's built-in tools to switch on, each `true` or `false`. Left out, all of them are off. The tools Diverge serves the agent, and `Skill`, are always on. |
| `thinking` | `true` or `false`: whether to think before answering. |
| `effort` | How much to think, with `thinking` on: `low`, `medium`, `high`, `xhigh` or `max`. |

The built-in tools `tools` can switch on:

```
bash  read  write  edit  notebook_edit  glob  grep  task  send_message
list_agents  task_output  task_stop  monitor  workflow  todo_write
task_create  task_get  task_update  task_list  report_findings  repl
web_fetch  web_search  enter_worktree  exit_worktree  sleep
```

For example `"tools": {"bash": true, "read": true, "edit": true}`.

**Choosing `use_install_cache`.** The install is kept in the
civilization's database, so keeping it and unpacking it cross the
distance between the civilization and the provider: about 160 MB each
way. Where the two are near each other, `true` saves every agent but
the first the download. Where they are far apart, `false` is faster:
the provider fetches Claude Code from npm in seconds.

### 2. Put a credential in its keyring

Every agent made from this image signs in from one shared keyring, a
tool of its own image, which the agent declares by itself. An agent
cannot run until the keyring holds a credential, so fill it before the
first message.

The keyring is filled through an agent that may use its tools: give it
to one, such as a Citizen. A Claude Code agent may use them only where
its template says `"keyring_manager": true`.

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:3ab7eed82574ce2581a217eec35b6de47babd134c552f9330d389b2a32656f60",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/cc-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"cc_agent_digest": "sha256:<this image's digest>"}
}'
# {"created":"<keyring template id>"}
diverge run agents edit '{"agent":{"name":"<that agent>"},"patch":[{"op":"add","path":"/tools/<keyring template id>","value":{}}]}'
```

Then add a subscription's token, or set the API key, or both, through
that agent:

```bash
A='{"agent":{"name":"<that agent>"}}'
read -rsp 'token: ' T; echo
diverge run agents connect call-tool --name cc-unofficial-keyring_add_claude_code_oauth_token \
  --arguments "{\"claude_code_oauth_token\":\"$T\"}" "$A"; unset T
read -rsp 'key: ' T; echo
diverge run agents connect call-tool --name cc-unofficial-keyring_set_anthropic_api_key \
  --arguments "{\"anthropic_api_key\":\"$T\"}" "$A"; unset T
```

- **Copy the keyring's template as it is**, with the same digest of
  this image you gave the agent. The agent finds its keyring by that
  template: one that differs is another keyring, which no agent signs
  in from.
- **This is done once.** Every later agent of this image shares the
  same keyring, and needs no step 2.
- **`read -s` keeps the credential off the screen and out of your
  shell's history.** One typed on the command line itself stays there.

The keyring's other tools, which list and delete what it holds, are on
its own page.

### 3. Give it more tools

The agent is served every tool its record lists. Add one with the
tool's template id:

```bash
diverge run agents edit '{"agent":{"name":"<name>"},"patch":[{"op":"add","path":"/tools/<tool template id>","value":{}}]}'
```

## Using it

```bash
diverge run agents message '{"agent":{"name":"<name>"},"type":"chat","watch":true,
  "content":[{"type":"text","text":"hello"}]}'
```

- **One agent is one conversation.** Each message continues it.
- **It takes text and images.** It takes no audio, no files and no
  structured decisions.
- **A message sent while the agent is working joins what it is
  doing.**
- **You see when the conversation is compacted.** When Claude Code
  compacts the conversation to fit the model's context, a
  notification says so: `"kind": "compaction"`, with `"trigger"`
  `auto` or `manual`, and `"pre_tokens"`, how many tokens the
  conversation held before.

## Several subscriptions

Put more than one token in the keyring and the agents spread their
runs over them, starting each run on the one with the most usage
left.

When a token cannot be used, the agent moves on to the next one, and
to the API key last, even in the middle of a run. You see a
notification each time, naming the credential by its kind, its id in
the keyring and, for a token, its last four characters. When it was
the last one left to try, the run has failed.

| notification | what it means | what to do |
|---|---|---|
| `"kind": "credential"`, `"problem": "usage"` | That subscription is out of usage for the agent's model, or that credential's account is out of credits | Nothing: it is left out until its usage resets. Add another token to keep running meanwhile |
| `"kind": "credential"`, `"problem": "authorization"` | That token or key was refused | Replace it in the keyring: it is tried again at the start of every run |

## What it is allowed to do

It asks to use the API of the tools it has, which is how it signs in
from its keyring. It asks the civilization for nothing else.

With `keyring_manager: true` the agent can also set the API key, and
list, add and delete tokens. It is never shown a credential.

## What it keeps

The conversation, for as long as the agent exists.

## What to know before you rely on it

- **Claude Code's version is not fixed.** Agents of this image run the
  latest Claude Code, which may change every two days. With
  `use_install_cache` `true` they all run the same version, checked
  against the latest at most every two days; with `false` each runs
  the latest when it started. A release of Claude Code this image
  cannot drive breaks it until a new image is published.
- **After a switch of credential in the middle of a run, the agent is
  told to continue.** It picks up where it was, and may repeat the
  step it was on.
- **A new release of this image is a new keyring.** Agents made from
  another digest of this image do not share this one's credentials:
  do step 2 again for them.

## If it does not run

| what you see | why | what to do |
|---|---|---|
| The run fails with "the keyring holds no credential to try for this model" | Nothing was added, or it was added to a keyring made from another template | Step 2 again, exactly as written. It is right when `diverge run agents get '{"agent":{"name":"<name>"}}'` shows, under `dependencies`, the keyring template id you added to |
| The same, with credentials in the keyring | Every token is out of usage for the model, and there is no API key | Wait for a token's usage to reset, or add another |
| The first agent fails to start, or with `use_install_cache` `false` any agent | The provider could not reach the npm registry | Let it, and send the message again |
| The run fails with `"kind": "exited"` | Claude Code itself stopped before the run was over | Its `stderr` member is the end of what Claude Code said, which names the cause |
| Every run ends with an `authorization` notification | The token expired, or the key was revoked | Add a new one to the keyring |

Source: [github.com/WiggidyW/diverge-cc-unofficial](https://github.com/WiggidyW/diverge-cc-unofficial).
