## Working on this ThrustEditor project

This game has tools that know its scenes, scripts, rules and files. Use them by yourself, without being asked. They only read, answer in a moment and start no game.

1. **Before you change something**, look with the tools instead of reading scene files. `show` gives an outline of a scene, `show` with a name all values of one thing, `facts` with a name everything known about a thing or file.
2. **Before you delete, move or rename** a thing or a file, call `facts` with its name to see who needs it.
3. **After every change** of scenes, scripts, rules or assets, call `check`. Mend what it finds before you say that you are done. If you leave a finding, say so.
4. **For questions about the game** use `ask`: which gates cannot be reached, who uses a picture, why something is not so. `facts` without a name lists the words for questions.
5. **When you learn what must never happen** in this game, propose it as a rule in `checks/*.rules`, so that `check` finds it from then on: `wrong(X, 'nobody can get here') :- treasure(X), not can_reach(X).`

A *no* with a note about an unknown word is a misspelt question, not an answer. The tools know what is saved in files, not what scripts do while the game runs. A clean `check` does not prove that the game plays well.

The tools are the MCP server `thrust` in `.mcp.json`. Without MCP run the program named there: `--check .`, `--ask . "gate(X), not can_reach(X)"`, `--facts . "Red Door"`, `--show .`.

Where things are: `scenes/*.scene.json` scenes, `scripts/` scripts, `rules/*.rules` rules of the game, `checks/*.rules` rules about the project, `assets/` pictures, models and sounds.
