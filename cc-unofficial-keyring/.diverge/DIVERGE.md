---
{
  "type": "tool",
  "name": "cc-unofficial-keyring",
  "description": "Holds the Anthropic API key and Claude Code OAuth tokens that Claude Code agents sign in with, and the tools that keep them.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments the tool is made with.\n\nThe tool holds the credentials Claude Code signs in with: one\nAnthropic API key, and any number of Claude Code OAuth tokens. It is a dependency\ntool, one for every agent that declares it with the same\narguments, and it serves its tools to whoever declares it; except\nthat an agent of the Claude Code agent's own image is served them only\nwhere its template says it may be. See [`caller`](crate::caller).\n\nA Claude Code agent declares the tool itself, and gives its own image's\ndigest, which it is told at its registration.",
    "type": "object",
    "properties": {
      "cc_agent_digest": {
        "description": "The image of the Claude Code agent: its manifest digest,\n`<algorithm>:<hex>`. An agent of this image is served the\ntool's tools only where its template's `keyring_manager` is\n`true`. Every other caller is served them.",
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
  "scope": "template"
}
---
# Claude Code keyring (unofficial)

The tool that holds what the **Claude Code agent** signs in with: one Anthropic
API key, and any number of Claude Code OAuth tokens. Every Claude Code agent
comes with it, and they all share one.

This image is not made, endorsed or supported by Anthropic.

An OAuth token here is the token `claude setup-token` prints for a
Claude subscription.

Source: [github.com/WiggidyW/diverge-cc-unofficial](https://github.com/WiggidyW/diverge-cc-unofficial),
in the folder [`cc-unofficial-keyring`](https://github.com/WiggidyW/diverge-cc-unofficial/tree/main/cc-unofficial-keyring).

## Its tools

| tool | what it does |
|---|---|
| `set_api_key` | Sets the Anthropic API key, in place of any set before. Takes `api_key`. |
| `list_oauth_tokens` | Lists the OAuth tokens, oldest first: each one's `id`, the last four characters of the token as `ending`, and when it was `added`. |
| `add_oauth_token` | Adds one OAuth token. Takes `oauth_token`, returns its `id`. A token already there is not added twice. |
| `delete_oauth_token` | Deletes one OAuth token. Takes its `id`. |

**No tool shows a credential.** The API key is never returned, and an
OAuth token is listed only by its `id` and its last four characters.

## Who gets the tools

- **A Claude Code agent** gets them only if its template has
  `keyring_manager: true`. Otherwise it has the keyring and none of
  its tools.
- **Anything else that declares the keyring** gets them.

## Giving another agent the keyring

A Claude Code agent declares the keyring by itself. To let another agent
manage the same credentials, declare the keyring in that agent's
template with the same argument: the Claude Code agent image's digest.

```json
{
  "image": {
    "digest": "the digest of this keyring image",
    "references": [{ "registry": "registry.diverge.network", "name": "ronald/cc-unofficial-keyring" }]
  },
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": { "cc_agent_digest": "the digest of the Claude Code agent image" }
}
```

The keyring is one for everything that declares it with the same
argument. A different `cc_agent_digest` is a different keyring, with
credentials of its own.
