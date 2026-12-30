---
{
  "type": "tool",
  "name": "cc-unofficial-keyring",
  "description": "Holds the Anthropic API key and Claude Code OAuth tokens that Claude Code agents sign in with, and the tools that keep them.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "Which Claude Code agents the keyring is for.",
    "type": "object",
    "properties": {
      "cc_agent_digest": {
        "description": "The digest of the Claude Code agent image whose agents sign in\nfrom this keyring, as `sha256:…`. A different digest is a\ndifferent keyring, with credentials of its own.",
        "type": "string"
      }
    },
    "additionalProperties": false,
    "required": [
      "cc_agent_digest"
    ]
  },
  "memory": 134217728,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "template",
  "api": true
}
---
# Claude Code keyring (unofficial)

Holds what the **Claude Code agents** sign in with: one Anthropic API
key, and any number of Claude Code OAuth tokens. Any number of agents
share one keyring, and each run signs in from it.

This image is not made, endorsed or supported by Anthropic.

An OAuth token here is the token `claude setup-token` prints for a
Claude subscription.

## Setting it up

Make a tool template, and attach it to the agent you will keep the
credentials through, such as a Citizen:

```json
{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/cc-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"cc_agent_digest": "sha256:<the Claude Code agent image's digest>"},
  "authorizer": "none"
}
```

- **`cc_agent_digest`** is the digest of the Claude Code agent image
  your agents are made from. It is the keyring's one argument.
- **`authorizer`** is `"none"`: the keyring asks the civilization for
  nothing.
- **Each Claude Code agent names this template's id**, as its `keyring`
  argument. It does not need the keyring as a tool.
- **Another template is another keyring**, which starts empty, whatever
  differs in it.

## Using it

An agent that has it sees each tool as `cc-unofficial-keyring_<tool>`.
To put in a subscription's token, or the API key, or both, send that
agent the credential in a message and ask it to call
`cc-unofficial-keyring_add_claude_code_oauth_token` or
`cc-unofficial-keyring_set_anthropic_api_key` with it. The credential is
then in that agent's messages and its log.

| tool | what it does |
|---|---|
| `set_anthropic_api_key` | Sets the API key, in place of any set before. Takes `anthropic_api_key`. The record of runs made on the key it replaces is deleted. |
| `add_claude_code_oauth_token` | Adds one token. Takes `claude_code_oauth_token`, answers its `id`. A token already there is not added twice. |
| `list_claude_code_oauth_tokens` | Lists the tokens, oldest first. |
| `delete_claude_code_oauth_token` | Deletes one token, by its `id`, and the record of its runs. |
| `list_claude_code_oauth_token_runs` | Lists the runs made on one token. Takes its `id`, a `limit`, and optionally `before_index`. |
| `list_anthropic_api_key_runs` | Lists the runs made on the API key. Takes a `limit`, and optionally `before_index`. |

**No tool shows a credential.** The API key is never returned, and a
token is listed only by its `id` and its last four characters.

A listed token:

```json
{"id": 3, "ending": "a1b2", "added": "2026-12-03T20:00:00Z",
 "usage": {"used": 0.49, "resets_at": "2026-12-06T09:00:00Z", "reported_at": "2026-12-03T23:10:00Z", "exhausted": ["claude-opus-5-5"]}}
```

| member | what it tells you |
|---|---|
| `used` | the fraction of the subscription used in the current interval, as the agents last reported it |
| `resets_at` | when that interval ends. Once it has passed, `used` is 0 and `exhausted` is empty |
| `exhausted` | the models the token is out of usage for, until then |

A run starts on the token with the most usage left, and leaves out one
that is exhausted for its model. The API key is tried last.

A listed run, newest first, at most `limit` of them (1 to 1000). To
read further back, give the `index` of the oldest you have as
`before_index`:

```json
{"index": 812, "at": "2026-12-03T23:10:00Z", "status": "usage_limited", "partial": true}
```

| `status` | what happened |
|---|---|
| `success` | the run worked |
| `authorization_failure` | the credential was refused: replace it |
| `usage_limited` | out of usage: a subscription at its limit, or the account out of credits. For the API key, always credits |

A failure also has `partial`: `true` if the run had gone some way
before it failed.

## Who can use it

- **Its tools: every agent that has it**, by attachment or by its
  template. A Claude Code agent that has it can change the credentials
  it signs in with; one that only names it cannot. Give it only to
  agents you would trust with the credentials' upkeep.
- **The credentials themselves: agents of the Claude Code agent image
  you named**, and nobody else. They fetch them to sign in, by its API.
  There is nothing in it for you to call. Any agent made from that image
  can, once its `authorizer` allows it.

## What it keeps

The credentials, and the record of the runs made on each, until the
keyring's template is deleted.

A keyring belongs to one digest of the Claude Code agent image. Agents
made from another digest, a new release among them, need another
keyring.

Source: [github.com/WiggidyW/diverge-cc-unofficial](https://github.com/WiggidyW/diverge-cc-unofficial),
in the folder [`cc-unofficial-keyring`](https://github.com/WiggidyW/diverge-cc-unofficial/tree/main/cc-unofficial-keyring).
