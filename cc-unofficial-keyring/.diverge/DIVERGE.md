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
key, and any number of Claude Code OAuth tokens. Every agent of one
Claude Code agent image shares one keyring, and each run signs in from
it.

This image is not made, endorsed or supported by Anthropic.

An OAuth token here is the token `claude setup-token` prints for a
Claude subscription.

## Setting it up

Make the keyring for your Claude Code agent image, and give it to the
agent you will keep it through: one that may use its tools (see "Who
can use its tools"), such as a Citizen.

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:<the keyring digest the agent's page names>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/cc-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"cc_agent_digest": "sha256:<the Claude Code agent image's digest>"}
}'
# {"created":"<keyring template id>"}
diverge run agents edit '{"agent":{"name":"<that agent>"},"patch":[{"op":"add","path":"/tools/<keyring template id>","value":{}}]}'
```

- **`cc_agent_digest`** is the digest of the Claude Code agent image
  your agents are made from. It is the keyring's one argument.
- **Copy the template as it is, and add nothing.** The agents find
  their keyring by this template: one that differs is another keyring,
  which no agent signs in from.
- **Once is enough.** Every agent of that image signs in from it, and
  each of them has it already: the agent's image declares it.

## Using it

Call its tools through the agent you gave it to. That agent sees each
of them as `cc-unofficial-keyring_<tool>`:

```bash
A='{"agent":{"name":"<that agent>"}}'
read -rsp 'token: ' T; echo
diverge run agents connect call-tool --name cc-unofficial-keyring_add_claude_code_oauth_token --arguments "{\"claude_code_oauth_token\":\"$T\"}" "$A"; unset T
read -rsp 'key: ' T; echo
diverge run agents connect call-tool --name cc-unofficial-keyring_set_anthropic_api_key --arguments "{\"anthropic_api_key\":\"$T\"}" "$A"; unset T
diverge run agents connect call-tool --name cc-unofficial-keyring_list_claude_code_oauth_tokens "$A"
diverge run agents connect call-tool --name cc-unofficial-keyring_delete_claude_code_oauth_token --arguments '{"id":3}' "$A"
```

`read -s` takes the credential without showing it, and keeps it out of
your shell's history. A credential typed on the command line itself
stays there.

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

## Who can use its tools

- **You**, through an agent that has the keyring, as above.
- **A Claude Code agent**, only where its template says
  `"keyring_manager": true`. It sees them as
  `cc-unofficial-keyring_add_claude_code_oauth_token` and so on.
  Otherwise it signs in from the keyring and cannot change it.
- **Any other agent you give the keyring to**, with the same
  `agents edit` as above. Give it only to an agent you would trust
  with the credentials' upkeep.

## What it is allowed to do

It asks to read the templates, arguments included, of the agents that
have it. It reads one thing there: a Claude Code agent's
`keyring_manager`.

It has an API, which the Claude Code agents use by themselves to sign
in. There is nothing in it for you to call.

## What it keeps

The credentials, and the record of the runs made on each, until the
keyring's template is deleted.

A keyring belongs to one digest of the Claude Code agent image. Agents
made from another digest, a new release among them, have another
keyring, which starts empty.

Source: [github.com/WiggidyW/diverge-cc-unofficial](https://github.com/WiggidyW/diverge-cc-unofficial),
in the folder [`cc-unofficial-keyring`](https://github.com/WiggidyW/diverge-cc-unofficial/tree/main/cc-unofficial-keyring).
