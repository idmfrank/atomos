# Instance avatars

The [AtomOS logo](../assets/atomos.svg) identifies the project. An instance can look and sound like its own character. Use any original portrait, emblem or abstract design you have permission to use. The profile is display data. It cannot configure the worker, change a chat persona, grant access or execute instructions.

## Identity and persona

The card remains visual. It has no session key, connection status or authority. A personal logo can be used as the single PNG instead of a portrait. The [read adapter](instance-interaction.md) supports a separate optional display hint. It does not send the personality line, load this card as a prompt or add fields to version 1. Never use appearance to identify the source of a result.

## Workspace icons

The signed-in project conversation uses three separate local sources. The AtomOS logo remains in the sidebar. No profile or card is sent to a model.

| Identity | PNG source | Maximum file size |
| --- | --- | --- |
| Signed-in owner | The configured Linux account in AccountsService | 512 KiB |
| Instance activity and planning | `/usr/local/share/atomos/icons/instance.png` | 3 MiB |
| Codex and its labeled offline simulation | `/usr/local/share/atomos/icons/codex.png` | 512 KiB |

Use trusted square PNGs up to 2,048 pixels per side. Keep all icons out of Git, project files and release bundles. Install separate regular files owned by root, readable by the entry service, with one link and no group or other write access. Keep parent directories root-controlled. A missing or rejected image leaves a text fallback. The standalone card has separate limits.

After installation, check all three routes without a session for denial. Sign in and compare a saved owner message, local activity and an existing Codex result. No model call is needed. Check the labels when an icon is unavailable. Signing out clears in-memory images.

## Create a private card

1. Make an owner-only directory outside the repository, releases and task stores. Use a separate directory per instance.
2. Save a trusted square PNG as `avatar.png`. Keep the subject near the center for a circular crop. Remove sensitive metadata before use. The card embeds the original image bytes.
3. Copy [the fictional example](../assets/profile.example.json) into the directory as `profile.json` and edit the values.
4. From the checkout, run the [offline renderer](../scripts/render-avatar.py) with Python 3. Replace the placeholder with your private directory.

```bash
python3 -I scripts/render-avatar.py "<private-profile-directory>"
```

Open the resulting `profile.html` locally. It needs no service, scripts, fonts from the network or account. To change the card, move the old export aside, edit the inputs and run the command again. Existing exports remain separate copies. The renderer never overwrites them.

## Profile version 1

| Field | Required value |
| --- | --- |
| `version` | Integer `1` |
| `name` | Display name, up to 32 characters |
| `personality` | One line in the character’s voice or a short description, up to 160 characters |
| `alt` | Text description of the portrait, up to 200 characters |
| `accent` | Six-digit RGB color such as `#81C7FD` |
| `shape` | `square`, `rounded` or `circle`. Applies only to the displayed portrait. |

Use nonblank, printable text and exactly these fields. Keep the UTF-8 profile within 4096 bytes and the PNG within 8 MiB and 4096 pixels per side. The renderer checks the file header and dimensions. Use a valid PNG from a trusted source. No remote images or external resources are needed.

Treat the original files and the exported card as private. Review them before sharing. A display name is independent of an account, machine name, project scope or proof of identity.
