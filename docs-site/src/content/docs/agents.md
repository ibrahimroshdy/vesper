---
title: AI agents, MCP and the command line
description: Let an AI agent run your screens. Vesper has an MCP server and a command line built in, with keys that only look or also change, and an undo for every change.
---

Ask an agent to change a screen, or do it from a terminal or a script. Both use the same tools, and
the hub has them built in.

| Ask | What the agent does |
|---|---|
| "What is on the kitchen screen?" | Looks at a picture of it |
| "Dinner is ready, on every screen, for ten minutes" | Sends a [message](/docs/hub/messages/) |
| "Show the weather for longer and drop the markets" | Changes the pages and their seconds |
| "12-hour clock, and Tokyo among the cities" | Changes the layout |
| "Put it back" | Undoes the last change |

## Connect an agent

<div class="vd-steps">

1. In the panel: **Settings**, **Agents**, **Add agent**. Give it a name, such as Desk agent, and
   choose whether it may only look, or look and change.

   <div class="vd-pair">

   ![The panel on a desktop: the Add an agent sheet over Settings, named Desk agent, with Look and change chosen](../../assets/panel/agent-add-1440.webp)

   ![The same sheet on a phone](../../assets/panel/agent-add-390.webp)

   </div>

2. The key is shown this once, with the hub's MCP address and both as a block for the agent's
   settings.

3. For Claude Code, with your hub's address and the key:

   ```sh
   claude mcp add --transport http vesper http://192.168.1.10:7900/mcp \
     --header "Authorization: Bearer vsp_..."
   ```

   Any other agent that speaks MCP takes the block:

   ```json
   {
     "mcpServers": {
       "vesper": {
         "type": "http",
         "url": "http://192.168.1.10:7900/mcp",
         "headers": { "Authorization": "Bearer vsp_..." }
       }
     }
   }
   ```

4. Ask it which screens you have.

</div>

An agent that starts a program instead of opening an address, on the machine the hub runs on, needs
no key:

```json
{
  "mcpServers": {
    "vesper": { "command": "docker", "args": ["exec", "-i", "vesper", "vesper", "mcp"] }
  }
}
```

The agent must be able to reach the hub. One that runs in somebody's cloud cannot see a hub on your
network, and Vesper does not need to be opened to the internet for the ones that run at home.

## What an agent may do

| | Only look | Look and change |
|---|---|---|
| See the screens, their layouts and their history | Yes | Yes |
| See a picture of a screen or a page, with whatever is on it: your calendar's events too | Yes | Yes |
| Change layouts and pages, add and rename screens, send messages, undo | No | Yes |
| Delete a screen or a layout | No | No |
| Add calendars, or read their links and passwords | No | No |
| Make keys, sign in, change the password | No | No |

Every change an agent makes is in [History](/docs/panel/history/) with the agent's name and a way
back. A key works until you remove it in **Settings**, **Agents**; a hub keeps 20 at most, and only
their hashes.

## The tools

| Tool | What it does |
|---|---|
| `list_screens` | Every screen, the page it shows, and the screens waiting to be added |
| `see_screen` | A picture of a screen now, or of one of its pages |
| `list_layouts`, `get_layout` | The layouts and their pages; one layout whole |
| `preview_layout` | A picture of a change that is not saved |
| `describe_options` | What a layout can hold: every field, page, template and widget |
| `search` | A place, a market's symbol or a country |
| `list_messages`, `list_changes` | The messages up now; the history, with who did what |
| `identify_screen` | A screen's name on it, for ten seconds |
| `add_screen`, `update_screen` | Claims a waiting screen; renames one, or gives it another layout |
| `update_page` | How long one page stays up, whether it is shown, its background |
| `set_pages` | Which pages a layout shows, in what order, for how long |
| `update_layout`, `create_layout` | Changes a layout: theme, formats, place, widgets; makes a new one |
| `send_message`, `end_messages` | Puts a message up; takes it down |
| `undo_change` | A layout back to how it was, or to any earlier version |

A key that only looks is offered the first nine, down to `list_changes`, and not the rest.

## The command line

The `vesper` command is in the hub's container, and there it needs no key:

```sh
docker exec vesper vesper screens
docker exec vesper vesper message "Dinner is ready" --minutes 10
docker exec vesper vesper pages now,weather:30,world
docker exec vesper vesper layout --set theme=night
docker exec vesper vesper undo
```

On Kubernetes: `kubectl exec deploy/vesper -- vesper screens`.

| Command | What it does |
|---|---|
| `vesper screens` | Every screen, and those waiting to be added |
| `vesper see kitchen out.png` | A picture of a screen; `--page weather` for one page, `-` for standard output |
| `vesper add KQ7DXM --name Kitchen` | Adds the screen that shows this code |
| `vesper identify kitchen` | The screen's name on it, for ten seconds |
| `vesper message "TEXT"` | A message; `--screen`, `--title`, `--minutes` |
| `vesper messages`, `vesper end` | The messages up now; takes them down |
| `vesper layouts`, `vesper pages` | The layouts; the pages of one, or which to show (`now,weather:30`) |
| `vesper layout` | A layout as JSON; `--set theme=night` changes a field |
| `vesper history`, `vesper undo` | What changed and who did it; takes the last change back |
| `vesper key add "Desk agent"` | A key for an agent; `--read-only` for one that only looks |
| `vesper key list`, `vesper key remove 3` | The keys; removes one |
| `vesper password` | A new password for the panel (`docker exec -it`) |
| `vesper tools`, `vesper call TOOL '{...}'` | The agent's tools, and one of them by hand |

`--json` answers as JSON, for a script. `vesper help` has all of it.

From another machine, give it the hub's address and a key:

```sh
docker run --rm -e VESPER_KEY=vsp_... \
  -e VESPER_HUB_URL=http://192.168.1.10:7900 \
  ghcr.io/ibrahimroshdy/vesper:latest screens
```

## Behind it

The MCP server is `POST /mcp` on the hub's own port, over Streamable HTTP, with protocol versions
2026-07-28, 2025-11-25, 2025-06-18 and 2025-03-26. Each tool is a call of the hub's own
[API](/docs/api/overview/) with the agent's key, so an agent can do nothing the API would not let it.
