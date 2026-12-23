---
description: The whole way from a new multiplayer project to friends playing it on your own server, testing with several players before you build, building the game and its dedicated server, and hosting the server.
icon: users
samples: [arena]
---

# Make a multiplayer game, start to finish

This page goes from the Arena sample to players joining your game on a server you run. Each step uses only the editor and the files Build Game makes. Read [Multiplayer: host on a player's computer](multiplayer.md) for games where one player hosts instead.

## 1. Start from the Arena sample

On the start screen, open **Learn ▸ Make a multiplayer game** and, under **Try it in a sample**, press **Open sample** beside **Arena**. It's red against blue for up to 8 players, with swords, a training dummy, a leaderboard, chat and respawns. Its pause menu already has the **Multiplayer** card, because `MenuSettings.module.lua` sets `Multiplayer = true`. Its `tests/` folder holds game tests for the rules and the menu.

Change the arena, the teams and the rules as you like. Code that decides what happens (damage, scores, who wins) goes in Scripts, which run on the server. Code that only shows things to one player goes in LocalScripts. See [Scripting and the API](scripting.md).

## 2. Test with several players

You don't need a second computer to see what other players see.

- **Several clients in Play.** In the ribbon's Game group, set **Clients** to 2 or more (up to 8) before you press Play. The first is the server with its own player, and each other client joins it. The view menu beside them switches between **Server** and each player. The player you're viewing gets the keyboard and mouse. **Network** adds latency, jitter and packet loss, so you can feel a slow connection. Output marks each client's lines with its player's name, such as "(Player2)".
- **Game tests.** Run the project's tests from the Tests panel, or with `axcenity-test <project folder>` from a terminal. Tests run offline, as Play does: hosting and joining fail with a reason, and finding LAN games finds none. Test the rules there, and test joining with the steps below.
- **Two copies of the built game.** After step 3, start one copy and press **Multiplayer ▸ Host**. Start a second copy on the same computer and type the address the first shows (`127.0.0.1:47800`) into **Join**, or press **Find games**.

## 3. Build the game and its server

Choose **File ▸ Build Game**. In the window:

1. Tick the systems players use under the players' builds: **Windows**, **Linux** and **macOS** (a macOS build needs a Mac).
2. Under **Dedicated server**, tick **Linux server** for a rented server or a game panel. Tick **Windows server** to host on a Windows computer.
3. Press **Build**.

The build folder then holds, for a game called Arena:

| Folder | What it is | Who gets it |
|---|---|---|
| `Arena/Windows/`, `Arena/Linux/`, `Arena/macOS/` | The game's program and its `data/game.axgame` | Players: zip the folder and share it |
| `Arena/Server/Linux/` | `axcenity-server`, the same `game/game.axgame`, `start.sh`, `README.txt`, licences and `hosting/` samples | Your server |
| `Arena/Arena-linux-server.zip` | That server folder as one zip, its files at the top | A game panel's file upload |
| `Arena/Build reports/` | What went in and how big it is | You |

The Release profile keeps the game small. It ships cooked textures without their sources, a model's built-in textures only once, and only the character skins and clothes your characters wear. The Arena's game file is about 63 MB. For a smaller one, set `max_texture_size` to 2048 in a build profile (see [Publishing your game](publishing.md#build-profiles)).

Building again with nothing changed takes seconds.

## 4. Host the server

Copy `Arena/Server/Linux/` (or unzip its zip) onto the computer that hosts the game, then run:

```sh
./start.sh
```

It prints `[READY]` once players can join, and stops cleanly on Ctrl+C. Players join on **UDP port 47800**. TCP on the same number hands out connect tokens, so open or forward **both**. To use another port, run `PORT=47900 ./start.sh`. Saves, the server's certificate and DatabaseService's file go in `data/` beside it.

`README.txt` in the folder says the same, with three ways to keep the server running:

- **A game panel** (Pterodactyl or Pelican): import `hosting/egg-axcenity-server.json` (Admin ▸ Eggs ▸ Import), make a server with it, upload `Arena-linux-server.zip` to its files and unzip it there. The egg already points at the game.
- **systemd**: `hosting/axcenity-server.service` runs the server as its own user, starts it again if it fails, and stops it cleanly.
- **Docker**: `hosting/Dockerfile` builds an image around the server, with the game mounted read-only.

A Linux server needs a C library (glibc) at least as new as the one it was built with. The README names the version. Servers from release downloads of the editor run on Ubuntu 22.04 or newer.

The server checks every player's moves, sends and clicks, and removes players who cheat ([Multiplayer and networking](../reference/networking.md)). If a player is removed, their game shows why in the chat ("Disconnected: …"), and the server's log names the rule.

## 5. Play together and ship

Friends start the game, open the pause menu and choose **Multiplayer ▸ Join**. They type your server's address and port, such as `203.0.113.7:47800`, and their name.

Before you share the game:

- Play it on the server with at least one friend on another computer, or open two copies yourself.
- Check the server's log for players removed by mistake.
- Ship the players' folders and keep the server folder for yourself.

To make sure only your builds play on your server, set `"sign": true` in a build profile. The build's log names your developer key: start the server with `--require-signed-by <key>`, and it serves only games you signed.
