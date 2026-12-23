---
description: Host a game on one player's computer with no dedicated server, let friends join by link, code or LAN, and put the game on Steam so they join from invites and their friends list.
icon: globe
samples: [part]
---

# Multiplayer: host on a player's computer

Most games don't need a server of their own. One player **hosts**: their copy of the game is the server and they play in it too. Everyone else **joins** them. Axcenity games work this way by default, so there's nothing to rent or run.

## Hosting and joining

A script, a block or the command line starts a game:

| | Host | Join |
|---|---|---|
| A script | `NetworkService:Host()` | `NetworkService:Join(text)` |
| Blocks (Multiplayer & Chat) | **host game on port** | **join game at** |
| The player | `axcenity-player --host <game>` | `axcenity-player --join <text> <game>` |

`text` is whatever the host shares: an address (`192.168.1.20:47800`), a join link (`axcenity://join/…`), a relay code (`K7Q-M2P`), or on Steam a lobby (`steam-lobby:…`). The host checks each player's game and version, the password if there is one and `Players.MaxPlayers`, and says why when it refuses. `NetworkService.ConnectionFailed` gives scripts that reason.

## Hosting from the game menu

The game menu every template has can host and join for you. In `MenuSettings.module.lua`, set `Multiplayer = true` (the **Arena** template already does). Players then get a **Multiplayer** button in the pause menu: they type a name, press **Host** (with a port and a password if they want), and the card shows the code, link and address to share. Friends type that into **Join**, or press **Find games** to list games on their network. The card says what went wrong if a join fails. It's all UI Instances and one LocalScript (`GameMenu.client.lua`), so restyle it in the UI Designer or replace it with your own.

## Showing players what to share

A built game has no console to read, so give the host a menu that shows how to join:

```lua
local network = game:GetService("NetworkService")
local function show()
    local info = network:GetJoinInfo()
    joinLabel.Text = info.Code or info.Link or info.Address or "Not hosting"
end
network.JoinInfoChanged:Connect(show)
show()
```

`GetJoinInfo()` has `Address` (for players on the same network), `PublicAddress` (when the router forwarded the game's port), `Code` (a relay's join code) and `Link` (the one to share). They arrive a moment after `Host`, so listen to `JoinInfoChanged`.

## Getting past routers

A player at home is behind a router, which doesn't let other people in unless it's asked to.

- **Same network** (a LAN party): join by `Address`. Nothing to set up.
- **The router forwards the port**: a hosted game asks the router to forward its port (UPnP, PCP or NAT-PMP) and shares its `PublicAddress` link. Many home routers do this; some can't.
- **A relay**: run `axcenity-relay` on any computer with a public address, and put it in **Settings > This project > Multiplayer and Steam > Relay**. Hosts get a short join code from it, and players join with the code, directly when possible, through the relay when not. Axcenity runs no public relay.
- **Steam** (below): Steam finds the way, so there's nothing to forward and no relay to run.

## Putting the game on Steam

When the game has a Steam App ID and the player has Steam open, hosting and joining go through Steam:

- Friends join from an **invite** or **Join Game** in their Steam friends list. If their game isn't running, Steam starts it and it joins.
- Nobody forwards a port, and Windows asks no firewall question: Steam connects players directly, or through Valve's relay network when it can't.
- Each player plays under their Steam name, and their `UserId` is their Steam account, checked by Steam, so saves kept per player follow the account.
- Without Steam running, the same game still hosts and joins by address, link or code.

### Set it up

1. **Get an App ID.** Your game's own from Steamworks, or **480** (Spacewar, Valve's test game) to try it out.
2. **Settings > This project > Multiplayer and Steam > Steam App ID**: type it. Turn on **Also host by address** if players without Steam should be able to join too.
3. **Download the Steamworks SDK** from partner.steamgames.com and set its folder in **Settings > External tools > Steamworks SDK**. It stays on your computer: Axcenity never puts Valve's files in a project or ships them itself.
4. **Build Game** copies Valve's Steam library from your SDK beside the game. The **Development** profile also writes `steam_appid.txt`, so you can start that build yourself outside Steam to test. A **Release** build doesn't: players start it from Steam, and one started some other way asks Steam to start it.
5. To play the project from the editor's player before building, set the environment variable `AXCENITY_STEAM_SDK` to the SDK's folder.

### Invite friends from the game

```lua
local network = game:GetService("NetworkService")
inviteButton.Visible = network.SteamRunning
inviteButton.Activated:Connect(function()
    network:InviteFriends()
end)
```

Or use the **invite Steam friends** block. While hosting on Steam, `GetJoinInfo().Link` is the game's lobby (`steam-lobby:…`).

### What goes wrong

| What you see | Why, and what to do |
|---|---|
| "playing without Steam: no steam_api…" in the log | The library isn't beside the game: set the SDK folder and build again, or copy it from the SDK's `redistributable_bin`. |
| "Steam isn't running (or isn't signed in)" | Start Steam and sign in, then the game. |
| "That Steam lobby is for "…", not "…"" | Someone else's game on App ID 480. Use your own App ID once you have one. |
| "Version mismatch" | The host and the player have different versions of the game. |

More: [Multiplayer and networking](../reference/networking.md) and [Publishing your game](publishing.md).
