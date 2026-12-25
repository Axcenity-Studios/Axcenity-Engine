# Privacy

Axcenity Engine (the editor, the player that runs every game made with it, the dedicated server and the collaboration server) collects no analytics and sends nothing about you or your projects to Axcenity or anyone else. It goes online in these cases only:

| What | When | Where it goes | Turn it off |
|---|---|---|---|
| **Update check** | The editor, once a day by default | GitHub's release list for this repository (`api.github.com`), then the release's signed manifest | Settings > Updates > Check: **Never** |
| **Depot** (asset search and downloads) | When you search or press Get | The source you picked: ambientCG, Poly Haven or Openverse | Don't open the Depot |
| **Asset libraries and add-ons** | When you add a Git asset library or install an add-on (such as voices) | The library's Git host, or the add-on's download site (Hugging Face for voices) | Don't add or install them |
| **Axcenity account and cloud sync** | Only after you sign in (File > Axcenity Account) | axcenity.com | Sign out |
| **GitHub project repository** | Only after you connect a project to GitHub | GitHub | Disconnect the repository |
| **AI Assistant and AI connections** | Only after you add your own provider and key | The provider you chose, with what you ask it | Remove the provider |
| **Collaborate and multiplayer** | When you host or join | The other people's computers or the server you join | Don't host or join |
| **Crash reports** | Only test games set up by axcenity.com admins, and only after the player agrees in a dialog that shows the report | axcenity.com | Choose Don't send |

Nothing is sent in the background apart from the update check. A game made with Axcenity sends nothing unless its own scripts do (for example, its multiplayer), which is up to the game's developer.

The website, axcenity.com, has its own privacy policy for accounts there.

Questions: [SECURITY.md](SECURITY.md) for security reports, or open an issue.
