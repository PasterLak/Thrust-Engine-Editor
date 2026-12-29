## Working on this ThrustEditor project

This game has tools that know its scenes, scripts, rules and files. Use them by yourself, without being asked. They change nothing in the project and answer in a moment, only `try` plays the game.

1. **Before you change something**, look with the tools instead of reading scene files. `show` gives an outline of a scene, `show` with a name all values of one thing, `facts` with a name everything known about a thing or file.
2. **Before you delete, move or rename** a thing or a file, call `facts` with its name to see who needs it.
3. **After every change** of scenes, scripts, rules or assets, call `check`. Mend what it finds before you say that you are done. If you leave a finding, say so.
4. **For questions about the game** use `ask`: which gates cannot be reached, who uses a picture, why something is not so. `facts` without a name lists the words for questions.
5. **After changes of the play itself**, call `try`: it plays the game at random for 20 seconds, without a window, and tells errors and broken promises with the keys that lead there. Write promises where they help: `function hurt(power) needs power > 0`, `health = 10 in 0 to 100` in ThrustScript, `never open(D), not key_of(D).` in rules.
6. **When you learn what must never happen** in this game, propose it as a rule in `checks/*.rules`, so that `check` finds it from then on: `wrong(X, 'nobody can get here') :- treasure(X), not can_reach(X).`

A *no* with a note about an unknown word is a misspelt question, not an answer. The tools know what is saved in files, not what scripts do while the game runs. A clean `check` does not prove that the game plays well.

The tools are the MCP server `thrust` in `.mcp.json`. Without MCP run the program named there: `--check .`, `--ask . "gate(X), not can_reach(X)"`, `--facts . "Red Door"`, `--show .`, `--try .`.

Where things are: `scenes/*.scene.json` scenes, `scripts/` scripts, `rules/*.rules` rules of the game, `checks/*.rules` rules about the project, `assets/` pictures, models and sounds.
