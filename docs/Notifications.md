# Notifications from Craft Agent and Claude Code

Lumora can briefly flash the whole case when an AI agent:

| Event | Default colour | When |
|---|---|---|
| **Agent finished** | 🟢 green | the agent finished its reply and is waiting for you |
| **Agent needs attention** | 🟠 amber | the agent asks for permission or a decision |

It is three soft pulses (~2.5 s) on top of the current effect, then everything returns to normal.

---

## Option 1. Automatic (recommended)

Works with **Craft Agent**, **Claude Code** in the terminal and **Claude Code in VS Code / JetBrains** — they all read `~/.claude/settings.json`.

1. Make sure Lumora is running (tray icon next to the clock).
2. Open Lumora → **Settings** → **Notifications** card.
3. Turn on **“Flash on notifications”**.
4. Turn on the **“Craft Agent / Claude Code”** switch.
5. **Restart** Craft Agent / Claude Code or just start a **new session** — hooks are read when a session starts.

Done. The **Test** buttons next to the colours show what each notification looks like.

> Before the first change Lumora keeps a copy of your file:
> `~/.claude/settings.json.lumora.bak`

To turn it off, switch the same toggle off: Lumora removes only its own entries and leaves everything else as is.

---

## Option 2. Manually

Open `C:\Users\<you>\.claude\settings.json` (create it if it does not exist) and add to the `"hooks"` section:

```json
{
  "hooks": {
    "Stop": [
      { "hooks": [ { "type": "command",
        "command": "curl -s -m 2 -H \"X-Lumora: 1\" http://127.0.0.1:47820/notify/done >/dev/null 2>&1; exit 0" } ] }
    ],
    "Notification": [
      { "hooks": [ { "type": "command",
        "command": "curl -s -m 2 -H \"X-Lumora: 1\" http://127.0.0.1:47820/notify/attention >/dev/null 2>&1; exit 0" } ] }
    ]
  }
}
```

If you already have other hooks, add these entries next to them without removing the existing ones.

---

## How to test

- In Lumora: **Settings → Notifications → Test**.
- Or in a terminal: `curl -H "X-Lumora: 1" http://127.0.0.1:47820/notify/done`

---

## For other apps and scripts

Any program on this PC can send a notification with a request carrying the `X-Lumora: 1` header:

```
http://127.0.0.1:47820/notify/done        — green ("done")
http://127.0.0.1:47820/notify/attention   — amber ("attention")
http://127.0.0.1:47820/notify/%23ff00ff   — any colour (#ff00ff → %23ff00ff)
```

```powershell
# PowerShell: flash when a long job finishes
.\build.ps1; Invoke-WebRequest http://127.0.0.1:47820/notify/done -Headers @{ 'X-Lumora' = '1' } -UseBasicParsing | Out-Null
```

```bash
# bash / Git Bash
make && curl -s -H "X-Lumora: 1" http://127.0.0.1:47820/notify/done
```

**Craft Agent automations.** You can flash when a session reaches a status (for example `done` or `needs-review`): create an automation on the `SessionStatusChange` event with a `webhook` action, method `GET`, URL `http://127.0.0.1:47820/notify/done` and header `X-Lumora: 1` (the `headers` field).

Requests are accepted only from this computer (`127.0.0.1`) and only with the `X-Lumora` header — so websites in your browser cannot poke your lighting.

---

## If nothing flashes

1. **Is Lumora running?** The icon should be in the tray.
2. **Are notifications on?** Settings → Notifications → “Flash on notifications”.
3. **New session?** Hooks are picked up only by new Craft Agent / Claude Code sessions.
4. **Test works but the agent does not?** Check that `~/.claude/settings.json` has `Stop` and `Notification` entries with `127.0.0.1:47820`.
5. **Old hooks without the header** are updated by Lumora automatically at start.
6. **curl.** It is built into Windows 10/11. Check with `curl --version`.
