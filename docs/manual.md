# Manual

How the editor is used, part by part. The overview is in the [README](../README.md).

## Projects

![Your projects](pictures/projects.jpg)

The first page shows your projects as cards: a picture of how each one looked last, its kind, the languages of its scripts and the day of the last change. A click opens a project. The buttons on a card show its folder or take it off the list; the files stay where they are, and opening the project by its path brings the card back.

**New project** asks for the kind first: 3D, 2D or VR. Then choose a small starting scene or an example game, and set on the right what is known already: name, folder, quality, window, whole screen, start in the headset. All of it can be changed later in the project settings.

- The picture of a card is taken from the view while you work, some seconds after opening and then every half a minute at most. It is `.thrust/cover.jpg` in the project.
- Folders that hold only code (`Cargo.toml` without `thrust.json`) are listed as `Code`.

## Keys

F1 shows all keys inside the editor.

| Key | Action |
| --- | --- |
| Ctrl+K | every command |
| F4 | the code, in the built-in editor |
| F5, Shift+F5, F10 | play or pause, stop, one step |
| Shift+F6 | play from the present view |
| F6 | look through the game camera |
| F7, F8, F9 | build, problems, files and library |
| F11 | full screen; while the game plays, only the game |
| Right button, W A S D, Space, C | fly |
| Middle button, with Shift, with Ctrl | go round the selection, move the view, closer or further |
| F, F2, Delete, Ctrl+D | show, rename, delete, duplicate. On a Mac the backspace key deletes too, and Cmd works as Ctrl |
| End | drop to the surface below |
| Shift or Ctrl + click | select several |
| Drag over the ground | select with a frame; Shift or Ctrl adds to the selection |
| Ctrl+C, Ctrl+V, Ctrl+A | copy, paste, select all |
| Right click | actions for the thing; on a field name, its usual value or a graph |
| Ctrl+S, Ctrl+G, Ctrl+, | save, snapping, editor settings |
| Ctrl+=, Ctrl+-, Ctrl+0 | a bigger or smaller interface, the usual size |
| Ctrl+Z, Ctrl+Y | undo, redo: changes of the scene, and in Files a new folder, renaming, moving, deleting; while typing, the text of the field |

On Windows the shortcuts follow the letters printed on the keys, so Ctrl+Z is the key with Z on a German keyboard too.

Ctrl while dragging snaps, or the other way round when snapping is on. The steps are in the editor settings. The ball of axes in the corner of the view looks along the axis you click.

### With fingers

On a touch screen the editor follows the fingers as soon as one touches it, and the mouse again as soon as it moves. Nothing has to be switched on.

| Fingers | Action |
| --- | --- |
| Tap, double tap | click, double click. Small buttons are found from beside them too |
| Hold and let go | right click: actions for the thing, the file or the field. A ring grows around the finger until it is long enough |
| Pull a list up or down | scroll; a quick pull glides on |
| Pull sideways, or hold and then pull | drag: change a number, carry a file, move a row, mark text |
| One finger in the scene | go round the selection. On a handle it moves, turns or stretches the thing; hold first to select with a frame |
| One finger in a flat scene | move the view |
| Two fingers | move the view, spread to come closer; the same in blocks, node graphs and pictures |

While a game plays, the first finger is the mouse of the game, and pulling it looks around. The mouse is not caught then, so the buttons of the editor stay in reach. The screen keyboard of the system has to be opened by hand.

### As in Blender

On from the start; the switch is in the editor settings. The letters work in the Russian layout too. While the right button is held, W A S D still fly.

| Key | Action |
| --- | --- |
| G, R, S | move, turn, scale the selection with the mouse |
| then X, Y, Z | along this axis; again: along its own axis; a third time: free |
| then Shift+X, Y, Z | in the plane without this axis |
| then a number | the exact amount: `G X 2.5`, `R Z 45`, `S 2` |
| then Shift, Ctrl | finer, snapped |
| click, Enter, Space | keep; right click or Esc takes it back |
| Alt+G, Alt+R, Alt+S | back to zero, scale to one |
| Shift+D | duplicate and move |
| X, Delete | delete: X asks first |
| Shift+A | add |
| A, Alt+A, Ctrl+I | select all, nothing, the others |
| B | frame, also when it starts on a thing |
| H, Shift+H, Alt+H | hide, hide all others, show all; this is the `Hidden` value and is saved |
| M, Shift+G | group, select alike |
| Ctrl+P, Alt+P | put into the last selected, take out |
| 1, 3, 7, 9 | front, right, top, the other side |
| 2, 4, 6, 8 | turn the view by 15° |
| 0, `.`, Home | game camera, show the selection, show everything |
| I, Alt+I | set, delete an animation key |
| N, F3, Space | properties, every command, play |

Ctrl+P with one thing or nothing selected still opens the commands. A turned thing inside a parent that is scaled unevenly gets skewed: group things instead of putting them into a stretched one.

### Arrange

The last button over the scene, or *Arrange…* in the right click menu: group and ungroup, the same X, Y or Z as the last selected, even spacing along an axis, random turn and size, select alike, select what is inside. Everything is one step to undo.

## Language, themes and size

![The light theme](pictures/themes.jpg)

The editor speaks English, German and Russian. The language is chosen in `Editor settings` (the gear at the top right, or Ctrl+,) or with the globe on the first screen.

The same page has eight themes: dark, graphite, midnight, ocean, coffee, light, paper and one with high contrast. Each goes with any of eight accent colors. The size of the interface goes from 75% to 250%, also with Ctrl+= and Ctrl+-. The button with the brush on the first screen takes the next theme. The choice counts for all projects and changes nothing in your games.

## Space on the disk

![How much the files of the editor take](pictures/space.jpg)

The end of `Editor settings` shows how much room the build files of exports, the prepared pictures and models and the work files of the compiler take. `Clean` asks once more and then removes them. All of them are made again when they are needed, so the next export or start takes longer. Projects, finished exports and downloaded tools stay. While a build uses the files, nothing is removed.

The files lie in `sdk` beside the program. If that folder cannot be written, they go to `.thrust/sdk` in your home folder.

## Animation

The *Animation* window moves things without code: doors, lifts, platforms, coins.

1. Select a thing and press `I`, or the plus in the window. It gets the part *Animation* with a key at 0. A body becomes *Carried*, so it pushes others and does not fall.
2. Drag the orange line to another time and move, turn or scale the thing. The key is set by itself.
3. The first button plays all animations in the scene without starting the game.

- Drag a diamond to change its time. Times snap to 0.05 s, with Ctrl to 0.01 s. The exact numbers of a key stand above the time line; they are counted from the place of the thing.
- *Once*, *Loop*, *Back and forth* and *Smooth* are set per thing, *Pace* in its properties.
- While the window is open, the scene shows the pose at the line. With the pen button off, or in another window, the thing stands at its own place, and moving it moves the whole animation. A copy also starts out this way.
- Every key says how to go to the next one: even, smooth, slow start, slow end, jump, spring or bounce. The button with the small graph stands beside the numbers of a key; *As set above* follows *Smooth*.
- Blocks: *start my animation*, *stop my animation*. Rust: a script that asks for `&mut Track` can call `start()` or set `playing`. C# has no access to it yet.

### Colors, light, weather and messages

![Animated light](pictures/glow.jpg)

- While the *Animation* window is open, a small diamond stands beside every number, color and switch in the properties. Click it to set a key; change the value at another time, and the next key is set by itself. A second click deletes the key. A filled diamond means a key at this time. This works for parts of your own scripts too.
- The world can move as well: select *World* and use the diamonds of the hour, the clouds or the rain. Such keys are kept by a thing with an animation, the one that was selected last.
- Each value gets its own row under the selected thing. Click the name of a row to add and delete keys only there.
- The button with the small graph shows how the value gets from this key to the next. It opens nine ready curves and a graph with two handles: drag them to draw your own, also above and below the ends.

![A curve drawn by hand](pictures/curve.jpg)

- The flag sends a message at the time of the line. Blocks hear it with *when I receive*, scripts with `radio.heard("ring")`.
- Switches change when the time passes their key, numbers and colors follow all the time and win over scripts that change the same value.

## Characters with own moves

A glTF model with a skeleton and animations plays them with the part `Moves of the model` (`Actor` in scripts).

- `Move` is played all the time, with `Repeat` off once. With `Move` empty, the thing chooses between standing, walking and running by its speed over the ground; a change fades over `Transition`. The fields offer the names found in the model.
- `Mix by speed` blends standing, walking and running for every speed between them, with the feet in step. Without it the moves switch at a certain speed.
- `Move: in the air` is shown while a body has no ground under it.
- `Move on top` plays over the others: a robot waves while it walks. `On top from joint` says where it begins; with the shoulder chosen, only that arm waves. Without a joint it covers the whole body.
- `Speed of the walk` and `Speed of the run` tell for which speed the moves were made. Feet then keep up with the ground.
- `Stays in its place` takes out the way that some files put into their moves.
- `Bones from a script` (`Bones`) lets a Rust script place the bones itself: `bones.list` holds, in the order of the joints of the skin, how far each has gone from its rest in the measures of the model. `Bone::of(matrix)` makes one from a matrix. The list covers the moves; joints beyond its end keep them.
- A selected character shows its move in the scene without starting the game.
- `Rules of moves` (`MoveRules`) say which move follows which, without a script. Each rule leads `From` one move `To` another: when an action is pressed, when a condition holds (`armed = yes`, `my.Body.grounded`, `my.Actor.speed > 3`), or `At its end`. What is filled in has to hold together, and a rule without any of it does nothing. `Any move` leads from everywhere, `Standing and walking` is what the speed chooses. The first rule that fits is taken. So `Draw` → `Aim` → `Shoot` → `Aim` needs a rule for each arrow.
- Rust: `actor.play("Walk")`, `actor.play_once("Wave")`, `actor.ended`. On top of others: `actor.play_over("Aim")`, `actor.play_over_once("Wave")`. Blocks: `play the move %`, `play the move % once`, `play the move % on top`, `is my move over?`. A connection can *Play a move on top* too. After a move played once, standing, walking and running go on by themselves.
- Pictures may lie beside the model or inside a `.glb`. Colors and light written in the materials of the model are used too, and so are roughness and metal when the model has no map for them. A file of `materials` with the same name as a material of the model takes its place. Light from a picture of its own is not shown.
- The example `Lantern Isle` has robots with `Idle`, `Walk`, `Run`, `Wave` and `Jump`, made by `tools/robot.py`.

## Landscape

`Create` → `Shapes` → `Landscape` adds ground of 96 × 96 m with grass and turns the first brush on. The brushes are shown whenever a landscape is selected.

![Landscape](pictures/meadow.jpg)

- Raise, lower, smooth, level to the height where the stroke begins. `Ctrl` turns raise into lower. `Radius` and `Strength` are numbers to drag.
- Five coats: grass, earth, sand, stone and snow. Their borders are uneven by themselves. Slopes steeper than `Stone on slopes from` become stone without painting.
- `Scatter models` puts models from `assets` on the ground, turned and sized at random, at least `Distance` apart. They become things below the landscape with a fixed body. `Clear models` removes them again. One stroke is one step of undo.
- `New hills` makes a new relief with a calm place in the middle.
- `Grass` is the number of blades on a square metre; grass grows only on the grass coat. 0 turns it off.
- People, loose things and walkers use the ground when the landscape has a body. Scripts ask `land.height(x, z)`, counted from the middle of the landscape.
- The brushes work while the game runs too, with the free camera (`F6`).

## Renderer

**Renderer** on the start screen chooses how the view of a new project is drawn. The button beside a project in the list changes it, and so does **Project settings > Renderer**.

| Renderer | What |
| --- | --- |
| OpenGL | Runs on every PC with OpenGL 3.3 |
| Vulkan, rays | Lamps throw shadows, light bounces between things. Needs a card with ray tracing, else the view stays with OpenGL |

- The view starts with the ordinary light and changes by itself when the rays are ready. The very first time takes about a minute, later about a second. The line at the bottom shows it.
- **Picture quality** sets how many pixels are traced, from half to all of them.
- Traced light needs the shader compiler of the engine: run `tools/setup-sdk.sh` in `ThrustEngine` once. When it or a fitting card is missing, the ordinary light stays and a message says why.
- Games for Windows are exported with the rays too. The export compiles the shaders into `data/light.pack`; the first time takes two to three minutes. Such a game shows a line that fills while it prepares the light at its first start. How long that takes depends on the materials: the shaders are made only for the traits, coats and sheens that the files in `materials` use. On a Core i7-12700K with an RTX 3060 Ti a game with plain materials needs about 9 seconds, the village with 22 traits about 40, all traits together a minute. Later starts take about a second.
- On a card without ray tracing, and in games for Linux and macOS, the ordinary light is used. A headset gets the traced light too when the game has it and the card can do it, see [below](#traced-light-in-a-headset). Bake it, and light bounces there too.
- **Upscaler** chooses DLSS, FSR or XeSS for an exported game with rays. **Picture quality** chooses its mode. The export puts the libraries of the maker with their licence beside the game: read it before you give the game to others. When the card does not fit, the game goes on without the upscaler.
- `<game>.exe --frames 1000` closes the game after that many frames and writes the renderer and the usual and slowest time of a frame to its output. With traced light it also writes the resolution, the time of each pass and the time of a frame without the wait for the graphics card, and how much of it the steps of the game and preparing the picture take. Add `--after 300` to leave the first 300 frames, in which things still load, out of the time.

### Baked light

![A room with baked light](pictures/baked.jpg)

Choose **World** and press **Bake light** (also in **Project** and with `Ctrl+K`). The sun, the sky and the lamps then light rooms by what comes through the window and what the walls throw back. It runs on every computer and costs the game little: a room takes a few seconds to bake and about a megabyte.

- Baked are things that stand still: without scripts, tracks and moving bodies, and not inside of a thing that has them. Moving things are lit by the baked light, but throw none back.
- The sun is baked for the whole day, so `Hour` can change in the game. Weather needs no new baking either.
- While it bakes the button and the line at the bottom show how far it is, and the scene can be used meanwhile. A click on the square beside the bar stops it, the old light stays.
- After moving walls or lamps press **Bake light again**. The bin beside it removes the baked light.
- The area is found by itself: around all still things, without grounds wider than 60 m. To choose it, add **Create > Baked light area** and set `Size`. `Cell` is the distance between the points of light: smaller is finer, takes longer and needs more memory; 0 chooses it.
- Glowing materials and shaders give no light, place a lamp for them.
- The light is kept beside its scene in `scenes/<name>.light` and goes into exported games. Traced light does not use it.
- A lamp shines at night. **Shines by day** in its properties lets it shine always.

When something that stands still has changed since the last baking, the button turns orange and says so. The note about it stays on this computer, in `.thrust`.

### Sky, effects and colors of the picture

![A sky out of a photograph, soft shadows, a mirror and wax](pictures/picture.jpg)

Choose **World**: the group **Picture** holds what concerns the whole picture. Everything is neutral in a new scene. Scripts, blocks and the timeline can change each number while the game runs, for example `set("Picture.exposure", 1.5)`.

| Field | What |
| --- | --- |
| Sky (HDRI) | An `.hdr` file in place of the painted sky. It lights the scene and is seen in reflections, and its brightest place becomes the sun that throws shadows. Import the file or drop it on the window, then click it, or drag it on the field. Clouds and `Hour` then change nothing you see in the sky |
| Sky turn, Sky light | Turns the sky and its sun in degrees; how strongly it shines |
| Exposure, Contrast, Saturation, Dark edges | 1 is neutral |
| Warmth, Tint | From -1 to 1, 0 is neutral |
| Occlusion | Ambient occlusion: darker corners and lines where things touch |
| Soft shadows | Shadows of the sun get wider with the distance from what throws them |
| Light shafts | Light of the sun in the air, with the shadows in it |
| Motion blur | For the camera and what moves. Only while the game runs, not while you edit |

- An effect at 0 costs nothing. On the test laptop at 1280 × 720 each of occlusion, soft shadows and shafts adds between a sixth and a half to the time of the graphics card, all together double it.
- **Project settings > Picture quality**: `Low` leaves out occlusion, soft shadows, shafts and motion blur; the sky and the colors stay. Higher levels take more steps.
- **Project settings > Reflections**: `Flat mirrors` draws one flat mirror per picture exactly. A mirror is a flat side of a material with a roughness up to 0.1, metal from 0.5 and no normal or shading map. `Everything around` also lets curved and rough things reflect what is near, at a lower size. `Low` has neither.
- **Subsurface light** in a material lets light through the edge of a shadow, as in skin, wax or leaves.
- Traced light has its own shadows, corners, shafts and mirrors. Of this group it uses the sky, the exposure and the motion blur.

### An even background and outlines

![A forest without a sky, the carrot in front has an outline](pictures/studio.jpg)

**World > Studio** takes the sky, the weather and the ground away. What stays is one color all around, one light and its shadows: for puzzles, toy worlds, or to show a single thing. Switch on `On`, choose the color and the light. It works in the ordinary light, not in the traced one.

| Field | What |
|---|---|
| Color all around, Light in the shadow | The background, and how bright things are where no light falls |
| Main light and its direction | The one light with shadows, and the direction to it |
| Lamps | How strongly the lamps of the scene shine |
| Haze above, its color, where it begins | High things fade into it |
| Middle of the pit, Glow of the pit | For materials with the trait `pit`: they turn dark, or bright, towards this place |
| Beam of light, radius | An upright beam. 0 is none. It has its own color, place and height |

Every number can change while the game runs: `set("Studio.back", vec(0, 0, 0))` turns day into night.

The part **Outline** draws a colored line around a thing, also around a model. Its width is in meters, whatever the size of the thing. Switch it off in the scene and let a script show it, for example for what the player looks at:

```
set("Lantern.Outline.on", true)
```

### More weather

The group **Weather** of **World** has more than clouds and rain. All values can change while the game runs.

| Field | What |
|---|---|
| Snow | Snow that lies on everything |
| Falling snow | Snow in the air. -1: as much as lies on the ground. 0: a clear winter day |
| Wet ground | Wet roads and puddles. -1: as much as it rains. Keep it above 0 after the rain and the ground dries slowly |
| Northern lights | 0 to 2, seen at night under few clouds |
| Autumn, Rainbow | 0 to 1. The rainbow stands across from the sun |
| Wind turn | Where the wind blows, in degrees. 0 is to the right (X) |

Northern lights, autumn and the rainbow show only with traced light.

### Air of its own

A cave, a hall without end or deep water has no sun and no sky. Switch on `On` in the group **Own air** of **World**, and the hour and the weather no longer light the scene. Instead there are a color and a density of the air, a color that fills the shadows, one far light with its own direction, and a fixed **Exposure**: the picture does not brighten by itself in the dark. `Haze in the light` shows beams of lamps in the air, only with traced light.

Scripts and the timeline can change all of it, so every part of a level can have air of its own: `mut air: ResMut<Air>` in Rust, `self:set("Air.density", 0.01)` in Lua. An exposure near 0 is a fade to black, in a headset too.

### Inside a house

`"rooms": true` in `thrust.json` prepares traced light for games that play indoors. Lamps then light the air, flames, glazed tiles, puddles and old walls as in a dark house, and the group **Indoors** of **World** sets the rest: light of the sky in the windows, the moon, one lamp with a visible beam (`Lamp with a beam` holds its name), dust, fog on the floor, hot air above a fire, film grain, dark corners and how eyes get used to the light. Ambient light, haze and exposure come from **Own air**.

Such a game has no weather, no ground, no sea and no shaders of its own in traced light. Ordinary light does not change.

### Graphics settings inside the game

The group **Graphics** of **World** says how finely the game is drawn. Untouched, it leaves everything as the project settings say. Scripts, blocks and the timeline can change every value while the game runs, so a game can have its own settings menu.

| Field | What |
| --- | --- |
| Quality | `As in the project`, or `Low` to `Ultra` as in **Project settings** |
| Resolution | The share of pixels, from 0.25 to 1. It is then kept as it is. 0 follows the project and its **Keep the speed** |
| Way of lighting | `Traced` is the finest. `Direct` lets the sun and the lamps light only what they reach straight, much faster; its shadows come from maps, or from rays with `Direct, traced shadows` |
| Frames in between | A made up picture between two drawn ones: smoother, but the game answers a little later. In an exported game, not with HDR |
| Upscaler, Ray reconstruction | Built in, DLSS, FSR or XeSS. An exported game has the libraries for it only when an **Upscaler** is chosen in the project settings |
| Light bounces, Remembered light, Shared bounces, Light resampling, Reflections, Light in the air, Fog, Contact shadows | What the rays are spent on |
| Smooth edges, Sharpening, Surface relief, Sharp slanted textures, Texture memory | How sharp the picture is |
| Light glare, Depth of field, Picture filter, HDR white | The look of the whole picture |
| Sharp at, m | With depth of field: what lies this far away is sharp. 0: what the middle of the picture shows |

- Quality and resolution work with both renderers. Everything else belongs to traced light.
- With OpenGL a change of the quality or the resolution loads the scene into the graphics card again, which stops the picture for a moment. Do it from a menu, not in every step.
- In Rust: `graphics: ResMut<Graphics>` and `graphics.quality = Grade::High`. In Lua: `self:set("Graphics.quality", "High")`.
- `GraphicsState` tells the game what became of it: `traced`, the `upscaling` in use, `offers` with the upscalers this computer has (`dlss`, `fsr`, `xess`) and `trouble` with the reason when something could not be turned on. In that case the old value stays in use. The view in the editor has no FSR or XeSS, and DLSS only in an editor built beside the files of DLSS, so try these in the exported game.
- `FrameRate` tells an exported game how fast it runs, twice a second: `shown` frames a second, the `worst` frame and the time of the graphics card (`card`) in ms, and `width` and `height` of the picture before upscaling. In a headset it tells the same, and `--pace` after the name of the program also writes it out with the time of each pass.
- `Monitor` lets a game change its window: `Monitor.mode` is `Full`, `Framed` (a window) or `Project` (as set in the project), and `Monitor.most_frames` limits the frames a second, 0 means no limit. It works in exported games, not in the view of the editor and not in a headset.
- `Graphics.buffer` shows one of the pictures the traced light is made of, 1 to 3, to look for faults. 0 is the finished picture.
- Saved games do not contain these values. Keep them with `remember` and `recall`.

### Films and cameras on screens

![A film on the left screen, the view of another camera on the right one](pictures/screen.jpg)

**Create → Screen for films and cameras** adds a flat screen. It shows a film or, when **Camera** is set, what that camera sees.

| Setting | What it does |
| --- | --- |
| File | A film from the project |
| Camera | A camera of the scene. Its live picture replaces the film |
| Width | Width in metres. The height follows from the film, a camera fills 16:9 |
| Detail | Rows of pixels in the picture of a camera, 36 to 1152 |
| Playing, Repeat, Time | Start and stop the film, also from a script, go on from the start, jump to a second |

- Drop an `.mp4`, `.mov`, `.mkv`, `.webm`, `.avi` or `.m4v` file on the window. The editor turns it into an AV1 film (`.ivf`, at most 1280 pixels wide) and puts its sound beside it. This needs [FFmpeg](https://ffmpeg.org) on your computer, the finished game does not. A film that is already `.ivf` is copied as it is.
- The front of a screen looks along the blue axis. A screen glows by itself and throws no light on other things.
- The picture and the sound are two parts, **Screen** and **Sound**. The blocks `play my film` and `stop my film`, the same calls in Lua and the deeds **Animate** and **Stop** of a connection move both together when their files have the same name.
- Up to 32 screens with about 8 million pixels together. With several cameras each picture of the game renews one of them, so they run slower. A camera costs time of the graphics card like a second, smaller view: 360 rows are enough for a monitor in a room.
- Pictures of cameras need the ordinary renderer: with traced light such a screen shows its film or stays dark, and a headset does not show cameras either.

### Scanned places

![A garden made of splats with an ordinary ball in it](pictures/scan.jpg)

A scan is a place or a thing made from photographs or a film with a training program for Gaussian splats, such as Brush, Postshot or Nerfstudio. Drop its `.ply` or `.splat` file on the window, then drag it from **Files** into the scene. It gets the part **Scan**.

| Field | What |
| --- | --- |
| File | A binary `.ply` as training programs write it, or a `.splat` |
| Opacity | From 0 to 1. At 0 it is not drawn |
| Brightness | A scan keeps the light of its photographs. Make it fit the scene with this |

- Scans mostly have their top downwards, so a new one is turned by 180° around X. Turn it back if it stands on its head.
- Things in front of a scan cover it and the other way round. A scan throws no shadows, takes no light and has no body: put invisible things with a **Body** where the player should stand or stop.
- Up to 16 scans with about 4 million spots together. Spots cost time of the graphics card: on the test laptop 100 000 add about 12 ms to a picture of 1280 × 720, a million about 76 ms. Cut away what is not needed in the training program.
- Traced light, rendered pictures and mirrors do not show scans yet. Compressed files (`.spz`, packed `.ply`) are not read.

### Large worlds

Grass, stones and leaves by the ten thousand are not things of the scene. They come from files that a tool or a script writes into `assets`.

| Part | File | What |
| --- | --- | --- |
| Scatter | `.scatter` | One model many times, each with its own place and its own movement in the wind. The model is loaded once. The whole scatter moves with its thing |
| Decals | `.json` | Materials laid over what stands still: dirt, leaves, signs on a road. `[{"transform": [12 numbers], "material": "moss", "opacity": 1.0}]`. The third column of the matrix points along the way it is laid on, for a floor that is up |
| Rooms behind windows | `.json`, `.bin` | The rooms behind materials with the trait **Window**, and their baked light |
| Light profile | `.ies` | How a real lamp spreads its light. Belongs to a **Lamp** |

A `.scatter` file is one line of JSON and then numbers (`f32`, little-endian): for every piece the twelve of its matrix, column after column with the place last, and then the numbers named in `fields`.

```
{"format":1,"model":"world/grass.glb","visibility":"Solid","motion":"Grass","fields":["strength"],"count":64000}
```

`motion` is `Still`, `Sway`, `Grass`, `Wilt`, `Shed`, `Bloom`, `Blanket`, `Litter`, `Float`, `Detail`, `Grove`, `Circle` or `Drift`, `visibility` is `Solid`, `Shadowless`, `RainOnly`, `Interior`, `Veil` or `Glass`, as in the engine.

- A scatter costs work only when its file, model, material or place changes. Moving a large one shows it in the new place a moment after you let go.
- Ordinary light shows heavy models of a scatter (1500 triangles and more) in two thinner versions farther away. The editor makes them when it loads the model. Traced light and rendered pictures always show the whole model.
- The view shows signs of things without a look only up to 60 m away, and those of scatters, decals and rooms only when they are chosen.
- Pieces of a scatter cannot be clicked, have no bodies and are left out of baked light. Choose the thing in the list.
- Decals stick to things that do not move. After a change they follow within a moment.
- Rooms, light profiles, height maps, the snow material and many traits show only in traced light and rendered pictures.

A material file has more fields for such worlds. In the properties of a material they are below the usual ones, and **Traits** is a list of switches.

| Field | What |
| --- | --- |
| Height map | Depth for the trait **Relief from the height map** |
| Cut out by the picture | Leaves out what is transparent in the texture |
| Hair and wool | For models made of thin strands. Light glides along each strand, which needs a texture place (U) that grows from its root to its tip. Shows only in traced light and rendered pictures |
| Clear coat, Sheen, Brushed metal | Lacquer over the color, the soft edge of velvet, the stretched shine of worked metal |
| Refraction | How much glass bends light. 1.33 is water, 1.5 is glass |
| Width of the soft edge | For **Soft edge to the ground**, as at the side of a road |
| `base`, `layers` in the file | Names of other materials: the ground that a road or a leaf blends into, and what lies behind a material with the trait **Ground** or **Tarmac** |
| Traits | What the material is: leaves, water, cloth, glass, a window. Light, rain, wind and snow treat it accordingly |

- A **Lamp** with a **Cone to the edge** above 0 shines forward (-Z) as a spot, 0 shines all round. The part **Picture in the lens** colors its beam, like the glass of a torch or a slide; it shows with traced light.
- When a model has a material with the name `bark` and there is a `materials/bark.json`, the model wears it as long as its **Look** names no material of its own.
- **World > Picture > Snow material** is the material that lies on everything when it snows.

### Rendered pictures

![A rendered picture](pictures/render.jpg)

**Project**, `Render a picture` makes a picture of the scene where every ray of light is followed. Work goes on meanwhile: the picture shows the scene as it was when the button was pressed, also in the middle of a running game.

| Setting | What it does |
| --- | --- |
| Look from | the camera of the game, or the view as you see it now |
| Size | up to 7680 on each side |
| Quality | `Draft` takes seconds, `Good` ends when little noise is left, `Best` follows up to 4096 rays a pixel |
| Linear light too | writes a `.hdr` beside the `.png` for work in other programs |

- Pictures are put into `renders` of the project and never overwrite an older one. `Enough` ends early and keeps what is there.
- The graphics driver prepares a new kind of scene once: about half a minute, and several minutes when the scene has shaders of its own. After that a picture starts in seconds.
- It needs a card with ray tracing and the shader compiler, as traced light does. Particles and 2D things are not in the picture.

## VR

![What both eyes see](pictures/headset-eyes.jpg)

**Project**, `Headset` has everything for VR. It works on Windows with every headset whose program speaks OpenXR: Meta Quest over Link or Air Link, SteamVR (Index, Vive and others), Windows Mixed Reality, Pico, Varjo.

| Setting | What it does |
| --- | --- |
| Starts in the headset | the exported game for Windows looks for a headset first; without one, or when the headset does not answer within ten seconds, it opens a window. With the program of Meta the monitor shows the picture of the headset in a window of the chosen size, and closing it ends the game; `"vr_window": false` in `thrust.json` leaves it out |
| Headset program | which of the installed programs is used from the editor, when there are several |
| Play in the headset | runs the scene as it is now, saved or not. A game that starts in the headset has this button beside Play as well. Scripts that you save reach the running game. The scene in the editor closes meanwhile and leaves the memory of the graphics card to the headset, then it comes back. The first start prepares the shaders, which takes a few minutes; the headset shows the game when they are ready |
| Look without a headset | runs two seconds at roughly the picture size, view and rate of a headset, saves what both eyes see into `renders` and compares the time of the graphics card with the time the headset gives it |

- `Create`, `Characters and cars`, `Hands for VR` adds two hands, and a camera if there is none. The part `Follows the headset` moves its thing with the head, the left or the right hand.
- The camera of the game is where the player stands and which way is ahead. The head moves freely around it. Holding the menu button for a moment makes the present place of the head the middle again. A short press belongs to the game: `Tracked.menu`.
- `Tracked` tells a script what the hand does: `seen`, `trigger`, `squeeze`, `stick`, `primary`, `secondary`. Write a number from 0 to 1 into `shake` and the controller vibrates once.
- Controllers also press the usual buttons, so an ordinary game can be played: left stick walks, right stick looks around, right trigger fires, left trigger aims, first button of the right hand jumps, second one uses.
- `Follows` also knows the aim of each hand, for pointing, and its palm, for a hand that is seen.
- `Create`, `Interface`, `Interface in the world` is a flat interface that stands in the scene. Text, sprites, buttons, bars, choices and text fields inside of it work as on the screen: with the mouse, with the middle of the screen while the mouse turns the view, and in a headset with a finger tip or by aiming and pulling the trigger. The panel is always 10 units high inside, `Width` says how wide, and the size of the thing says how large it stands in the room. `Tracked.beam` is the way to the panel a hand aims at, 0 without one; `Tracked.finger` tells that the hand is near enough to touch.
- Hands without controllers work too: a fist is the side button, thumb and index finger together are the trigger, thumb and middle finger push the stick up, and the left palm turned to the face with a pinch is the menu button. `Tracked.bare` tells that a hand is empty. A thing that follows `Left fingertip` or `Right fingertip` is at the tip of the index finger, with a controller at its front.
- **Grasp** on a tracked hand takes loose bodies: what lies at the hand, or what it points at. Letting go throws. `near` and `holds` are the numbers of the things, `away` is the way to the near one, `on` closes the hand without a button. With **Handheld** on a thing it knows the hand that holds it and its trigger; `Tool` lays it straight into the hand.
- **Fingers** bend a hand with the 26 joints of OpenXR by five values from 0 to 1. The thing needs an `Actor`. When the headset sees bare hands, the real fingers are shown and `seen` is true.
- Text and buttons fixed on the screen are not shown in a headset, put them on a panel. 2D scenes do not work there.
- **`Tilts`** of the part `Camera` leans the whole world with the thing the camera sits on, on the monitor and in the headset: for coasters, planes and ships. Without it the horizon always stays level, which is easier on the stomach.
- Things move between two steps of the game, so a ride looks smooth at 90 or 120 pictures a second. Exported games on a screen do the same.

### Traced light in a headset

A project whose light is traced uses Vulkan and traced light in the headset as well. Settings that work only for one eye (FSR, XeSS, ray reconstruction, HDR, path tracing and others) are left out by themselves. With DLSS as the **Upscaler** of the project both eyes use it, which keeps the picture much sharper in motion. An editor from a downloaded package has no DLSS and uses the built-in upscaler. When the time of a picture runs short, the resolution goes down before pictures are lost, and it comes back within seconds when the heavy place is behind. When pictures are late all the same, because other programs take their share of the card, the game leaves more of the time free until they are on time again. Light is worked out for every dot in the middle of the view and for a part of them near the edge of the lenses. If the card or the headset program cannot do it, the ordinary light takes over and a line says why.
- The times of `Look without a headset` are too long while other programs use the card.

![A menu that stands in the room](pictures/world-interface.jpg)

The starting scene `VR with a player` has hands that pick up and throw things, turning in steps with the right stick, and walking where you look.

## Shaders

A shader draws the surface of a material by a formula: lava, a shield, marble. `Create`, `Files`, `New shader` makes one from examples in `shaders/<name>.glsl` and opens it in the Code window. With a material open, the shader is put on it at once; else choose it in the material under **Shader**.

```glsl
uniform vec3 hot_color = vec3(6.0, 1.4, 0.2);
uniform float speed = 0.3;

void dressSurface(inout Dress dress) {
    float wave = 0.5 + 0.5 * sin(dress.place.y * 6.0 - dress.time * speed);
    dress.glow = hot_color * wave;
}
```

- Each `uniform` becomes a value in the properties of the material, with its own number for every material. There is room for eight numbers: `float`, `vec2`, `vec3`, `vec4`. A `vec3` with `color` in its name gets a color field.
- `Dress` holds what can be read: `place` in the world, `view`, `uv`, `time` in seconds, `away` in meters; and what can be changed: `normal`, `color`, `glow`, `roughness`, `metal`, `shade`. Color, roughness and metal come filled from the material and its textures.
- Besides the words of GLSL there are `fbm(vec2)` and `valueNoise(vec2)` for noise and `ramp(from, to, x)` for a soft step.
- A change shows in the scene in less than a second. A mistake is marked in its line, and the last version that worked stays on the screen while the light is ordinary.
- A moving shader moves in the editor while its thing is chosen, and for a while after a change. In the game it always moves.
- With traced light the view changes to the ordinary light while a shader is worked on. The rays come back when nothing has changed for a minute; the engine then compiles them again, which takes two to three minutes for a new version.
- Shaders work on things and characters in 3D, not on sprites, and go into exported games.

### Shader nodes

![A brick wall made of shader nodes](pictures/shader_nodes.jpg)

The first four examples of `New shader` are made of nodes. The nodes are kept in the last line of the same `.glsl` file, and the code above it is written by the editor, so the engine needs nothing new. A shader written by hand has the button `Make nodes` above its text: its values become nodes, and its code becomes one node whose results can go on into others.

- Every node shows its own result. The big preview shows the whole on a ball, a box or a floor: drag to turn it, scroll to come closer. `V` or Ctrl+Shift+click shows one node there.
- Nodes come from the list on the left, from `A` or a double click on an empty place, or by letting a wire go there: then only nodes that fit are offered, the best first. A node let go on a wire slips into it.
- Drag a number to change it, click to type, also `1/3`. Shift is faster, Alt is finer. The previews follow at once, the scene when you let go.
- A **Number**, **Vector** or **Color** with a name, `S`, becomes a value in the properties of the material. There is room for eight numbers.
- **Bumps** makes a relief out of any height. **Material** brings in the color, roughness and metal that the material and its pictures have.
- **Own formula** takes a line of GLSL with `a`, `b`, `c`, `d`, everything in `dress` and the named values: `vec3(sin(a.x * c), b.y, 0.0)`.
- `M` turns a node off and lets the value through, `H` folds it, `L` picks all that leads to it, `C` puts a frame around the picked nodes, `Q` arranges them, `F` shows all. Delete removes a node, Shift+Delete keeps the wire. Ctrl+C, X, V, D and Z work as everywhere. Ctrl with the right button cuts wires.
- `GLSL` shows the code. `Edit by hand` drops the nodes and leaves the code; undo brings them back.
- A mistake in a formula marks its node red and says what is wrong, and the last preview that worked stays.

## Speed

The line at the bottom begins with the pictures per second of the scene, `60 FPS`. A dash means that the scene stands still and nothing is drawn. The other numbers are the count of things, the time of a step, of a frame and of the graphics card, and the triangles.

**Project > Keep the speed** lowers the resolution of the scene when the graphics card needs more time than the chosen rate allows, 60 FPS at first, down to a half of each side. It rises again when there is time. The interface stays sharp. It works in the editor and in exported games, with ordinary light and with rays; with DLSS, FSR or XeSS their mode decides instead.

The window `Speed` shows where the time of the game goes while it runs.

![Speed](pictures/speed.jpg)

- One column is one step, its colors are the parts of the work: scripts, physics, people, finding ways and so on. The number in the corner is the height of the whole graph. Rare peaks are cut off at the top so that the rest stays readable; the list names the worst time.
- Point at a column to read its numbers. Click it, and the game goes back to that step: look at what was going on there.
- A step has 16.7 ms, the picture is made beside it. Rows marked `editor only` do not exist in an exported game.

## When… then…

![Things tied together without code](pictures/signals.jpg)

The part `When… then…` ties things together without code: the button is pressed, the door opens.

- Drag the round sign beside `With` onto a thing in the scene or in the list. Or choose two things and take **Edit > Connect: when… then…**; the one chosen last is acted upon. Arrows in the scene show the connections of the chosen thing.
- **When:** it is clicked, it is touched, the touch ends, the game begins, a message is sent, a key is pressed, again and again.
- **Then:** show, hide, remove, copy, play or stop its animation, play a sound, send a message, change a value, push, go to a scene, open or close a menu, save or load the game, let the player change a key, quit the game.
- `Close a menu` with `Itself` closes the menu that the button lies in. `Open or close a menu` switches it, or only opens it.
- Projects from before kept such actions in the part `Button` (`Quits`, `Goes to the scene`, `Opens`…). They are turned into connections when a scene, a prefab or a saved game is read, and saved that way.
- `Change a value` takes a line such as `Look.glow = 2`, `Look.glow + 0.5` or `coins + 1` for a variable of the game.
- `After, seconds` waits first, `Only once` never does it again. `Who` limits a touch to one name; `Whoever touches` acts on the thing that came.
- A 3D thing needs a `Body` to be clicked. While the mouse turns the view, the middle of the screen clicks.
- The names count: rename a thing and its connections need the new name. A connection that finds nothing says so in the `Terminal`.

## Who bumps into whom

`Group` in a `Body` is any word: `player`, `enemy`, `bullet`. `Passes through` lists the groups that this body does not touch; it is enough when one of the two says so. The arrows beside the fields show the groups that exist already.

## Controls

![The page with the keys of the game](pictures/controls.jpg)

**Project > Controls** lists what the player can do and with which keys, mouse buttons and gamepad buttons. Press + and then the key. Add actions of your own, such as `Dash`; each needs a name of its own:

| Language | |
| --- | --- |
| Rust | `controls.did("Dash")` when pressed, `controls.does("Dash")` while held |
| C# | `Controls.Pressed("Dash")`, `Controls.Held("Dash")` |
| Lua | `pressed("Dash")`, `holds("Dash")` |
| Blocks | the action stands in the list of keys |
| When… then… | `A key is pressed` |

What the mouse did in this step stands in `Controls.look`, in pixels, and `Controls.wheel`, in notches, up is above 0. The right stick of a gamepad counts as mouse movement there, gently near its middle, so a game that looks around with the mouse can be played with a gamepad too. How far the sticks are pushed stands in `Controls.stick` and `Controls.right_stick`, from -1 to 1. While a key for walking is held, the left stick does not walk. ThrustScript and Lua read them with `get("Controls.wheel")`, Rust as `controls.wheel`.

To let the player change a key, give a button the part `When… then…` with `Let the player change a key` and the action. After a click the next key counts; when another action had it, the two swap. `{Keys.Jump}` in a text shows the present key. The choice is kept with the saved games.

## Collision shapes

**Drawn as** of the **Look** chooses what is seen, **Collides as** of a **Collision shape** what other things bump into. A thing has one shape for collisions only: without that part it is the shape of the **Look**, with it the **Look** no longer counts. A thing with a **Look** and no **Body** is only seen: everything goes through it.

![A collision shape](pictures/collider.jpg)

- Add the part **Collision shape** to choose another shape than the one that is seen: a simple box for a detailed model, a lower step, a wide trigger around a small thing.
- A new shape is a box around the look. `Offset`, `Rotation` and `Size` are shares of the thing, so the shape grows with it. `Model` takes the shape of the look.
- The green lines show it in the scene. The pencil in the head of the card, or **Drag the collision shape** with `Ctrl+K`, shows points: drag a side to make it larger or smaller, or the middle to move it. `Ctrl` turns the steps on or off.
- `Mass, kg` of a **Body** replaces the weight that comes from `Density` and the size; 0 leaves it to them. `Drag of turning` below 0 is the same as `Drag`.
- `Buoyancy` lets a thing swim: it is the lift in water as a share of the weight. 0 sinks as if there were no water, 0.5 sinks slowly, 1 hovers, 2 swims half out of it. `Water level` of the **Gravity** of the world is the height of the surface.
- `Rests until touched` starts a thing asleep, so hundreds of small things on uneven ground neither slide nor cost time before somebody pushes them.
- Without a **Body** the shape stands still and stops others, also when nothing is seen there. With a **Body** it moves with it and can be a trigger.
- A scene begins only when the models that things can stand on or bump into are loaded, so nobody falls through a floor that is still coming. The game waits 20 seconds at most. A hidden model stops others too.
- **Shapes of several pieces.** Put things with a **Collision shape** and without a **Body** inside a thing whose body is `Free`: they become one solid body with it. A barrier is a board with two legs, a hammer a stick with a head. The weight spreads over all pieces by their size, so the thing tips over as it should, and a touch of any piece is a touch of the thing.
- A character controller, a landscape and tiles keep their own shapes. In 2D the shapes are a rectangle, a circle for `Ball` and a triangle for `Cone`.

## Joints

![A door, a ball on a rope, a weight on a spring and a chain](pictures/joints.jpg)

The part `Joint` ties a body to another body or to the world. It works in 3D, 2D, exported games, and when time is turned back.

| Kind | What it does |
| --- | --- |
| Hinge | turns around an axis: doors, wheels, levers. In 2D the axis always points at you |
| Rail | slides along an axis: lifts, drawers |
| Ball joint | turns every way around one point: chains, lamps |
| Weld | holds two things together, until it breaks |
| Spring | pulls back to its length. The same stiffness swings light and heavy things alike |
| Rope | lets go no further than its length, hangs loose when there is some left |

- `Create`, `Joints and physics` has a ready door, a ball on a rope, a weight on a spring, a chain and, in 3D, a rope that lies on things.
- **Edit > Join the chosen** joins several things. Choose the one that holds last.
- `Joined to` is the name of a thing with a `Body`; if several have this name, the nearest one counts. Empty means the world.
- Drag the green dots in the scene to move the points. They snap when the magnet is on; Ctrl turns that over.
- `Point here` is measured in the size of the thing: `-0.5 0 0` is its left side. `Point there` works the same way, or in metres from the thing's first place when it is joined to the world.
- `Has limits` keeps a hinge between two angles, a rail between two distances. `Motor` turns or moves it with a speed; with the speed 0 it is a brake. `Strength of motor` 0 means as much as needed.
- `Breaks at` tears the joint when `Load` gets higher, 0 means never. `Broken` can be read and set by scripts, as can every other value: `set("Joint.speed", 90)` in Lua, `joint.motor = true` in Rust, `joint.Motor = true` in C#.
- `Lies on things` of a rope, in 3D, makes it bend over beams and edges, push what it touches and hold any weight. Torn, it stays there in two parts. A new `Length` while the game runs winds it up or lets it out at 2 m/s: a crane, a winch. `Broken` switched on cuts it in the middle, switched off mends it. It takes part in the layers of the thing it belongs to.
- Such a rope starts hanging in a bow when it is longer than the way between its ends. Leave room for the bow: what begins inside the floor or a beam may stay caught there. Start with a tight rope and let it out with `Length` where there is no room.
- Ropes that lie on things pass through each other, and after turning the time back they hang anew between their ends.
- Hinges, rails, ball joints and welds switch off contacts between the two things they join.

## Things that break

![A ball has made a hole in a wall](pictures/breaking.jpg)

`Create`, `Joints and physics`, `Wall that breaks`, or the part `Breaks into pieces` (`Shatters` in scripts) on any thing with a **Body** in a 3D scene.

- `Breaks at a blow of` is weight times speed: 2 kg at 5 m/s are 10. Look at the weights of your things first, the usual density makes a cubic metre weigh 1 kg. What stands on the thing presses on it too, so leave some room for that. 0 leaves breaking to scripts.
- `Breaks this far around` lets a fixed wall keep what was not hit. Pieces that still stand break off at the next blow, and those without a way down to the ground fall. `Held: At its edges` is for windows in a frame. 0 breaks all of it at once, and so does a loose thing such as a crate.
- A heavy ball flies on through what it has broken, a light one does not.
- `Pieces`, 2 to 64, and `Cut number` choose the cut. `Pieces stay` takes loose pieces away after some seconds: many of them cost time.
- Scripts break it with `Shatters.broken`: `set("Shatters.broken", true)` in Lua, `shatters.broken = true` in Rust. With a large `Pieces fly apart` that is an explosion. They read the same value to play a sound or count points.
- The thing itself stays in the scene, hidden, together with what lies inside it. The pieces are things of their own called like it with a star, have the same material, and can be picked up, saved and turned back in time.
- It is meant for shapes without hollows: box, ball, cylinder, cone and models like them. A table or a vase gets wrong cuts inside. A model of several materials takes the first one. Pieces do not break again.

## Cars

`Create`, `Characters and cars`, `Car` puts a car into a 3D or 2D scene that can be driven at once, and a camera that follows it. The camera of the scene takes this over unless it already has a task of its own.

![A car jumps from a ramp](pictures/car.jpg)

- Keys: W and S drive and brake, A and D steer, Space is the hand brake. In 2D, A and D drive. A gamepad works as well. With `Moved by keys` off, scripts and blocks set `Gas`, `Wheel to the right` and `Hand brake`.
- `Car` belongs to the thing with the `Body`: `Power` is how fast it gains speed, `Size` the box it bumps with, unless the thing itself has a shape or model. `speed` can be read, in metres a second.
- `Wheel` belongs to a thing right inside the body. Draw it where it stands at rest. `Drives` and `Steers` make front, rear or four-wheel drive. The spring has firmness, a shock absorber and a way; less `Grip` lets it slide.
- Wheels work under any body, also without `Car`: that is a trailer. Hang it on with a joint.
- Keep the scale of the body at 1 and put the shell inside it as a thing of its own, or the wheels look squeezed while they turn.
- `slip` of a wheel tells scripts when it slides, for sounds and smoke.
- Turning the time back works for cars too.

### A camera that follows

`Follows a thing` works for any thing, mostly cameras. It keeps the distance it has at the start. `Turns where it goes` stays behind the thing, `Looks at it` aims at it, `Delay` makes it smooth. `Stays within` keeps it between two corners, so a 2D camera does not show what lies beyond the level.

## Finding the way

The part `Finds its way` (`Walker` in scripts) walks around walls, other walkers and loose things.

- `Walks to` is the name of a thing; it is followed when it moves. `Strolls around` walks to one place after another near the first one. `Stops at a distance of` leaves room before the goal.
- Ground and walls are all things with a body that is `Fixed`. The way is found again when they move, so a door can close.
- Together with `Moves of the model`, the character walks and runs by itself. With a loose body, it is pushed by its speed and can fall; with a `CharacterController` it also climbs stairs.
- Rust: `walker.go(place)`, `walker.walk_to("Door")`, `walker.stop()`, `walker.arrived`, `walker.lost`. Blocks: `walk around things to %`, `stop walking`, `have I arrived?`.
- In 2D scenes the same part goes around fixed bodies, tile maps and polygons in the plane.
- In 3D, walkers are 0.3 m wide to each side and 1.8 m high when the way is searched, whatever their own size is. Steps up to 0.35 m are climbed.

## Particles

`Create`, `Effects`: `Fire`, `Smoke` and `Fountain` are three sets of values of the part `Particles` (`Effect` in scripts). They fly up along the green axis of the thing; its scale makes all of it larger.

- A selected effect, or the group around it, plays in the scene without starting the game.
- `How many a second` keeps them coming, `Sparks in a burst` at `Time of the burst` throws them once. In a script `effect.flash(200, time)`, as a block `burst into % sparks`.
- `Slowest` and `Fastest, share of the speed` and `Shortest life` say how much single particles differ. `Fades out in this share of life` is the end of a particle, `Streak grows with speed` and `Chips turn with` are for streaks and chips.
- `Opacity` 0 with `Glow` gives light, such as fire. A higher opacity covers what is behind, such as smoke.
- `On the ground` lets them fall through, vanish, stay or bounce. At most 32 different looks fly at the same time.
- After going back in time the particles of `Effect` are filled in again as they would fly at that moment, at the very start there are none. Bursts thrown by scripts, trails and marks from later are gone and do not come back.
- While the game is paused, and while you drag the bar of time, cloth, particles, water and plants stand still too. Cloth keeps the shape it had last.
- 2D scenes have `Sparks` instead.

### Thick smoke and flames

`Create`, `Effects`: `Column of smoke` and `Campfire flames` are the part `Thick smoke and flames` (`Plume` in scripts). It is one body of smoke with volume, not many particles: light falls into it, the wind of the world bends it, and it is there at once when the game starts.

- `Reach` is its length along the green axis of the thing, `Radius` its width at the start, `Widens` how much wider it gets for each metre.
- `Flame instead of smoke` from 0 to 1 turns it into fire, `Glow` makes the flames brighter.
- In a script: `plume.density = 0.4`, `plume.playing = false`.
- It shows only with traced light. The nearest 64 are drawn. A game that must also look right with OpenGL uses particles.

### Flags, washing and curtains

- The part **Cloth** hangs the look of a thing by one edge and lets the wind move the rest. It shows with both kinds of light. In the editor it hangs still; it moves while the game plays.
- `Held corner` is where the held edge begins, `Held edge` goes along it, `Free side` goes away from it. All three are in the measures of the thing. A flag is held by an upright edge, washing by a level one.
- With a model the points of the model lie on the cloth, so a flag may have several materials. Without a model the cloth is a sheet with the material of the look.
- `Wind` is its speed in metres a second in the directions of the world, `Gusts` how uneven it is. A script may change both: `cloth.wind = Vec3::X * 8.0`.
- Beyond `Reach` from the camera the cloth stands still. Many cells cost time: 24 by 24 is enough for most things.
- `Hung by` chooses what keeps the cloth: an edge, two corners, or nothing, then it falls and lies on what is below. `Touches bodies` lets it lie on bodies and be pushed by them. Such a cloth does not turn with its thing. A script that sets `Cloth.renew` hangs it anew.
- The part **Pinch** takes the nearest points of such a cloth while `on` is true, within `reach`: a hand pulls a sheet off a table. `near` tells that there is cloth to take.
- Any other cloth does not bump into anything but its pole. When its thing is turned or resized it is hung anew.

### Footprints, splashes and ripples

These show only with traced light, footprints and pressed plants only in a scene with grass that moves in the wind, ripples only in a material with the trait `sea`.

- The part `Stirs water and grass` (`Stir` in scripts) sits on a thing that swims, wades or rolls. `Radius in water` makes ripples where it touches the sea, `Radius on the ground` presses grass down. 0 switches one of them off. The nearest 64 stir the water and the nearest 8 press the grass.
- Rust scripts leave marks through the resource `Marks`: `marks.stand(Some(feet))` parts the grass around a walker, `marks.tread(Print { place, heading, left, wet })` leaves one footprint, `marks.splash(Splash { place, drift, strength })` throws up water. The last 64 prints and 8 splashes are seen.

## Prefabs

A prefab is a scene of its own that other scenes use. *Save as a prefab* in the right click menu writes the selection to `prefabs`. The selection and every copy put into a scene stay tied to that file. Several selected things are grouped first.

- **One row in the list.** A copy shows only its top thing, however much is inside, so the main scene stays short. *Show what is inside* in the right click menu lays the inner things open in this scene.
- **Open it alone.** A double click on the copy in the list, or on the card in Files, opens the prefab like a scene, without the rest of the game, in even light before a dark grey background, whatever the world of the game looks like. In 2D and with traced light the world of the game stays. The arrow at the top leads back. Saving renews all copies in all scenes.
- **Prefabs inside prefabs.** A house may hold a room, a room a chair. Each keeps its own file and its own tie. A prefab cannot hold itself.
- A scene file stores of a copy only its prefab, its place and what differs.

The line under the name in the properties shows the prefab and how many values differ. Its buttons, also in the right click menu:

| Button | What it does |
| --- | --- |
| Save the changes to the prefab | writes this copy into the file and renews all other copies, in the other scenes too |
| Take back the changes | makes this copy like the file |
| Select all copies | in this scene |
| Untie from the prefab | an ordinary thing again (right click menu) |

- A copy keeps its own place, turn and name, and every value changed only in it.
- Undo takes back the open scene, not the prefab file and not the other scenes.
- Copies made before this version are not tied.

## Export

![The export window](pictures/export.jpg)

**Export** in the top bar opens the export window: choose the system, set what the program needs, press **Export**. The program lands in `dist/<system>` of the project, or in the folder chosen under **Save the game to**: there each game gets a folder with its name. Only this PC remembers the choice, it stays out of the project's shared files. The finished game takes the place of the old one only when all of it is ready, so close the old game first. A card says whether the kit for its system is ready or how much the first export downloads. That happens once for all projects; delete `sdk/export/<system>` to free the space.

The program holds no folder names of the PC that built it, and so no name of its user.

Windows also exports for Linux, and Linux for Windows. A game with C# gets the .NET runtime of the other system in the version of the installed SDK.

- Players can change the rules and minds of an exported game without the editor, see [Mods](#mods).
- **Android** makes one file, `dist/android/<game>.apk`, for phones with Android 8 or newer and a 64-bit ARM processor. This PC needs the Android SDK with build tools, a platform and an NDK, a JDK, Python and Git. Games of blocks and `.thrust` scripts work; scripts in Rust, C# and Lua do not run there yet. Rays and headsets are left out, the picture finds its own resolution to stay smooth. `identity` and `version` of `export` in `thrust.json` name the package and its version. The file is signed with a key for tests; `ANDROID_KEY` and `ANDROID_KEY_PASSWORD` sign it with yours. On the phone the system asks to allow programs from this source.
- A game for Linux needs glibc 2.28 or newer (Debian 10, Ubuntu 20.04, Fedora 29) and an OpenGL driver.
- Windows files cannot carry the right to run. So an export from Windows for Linux also makes `dist/<game> linux.tar`: give this one to players.
- Settings in the same window: start on the whole screen, an icon for the program, a largest side for all pictures, leaving out files nobody uses, and **Models and textures**.
- **Models and textures** says how they lie beside the game:
  - `One small file`, the usual choice: the export prepares all models and pictures of `assets` and packs them into `data/assets.pack`. The files they were made from are left out, except pictures that scenes, prefabs or scripts name, sounds and skies. A village of 2.2 GB came down to 0.8 GB. The export takes a minute or two longer for so much.
  - `Prepared`: the finished files lie in `data/cache` beside the originals. The export is faster, but the game takes up to twice the room of its files.
  - `As they are`: the game prepares everything itself, so its first start is slow.
- Sounds go into the game as they are. Keep music as `.ogg`, `.mp3` or `.flac`: a tenth to a half of a `.wav`. Such files longer than ten seconds also stay small in memory, the game unpacks them while they play.
- The first two work for the system of this PC only; other exports prepare the files at their first start. The project itself is never changed.
- A line `warning:` with the name of a file in the output of the export means that this file could not be prepared.
- Files of `assets` that nothing uses stay out of the game. The export says how many and how large they are and lists them in `dist/left-out.txt`. A script that puts a path together keeps everything that fits its known part: `"rocks/" .. name` keeps the folder `rocks`. Licences and credits always stay. If a file is missing in the game, write its whole path in a script or switch **Leave out files nobody uses** off.
- **Picture of the program** is chosen as a file, PNG or JPG. A picture from another folder is copied into `assets`. Programs for Windows and Android packages carry it.
- A file counts as used when a scene, a material, a prefab or a script names its whole path in quotes. A path that a script puts together from pieces is not found: leave the switch off then.
- Without a window: `thrust-editor --export linux <folder of the project>`. `--check <folder of the project>` runs its [checks](#checks-rules-about-your-own-project) first.

### Mods

An exported game reads a folder `mods` beside its program. Rules and minds in it are plain text, so anyone can write them:

```
mods/more_recipes/rules/recipes.rules
mods/more_recipes/rules/snow.rules
```

- A file replaces the one of the game whose path it ends with, here `rules/recipes.rules`. Any other file is added. `data/rules` of the game shows what is there. Files may also lie in `mods` itself.
- The place is up to you. In `thrust.json`, `"mods": "addons"` names another folder, `"mods": "recipes.rules"` a single file, and `"mods": ["addons", "C:/Shared/snow.rules"]` several of them. Paths start beside the program or are whole ones. Then `mods` is only read if the list names it.
- Players add files and folders when they start the game: `<game>.exe --mods D:/my_recipes --mods snow.rules`. What comes later wins.
- A file with a mistake is left out, the game starts all the same. `mods/log.txt` tells what was taken and what was wrong or missing, or `mods.txt` beside the program if there is no folder `mods`. The game hears the message `mods.error`.
- `"mods": false` switches all of this off, for example for a game with a high score table.

## Versions

![Saved versions of a project](pictures/versions.jpg)

The tab `Versions` keeps versions of the whole project with Git, which must be installed. `Edit`, then `Versions`.

- `Start keeping versions` once. Then write what you did and press `Save version`.
- The left list shows what changed since the last version. A click shows the change, a right click undoes the changes of one file.
- The arrow on a version goes back to it. What you have at that moment is saved as a version first, so nothing is lost. The scene reads itself again, and Ctrl+Z brings the old one back.
- The first button shows the branch, changes it or makes a new one.
- `Connect a server` takes the address of an empty repository, for example on GitHub. Then two arrows fetch and send, with the number of versions that wait. If both sides changed the same place, nothing is changed and the message of Git is shown. The editor never asks for a password: sign in once with Git or use a key.
- `Cargo.toml` of a new project is not kept in versions, because it holds a path of this PC. The editor writes it again when the project is opened.

## When something goes wrong

- **A file changed outside.** If the scene has no unsaved changes, it is read again. If both changed, the editor writes nothing and asks: keep both, take the one from the disk, or keep yours. An open prefab is treated the same way. When `thrust.json` was changed by hand and has a mistake, the editor does not write to it until it can be read again. It is the same for a script, a shader or a text in the code editor: a copy of yours is then named like `door_2.lua.txt`, so that the game does not run it.
- **Saving failed.** The editor tries again every few seconds. It does not close a project with unsaved changes without asking.
- **The editor or the PC stopped.** While something is unsaved, the editor writes it every few seconds to `.thrust/journal` in your user folder: the scene, its materials and the changed pages of code. When the project is opened again, the editor offers to bring this work back or to delete it. Ctrl+Z takes back what was brought back, in the code its own Ctrl+Z. Files that changed after the last such copy stay as they are; the copy then goes to `.thrust/journal/old`.
- **An exported game fell on the computer of a player.** It leaves a report in the folder `crashes` beside its saved games: on Windows `%APPDATA%/<game>/crashes`, on Linux `~/.local/share/<game>/crashes`. It holds the cause, the scene, the renderer, the last messages and, where the system allows it, the place in the program. The ten newest are kept, nothing is sent anywhere. The name of the user is left out. The version comes from `version` of `export` in `thrust.json`.
- **The game does not answer.** After six seconds without a sign of life the editor offers to start the game again. The scene is kept. `Start the game process again` is also in the list of commands.
- **A project from someone else.** Rust and C# scripts run with your rights. The editor asks before it builds a project it does not know. You can look around without running anything.
- **A build takes too long.** Right click on the status bar, then `Stop the build`. A newer change stops an older build by itself.

## Without a build

- Projects without scripts or with only blocks, ThrustScript and Lua scripts (up to 64 files) need no build: they run in the engine that comes with the editor. New parts, variables and fields appear while the game runs.
- Scripts of every kind may lie in folders below `scripts`, such as `scripts/life/gulls.rs`. Folders are only for order: a script is known by its file name alone, so two scripts in different folders need different names.
- What takes time is always shown: in the middle of the scene while there is no picture yet, on the left of the bottom line, and on the start page. The first project after an update of the editor takes some seconds longer, because the graphics card prepares its programs once.
- When the engine next to an editor built from sources has changed, projects of blocks, ThrustScript and Lua open with the engine built before, and the new one is built in the background. The bottom line shows it.
- Rust and C# scripts need Rust, and so do blocks, ThrustScript and Lua in the same project as them. On Windows the editor downloads it into `sdk/tools` for the first such project if the PC has none that works, and .NET for the first C# script. This needs the internet once and takes several minutes.
- The zip for Windows also brings a compiled player, so such a project is exported for Windows at once and without Rust. Its scripts lie readable in `data/scripts` of the game. An icon of your own, another system, and an editor built from its sources still need Rust for the export.
- If a download fails, open the project again. Delete `sdk/tools` to get the space back.

## Windows

Every window has a tab with its name.

- Drag the tab: onto a row of tabs, onto a square in the middle of another window (inside it or beside it), onto a square at the edge of the screen, or anywhere else to let it float.
- Drag the line between windows, or the edges and corners of a floating one, to resize. Every window keeps a useful width, and the title of a floating one always stays in reach.
- Click the shown tab to fold a window that lies above or below another to its strip, click again to open it. Double click fills the screen.
- The cross closes a window; the View menu opens it again and has the usual layout. The layout is kept between starts.
- History, Versions, Speed, Terminal and Search are not open at first. The View menu opens them.

Settings, copies in rows, graphs and the color picker move by their head too.

## The list of things

![The menu Create with a group open beside it](pictures/create_menu.jpg)

- The menu `Create` holds everything that can be added, in groups: `Shapes`, `Interface`, `Effects`, `Light and camera`, `Joints and physics`, `Characters and cars`, `Sound and film`, `Files`. A group opens beside the menu when the pointer rests on it or it is clicked; with the keys Right or Enter opens it, Left goes back, Escape closes all.
- Four or more neighbours of the same kind and name share one row: `Crate ×15`. A click selects them all, the arrow opens the row. The eye, a material, a color and dragging work on all of them.
- `#14` is the place of a thing in its row, also shown when it is picked in the scene.
- A text without a name shows its words, and the search finds it by them.
- Groups are folders; a closed one shows how many things it holds. Hidden things are grey.
- Lines show what belongs together. The branch of the selected thing is orange.
- A key on the right marks an animation, a ribbon marks a copy of a prefab.
- Search shows in which group a thing is. The cross or Escape clears it, and so does adding a thing.
- A thing picked in the scene is scrolled into view.
- A right click on a thing offers what can be done with it: rename, duplicate, hide, add something inside it, add a part or a script, make a prefab, delete.
- A right click on an empty place adds an empty thing, a box, a person, a lamp, a camera, or anything else from the groups of `Create`, pastes, picks all, and opens or closes all groups.

![The right click menu of a thing](pictures/hierarchy.jpg)

## Properties

![A hint beside a value](pictures/hint.jpg)

- Rest the pointer on a name or its field: a hint says what the value does, its unit, what is usual and what 0 or empty means. The rows of the settings have such hints too.
- For values of your own scripts the hint is the comment above the field, or behind it on the same line: `///` or `//` in Rust, C# and ThrustScript, `--` in Lua. Without a comment it says what kind of value it is and what it is at first.
- A click on the title of a part, or on its arrow, folds it. The editor remembers which kinds of parts are folded. The right click menu folds and unfolds all of them.
- Drag a part by its title to change the order; a line shows where it lands. The order belongs to the thing and is saved with the scene.
- Drag the title onto another thing, in the list or in the scene, to move the part there. With Ctrl it is copied. `Place` is always copied, since a thing needs it.
- The right click menu also copies a part, pastes it onto all chosen things and moves it up or down.

## Colors

![The color picker](pictures/colors.jpg)

A click on a color swatch opens the picker: a square or a wheel, sliders for each channel, the old color beside the new one, harmonies, recent colors and a palette of your own. The dropper takes a color from anywhere in the window. The hex value can be typed and copied.

`Editor settings` choose how colors are written everywhere: 0–255 (as usual), 0–1, HSV or hex.

## Looking at the buffers

![Surface directions](pictures/buffers.jpg)

The eye in the tools of a 3D scene, or `View`, shows one part of the picture at once, without loading the scene again: light only, sun shadows, reflections, glow, color without light, normals, roughness, metal, shading, depth, position or texture coordinates. The name in the corner of the scene has a cross that brings the usual picture back. With traced light the buffers are drawn by the ordinary renderer; the rays wait and come back with the usual picture. Games are not changed by it.

## Pointing at things

![A field that points at a thing](pictures/references.jpg)

Some fields mean a thing of the scene: what a joint holds, whom a camera follows, what a button opens, and your own fields.

- A click on the field shows the list of things. The pin picks the next thing you click in the scene or in the list. The target selects the thing. Dragging a thing from the list onto the field works too.
- In Rust such a field has the type `Option<Entity>`, in C# `Entity`. The script gets the thing itself, ready for `query.get`.
- Text fields of blocks and Lua scripts take a thing by a drop or a right click on the name of the field; all blocks and functions that ask for a name understand it. A thing can also be dropped into a hole of a block.
- In the files this is `Name#12`: the number decides, the name is for reading. A plain name still means everything called so.
- Renaming a thing renames it in the fields of the open scene, copies of a group point inside the copy, and prefabs keep what points inside them. A thing that is gone is shown in red.

## Terminal

![A shell in the folder of the project](pictures/shell.jpg)

The Terminal window (Ctrl+`) is a shell in the folder of the project. Plus opens another one. Ctrl+Shift+C and Ctrl+V copy and paste, the wheel looks back, Ctrl and a click on a file name opens the file in the editor. A click elsewhere gives the keys back to the editor. On Windows it is `cmd` line by line, without full-screen programs.

## Output

The Output window (F8) shows what scripts print and what goes wrong, and also every line of a build and problems that belong to no file. A click copies a line.

## Drag and drop

| What | Where |
| --- | --- |
| Model, prefab, library item | the scene, the list (as a child of the thing under it) |
| Material, texture, sound, part | a thing in the scene or in the list, the properties, a fitting field |
| Texture | a material card, the folder Materials (makes a material) |
| Thing in the list | a field that means a thing, a hole of a block, another thing, between two things, the scene (moves it there), Files (makes a prefab), the folder `materials` |
| Color swatch | another color field, a thing |
| Title of a part | another place in the properties, another thing (moves it, Ctrl copies it) |
| Files from Explorer (Windows) | the scene, a thing, a field, a window: glTF, OBJ, PNG, JPEG, WAV, OGG, MP3, FLAC, Tiled maps, scripts are copied into the project. A folder comes with all its pictures, sounds and models |
| Any of these with a name | the code, which gets the name as text |

## Files and right click

The Files window shows the folders of the project as they are on the disk. A new project begins with `assets`, `materials`, `prefabs`, `scenes`, `scripts` and others, but none of them is fixed: rename them, move them into each other, delete them, or make folders of your own beside them. Cards and folders are dragged from one folder to the other. The path above the cards leads back up. Searching looks through all of it, also by the name of a folder. Files that the editor does not know open in their own program.

- A new scene, material, script, shader, folder or file is offered with the next free name, `Scene 1`, `Scene 2`. Press Enter to take it or type another one.
- The buttons on the right show only prefabs, models, pictures or sounds, out of all folders.
- Sort by name, kind, date or size; the arrow turns the order around. `Wall 2` comes before `Wall 10`.
- Every language has a sign of its own, here and on the tabs of the code: a gear with R for Rust, C# in letters, a rocket for ThrustScript, a moon for Lua, blocks, `:-` for rules, a spark for minds, a half shaded ball for shaders.
- Names are shown with the ending of the file, such as `.thrust` or `.scene.json`. When there is little room the name comes first and the ending is cut. *Show file endings*, in the menu of the sorting and in the settings, hides them.

![Each language has its own sign](pictures/file_signs.jpg)

- Cards or a list with size and age. The slider changes the size of the cards, its middle is the usual size.
- Prefabs and models show a picture of what is inside. A script shows the sign of its language.
- The folders of a project carry a sign and a color of their own: pictures, materials, prefabs, scenes, code. A right click on a folder gives it another color. The color belongs to the project and follows the folder when it is renamed.

| Right click on | Offers |
| --- | --- |
| an empty place | new folder, file, scene, script, material, shader; bring back what was deleted; show in the file manager |
| a file, folder, scene, material, script | open or use, rename, duplicate, delete, copy the path, show in the file manager |
| a picture | also a new material from it, import settings |
| a model | also import settings: size and turn when it is added |
| the tab of a window | the same as its empty place, whole width, close, usual layout |

![Folders of a project, moved into one of its own](pictures/folders.jpg)

- A folder of your own may hold everything about one subject: `Forest` with its scene, scripts, pictures and materials. The game finds scripts, rules, minds, shaders and materials in any folder, by the name of the file.
- When `scripts` becomes `code/brains`, new scripts go there from then on. The project remembers it under `places` in `thrust.json`; scenes, prefabs and exported games follow.
- Only the name of a folder the editor itself uses cannot be taken at the top of a project: `cache`, `code`, `dist`, `renders`, `saves`, `target` and the like. Checks and rules of the game do not change places, since both end with `.rules`.
- `New file` asks for a name with its ending. `notes.txt`, `data.json` or any other ending makes an empty file in the open folder. `door.lua`, `.thrust`, `.blocks`, `.rs` and `.cs` make a script, `.glsl` a shader, `.scene.json` a scene, each with a first content and opened at once.
- Drag a file or folder onto a folder, or onto the path above, to move it. A plus at the mouse shows that it will land there.
- Renaming and moving keep the game whole: all scenes, prefabs and materials get the new name, also those in the undo history. Buttons and connections that lead to a renamed scene follow it, and so do animations, bars, texts and connections that use a value of a renamed Lua or block script. Scripts, rules and minds follow as well: `Door.speed`, `"Door.speed"`, `door_speed(X, Y)`, `load_scene("cave")`, `make("coin")`, `"sounds/hop.wav"`. A text that only happens to be the same word stays as it is, and the editor names the scripts where one is left. Undo takes all of it back.
- It also works from the code: put the cursor on the name of a script, a scene, a prefab or a file and press `F2`.
- When a file cannot be read or written, for example a scene with marks of an unfinished merge, nothing is renamed or moved at all, and the message names the file. Ctrl+Z can then be tried again.
- Files that a glTF model needs stay together: move or rename the whole folder of the model.
- Deleted files go to `.thrust/bin` in the project. `Bring back` returns the last one until the editor is closed. Ctrl+Z takes back the last action with files, in turn with the changes of the scene.
- Files dropped from Explorer or Finder land in the folder that is open.

## Search in the project

![A word found in the scripts of a project](pictures/search.jpg)

`Ctrl+Shift+F` looks for a word in all scripts, blocks, shaders, scenes and prefabs, also in text that is not saved yet. A word chosen in the code editor is taken over.

- `Aa` tells large and small letters apart, `ab|` finds only whole words, `"…"` only whole texts in quotes, such as names of things.
- A click on a line opens the file there. In a scene it opens the scene and picks the thing, a prefab is shown in the file manager.
- **Replace** changes scripts, blocks and shaders written by hand. Scenes, prefabs and shaders made of nodes stay as they are. **Undo replacing** takes the last replacement back, except in files that changed since.
- When a thing gets a new name, scripts, blocks, rules and minds follow where the name surely means the thing: `touch("Fox")`, `get("Fox.Legs.speed")`, `near(fox, X)`. Undo brings both back. Nothing changes in the code while another thing of the game still has the old name, since the script speaks of all of them. If the old name is left somewhere else, the editor says how often. `Ctrl+Shift+F` then has both names filled in.

## Code

Scripts open beside the running game. A pause in typing saves the file, the game takes the new code without a restart, and problems show in their lines. With "save while working" off, Ctrl+S saves.

| Key | Action |
| --- | --- |
| Ctrl+F, F3, Shift+F3 | find, next, previous |
| Tab or Enter | take the offered word. Enter does it only when the word surely fits, or after an arrow key |
| Ctrl+L | everything that fits here |
| Right click | menu for the word under the pointer |
| Alt+F12 | the code of a function or a fact, in a small window over your own |
| F2 | rename the script, scene, prefab or file under the cursor everywhere |
| F12 or Ctrl+click, Shift+F12 | go to that code, and back |
| Ctrl+Q, Ctrl+D | comment, repeat the line |
| Tab, Shift+Tab | move lines in and out |
| Ctrl+W, Ctrl+Tab | close the file, next file |
| Escape | back to the scene |

**Words are found by any of their parts**, large and small letters are the same: `fact` finds `find_fact` and `nearest_fact`, `plso` and `sound_play` find `play_sound`, `destroy` finds `remove`, and a slip of the finger is forgiven. What you used last comes first.

**Texts in quotes know what they name.** Messages in `send` and `hear`, actions and keys in `pressed` and `when key`, scenes, prefabs, things, menus, sounds, pictures, and paths such as `Door.speed` are offered between the quotes. `if stage = "` offers what `stage` is compared with or set to anywhere in the project. This works in ThrustScript, Lua, C# and Rust.

![Messages offered in quotes](pictures/quotes.jpg)

Another program can be named in the editor settings.

### The code behind a name

![The rules behind a fact, shown over the script that asks for it](pictures/peek.jpg)

A right click on a name, then **Show the code**, opens a small window with the function, its comment and its file. A click in the window goes there, Escape closes it. It works in ThrustScript, Lua, C#, Rust, shaders, rules and minds.

- A fact of Datalog works from every language. On `lies` in `known(lies(me))` the window shows all rules that prove it. A fact without rules shows the places where scripts tell it with `know`.
- A deed in a mind shows the function that does it.
- For a command of the engine the editor says what values it takes. When a name comes from the scene, it says so.
- The same menu goes to the code, looks for the name in the whole project, cuts, copies, pastes, comments out and repeats lines.

### Words from other languages

![Who else uses the values of a script](pictures/bridges.jpg)

A game is written in several small languages, and a word can be born in one and used in another. The code window shows it in ThrustScript, Lua, minds and rules:

- A shared value is green in each of them, at its birth and wherever it is used.
- Pointing at a word from elsewhere shows where it comes from: *shared, begins in thief.thrust:10*, *value of Guard, guard.thrust:7*, *message, sent in thief.thrust:22*. This also works for paths in quotes such as `get("Player.Thief.steps")`, for `thing("Player").hidden`, and for facts that rules read from a script, such as `knight_house(X, H)`.
- **F12** and **Show the code** go there. On the birth itself they lead to those who use it.
- A quiet line behind a value, a function, a rule, a mind or a message names the others: *used by 3: guard.mind, board.thrust, dog.mind*, *heard by 2: ...*. A click opens the list, or goes there if there is only one place. Behind `shared coins` without a value it says where the value begins. The line is left out where the window is too narrow.

essages come from `send`, buttons, the timeline and *When... then...*. In C# and Rust the editor does not look for them, but a word in quotes there counts as an answer.

### Hints for Rust

![Hints](pictures/hints.jpg)

- After a dot the list shows only what the value really has, with its types. Behind an open bracket a line shows the values the function takes. Resting the pointer on a name tells what it is.
- F12 also opens the sources of the engine and of Rust. They are read only.
- The helper is `rust-analyzer`. The editor takes the one from `rustup`, else the one of a VS Code extension. If there is none, the bottom line of the code window offers to install it. It starts with the first Rust file you open and takes about 700 MB of memory; `Checked code hints for Rust` in the settings turns it off. Without it the editor offers words of the file and of the parts, as it does for C#.
- In projects that are only code, names made by macros of other libraries are not known.

## Blocks

A script can be put together from blocks, without typing code. New script, then a recipe marked `Blocks`.

- One program, three views: **Blocks** (stacks, as in Scratch), **Nodes** (the same program as a graph with wires) and **Code** (the same program in Lua, to read). A change in one is a change in all. A button in Code turns the script into a Lua file for good, see [Blocks into Lua and back](#blocks-into-lua-and-back).
- The shape tells what fits where. Blocks that do something have a tooth below and a notch above. Round blocks are values, pointed ones answer yes or no, and they go into holes of the same shape.
- Drag a block from the shelf, or click it to add it below the chosen one. While you drag, a pale copy shows where it will land, fitting holes light up, and a line beside the pointer says what happens on release.
- Every block, hole and kind of block has a hint: rest the pointer on it. `+` below a stack adds the next block, and an empty hollow says `blocks go here`.
- A right click on a block offers copy, duplicate, wrap into a loop or a condition, unwrap and delete. A right click on an empty place finds a block by name, pastes, or tidies up all stacks.
- Dragging a block takes all below it along; with Ctrl only the block itself. Dropping it on the shelf deletes it: the shelf turns into a bin while you drag.
- **My blocks** makes blocks of your own. `my block` gives the name and, behind `with`, the inputs with commas between them, such as `height, pause`. `do` then shows a named hole for each input, and inside your block the round block of the same group is the value that came in. New names for the block or its inputs reach every place that uses them. An input is a number, and a block has at most eight.
- A block can also be a file, written in Lua and used by every script of the project, see [Blocks as files](#blocks-as-files).
- In Nodes, drag from a pin: onto another chain to join it, onto an empty place to choose the next node.
- Nodes are moved by hand and keep their wires. Drag over an empty place to choose several, Shift adds more.
- A right click offers frames with a title and a color, folding, lining up in a row or a column, and arranging the whole graph.

![An own block with two inputs](pictures/own_block.jpg)

![A block script as nodes](pictures/nodes.jpg)

- In the German editor the blocks speak German too: their words, keys and choices. The file stays the same, so a script can be opened in any language. The search finds a block by its German and its English words. In the Russian editor the blocks are English.

![The same blocks in German](pictures/blocks_german.jpg)

- Round slots take values and value blocks of any kind: numbers, text and yes/no turn into each other, so a program always compiles.
- Every script is a part, given to things like any other. Its variables are fields in the properties. A variable with the globe is shared by all scripts of the game, in every language, and keeps its value in the next scene. Starting the same scene again resets it.
- **Keys and mouse.** `when key … is …` and the yes/no block `key … is …?` know every key, mouse button and gamepad button, `any key`, and the actions of the project. The second choice is the state: pressed, released, held down or not held. `when I am …` and `am I …?` do the same for the mouse on a thing: clicked, clicked with the right button, held down, released, pointed at. A stack that waits for `held down` starts again only after it has ended.
- **Turning.** `turn … degrees around x, y or z` turns at once, `in … seconds` smoothly, `keep turning` belongs into `forever`. `turn towards` goes the short way by at most some degrees, `look at` also looks up and down, `spin my body` gives a body a spin. In a 2D scene everything turns around z.
- **Conditions.** Besides `<`, `=` and `>` there are `≥`, `≤`, `≠`, `is between`, `and`, `or`, `not` and `either … or …, not both`.
- Things are called by name: `Coin` also means `Coin 2`, `Coin 3`.
- A variable can be a list: add, remove, replace, count, look for a thing in it.
- `every step of the game` runs its stack in each step, `seconds of one step` is how long it lasted.
- What blocks cannot say fits into the pink `Lua` blocks of **My blocks**: one that does something, three that give a number, a text or yes and no, and one for code that stands beside all stacks. They take code in one line.
- `My blocks`: `my block` starts a block of one's own, `do` runs it, with two numbers `a` and `b` if wanted. It may wait and may call itself; endless calls slow nothing else down.
- While the game plays, the block at which the selected thing waits is lit.
- Blocks run without a build, or are compiled to Rust when the project has Rust or C# scripts too. Both do the same. They rewind and reload while the game runs.

| Key | Action |
| --- | --- |
| Ctrl+Z, Ctrl+Y | undo, redo |
| Delete, Ctrl+D, Ctrl+C, Ctrl+V | on the chosen block |
| Wheel, right button | zoom, move the view |

### Blocks as files

A file `assets/blocks/name.block` is a new block with logic in Lua. It appears under **My blocks** of every block script, as a block and as a node. To use it in another project, copy the file into its `assets/blocks`.

![A block from a file on the shelf of nodes](pictures/block_file.jpg)

- `New block in Lua` stands at the top of **My blocks** and in the right click menu of Files. `New file` with a name such as `dash.block` does the same.
- An own block becomes a file with a right click on `my block`, `Save as a block file`. Its uses in this script then call the file. A block that uses variables or other own blocks of the script has to get them as inputs first; the editor names them.
- A right click on a block from a file has `Open the code of the block`.

```lua
local Block = block {
    words = "jump {times} times, {height} high",
    times = 3,
    height = 5,
}

function Block:run(times, height)
    for _ = 1, times do
        self:jump_up(height)
        wait(1)
    end
end
```

- `words` is what stands on the block. Every name in `{ }` is a hole, and the line with this name gives its first value and its kind: a number, a text, `true` or `false`, a list of texts to choose from such as `{ "left", "right" }`, or `thing("Player")`, `message("go")`, `picture()`, `sound()`, `scene()`.
- `self` is the thing whose script uses the block, with all commands of Lua scripts. `wait` works as everywhere.
- `gives = "number"`, `"text"` or `"flag"` makes a value block; `run` gives the value back with `return` and cannot wait.
- `group = "motion"` puts the block into another group of the shelf. `local` values and functions beside the block are its helpers and stay invisible to others.
- Other block files can be called by name: `self:block_dash(3)` runs `dash.block`.
- Saving the file changes the running game. A mistake is shown with its line, and until it is mended the game does not start. A new name for the file reaches all block scripts.
- A script with such a block runs as Lua, so the lit block of a running stack is not shown. When it is turned into a Lua script, the code of the block is written into it, and it turns back into the same block as long as the two are equal.

### Blocks into Lua and back

Blocks, nodes and Lua are three ways to write one script, and a script can change from one to the other at any time.

- From blocks or nodes: open **Code** and press `Turn into a Lua script`. From Lua: press `Turn into blocks` above the code. A right click on the script in Files offers the same.
- Lua is shown as blocks before anything happens. The line above tells how many pieces stay Lua code; they become pink `Lua` blocks and work as before.
- The script keeps its name, so the things that have it keep it, with their values. The old file goes into the bin: a right click on an empty place in Files brings it back, and the new one takes its place in the bin.
- Comments become notes, which the Nodes view shows, and notes become comments. Blank lines and the places of the blocks are laid out anew.
- A value whose name has large letters gets small ones, and one named like a command of `self` gets a `_`. The line above lists new names: values set in the scene and other scripts that use the old name have to be changed by hand.
- Only a script with `part { }` can become blocks, not a helper file. Rust and C# scripts stay what they are.

![A Lua script shown as blocks before it is turned](pictures/convert.jpg)

## Characters that walk

`CharacterController` moves anything through a scene: a person, a robot, a cat, a slime, in 3D and in 2D. It belongs on a thing with a `Body` and only knows about walls, stairs, slopes, ceilings and moving floors. Keys, speeds, jumps, animation and camera are in scripts of the project, so everything about them can be changed.

`Create`, `Characters and cars`, `Person` puts together a ready one: the controller, a simple figure in two pieces to replace with a model, a camera, and the script `scripts/player.lua`. If the project has a part `Player` already, the new person gets that one.

- A script sets the speed as for any body: `self:set_velocity(x, y, z)`, `self:push(x, y, z)`, `self:jump_up(5)`, `self:velocity()`, `self:grounded()`. Blocks, `Body.velocity` in Rust and C#, and `Walks by itself` work the same way. Gravity is added by the controller.
- `Height`, `Radius` and `Feet above its place` give the size; the `Scale` of the thing counts too. A sprite, whose place is in its middle, has its feet below: `-0.5`.
- `Steps up to` is the highest stair, and nothing taller is climbed, whatever the radius is, `Climbs slopes to` the steepest slope; on a steeper one it slips. `Keeps to the ground within` holds it on stairs and slopes when it goes down. `Gravity` is a share of the gravity of the scene: 0 floats.
- `Kicks loose things aside`: the character is never stopped by a loose body and does not climb it, but knocks it away with its bounce, like a foot kicks a ball.
- `Pushes with the force` moves loose things out of the way. Moving floors carry it, moving walls push it.
- What it met is there to read: `self:get("CharacterController.floor")` is the direction the ground faces, zero in the air, `wall` the same for a wall, `roof` tells that it hit its head, and `landed` is the speed of a landing, for example to take away health.

`CameraArm` holds a camera behind a thing and keeps it out of walls. `Length`, `Side gap` and `Looks above it by` place it, a script turns it with `Camera.Place.rotation`. A length of 0 looks through the eyes.

## Import settings

Right click on a picture or a model in Files, `Import settings`. They are kept in `thrust.json` under `imports` and follow the file when it is renamed or moved.

| Setting | What it does |
| --- | --- |
| Filter in 2D | as the scene, sharp or smooth |
| Largest side | 2D shows it at once; for 3D the picture becomes smaller in the exported game. The file in the project stays as it is |
| Smaller copies for far away | mipmaps, against flicker of large pictures that are shown small |
| Join with others in one sheet | on by itself for pictures up to 512 pixels. Sheets are 2048 pixels wide and are made while the game loads |
| Size and turn when added | for models; things already in scenes keep theirs |

The filters of 3D textures are set for the whole game by the picture quality in the project settings.

## 2D

A 2D scene opens where the camera of the game looks. Things that are `Fixed on screen` stand in the frame of that camera, as in the game, and can be moved there.

World properties, `2D`: `2D scene` turns the scene flat, with a background color and sharp pixels for pixel art.

- Parts: `Sprite` (figure or picture, sheets with frames), `Text`, `Tile map`. Layers decide what covers what; `Fixed on screen` keeps a thing on the camera. `Sprite` and `Text` fixed on screen also show over a 3D game.
- `Body` works for them in the plane. A tile map becomes one solid shape.
- What a tile does is chosen with a right click on it beside the brushes: solid, a slope up or down, open from below, or only a picture. Tiles in a diagonal row become one smooth slope.
- Platforms: `Open from below` of a `Body` lets a jump in from below and carries it from above, for tiles and for things. While `Falls through` of the jumping body is on, it drops through such platforms: set it from a script while a key is held.

  ![The menu of a tile](pictures/tile-kinds.jpg)

- Light: with `Daylight` below 1 in the world properties the scene gets dark and each `Lamp` lights its surroundings, up to 32 of the nearest. Things fixed on screen stay bright. `Shadows of lamps` beside it lets things with a body stop that light.
- The part `Polygon` is a flat shape with up to 256 corners; a `Body` on it is solid in the same shape. `Create`, `Shapes`, `Polygon` makes one.
  - Drag a corner in the scene to move it, or a small dot in the middle of a side to add one. `Alt` and a click delete a corner, three always stay. Corners keep to the grid when snapping is on; `Ctrl` turns that around while dragging.
  - Scripts reach the corners as `polygon.points`.

  ![A walker goes around a polygon that throws a shadow](pictures/polygon.jpg)

- `Endless background` on a sprite repeats it without an end across, up and down or both. It can follow the camera, which makes it look far away, and drift by itself like clouds.
- `Frame` of a sprite, in pixels of its picture, keeps the edges whole when it is stretched: for panels and buttons.
- `Sort by height` in the world properties puts what stands lower in front, for games seen from above.
- A picture dropped into the scene becomes a sprite of the right proportions.
- With a tile map chosen, pick a tile above the scene and paint. The map grows to all sides.
- The smart brush (the grid button beside the tiles) sets edges and corners by itself. The picture needs a block of 3 by 3 tiles: corners, edges and the middle. Choose the middle one, switch the brush on and paint; clearing mends the edges as well.
- More tools beside it: a rectangle (or hold `Shift`), and filling an area of the same tiles. `Alt` and a click take a tile from the scene. The smart brush works with both.
- Moving tiles such as water: put their pictures in a row in the sheet, click the first one with the right button and choose how many follow. `Speed` of the tile map is in pictures a second.
- A sheet can have up to 4096 tiles, the brushes scroll with the wheel.
- Layers: the panel below the tiles lists the tile maps that lie together. A click paints in another one, the eye hides it, the plus adds an empty one above with the same tiles. Hidden layers still stop bodies. `Opacity` makes a layer see-through.

  ![A map with layers](pictures/layers.jpg)

- Maps from [Tiled](https://www.mapeditor.org): drop a `.tmx` or `.tmj` file into a 2D scene. All layers, groups, objects, picture layers, animated, turned and mirrored tiles come along, and pictures are copied to `assets/tiles`.
  - Tiles with a collision shape in Tiled become solid, triangles become slopes. The property `solid` on a layer, a tile or an object does the same.
  - Rectangles become hidden things of the same size, points empty things, both with their names for scripts.
  - Not taken over: polygons and lines (only their place), templates, isometric and hexagonal maps, zstd packing, own properties. Dropping the file again adds a new copy.
- `Create`, `Interface`, `Button` makes a button, in 2D and over a 3D game. Its part `Button` can tell all scripts a message; what else a click does is set with `When… then…`, without code; scripts read `Press.clicked`, blocks use `when I am clicked`. In a 3D scene with a button the mouse stays free.
- `Create`, `Effects`, `Sparks` throws particles in 2D; the block `burst into % sparks` makes a flash of them.
- Right button moves the view, the wheel zooms. `Camera`, `Height in 2D` is how much the game shows.
- An own font: `assets/font.ttf`.

## Interface of a game

`Create`, `Interface` holds the pieces, for 2D scenes and over a 3D game. They need no code. In the game view (the camera button below the scene) a piece is picked with a click and dragged to its place, in steps of 0.1, with Ctrl 0.01. Adding a piece over a 3D scene switches to that view.

![All pieces at work in a running game](pictures/pieces.jpg)

![A number, notes, a window and a long list](pictures/new-pieces.jpg)

| Piece | What it does |
| --- | --- |
| Button | tells all scripts a message; with `When… then…` it goes to a scene, opens or closes a menu, saves, loads, ends the game |
| Bar | shows a number between `Least` and `Most`: health, loading. A slider may do without its `Round handle` |
| Slider | a bar that can be dragged, with `Step`. `Changes` ties it to the volume of the game, of music or of effects |
| Ring, Hearts | a bar with another `Shape`: a ring, a column, or separate pieces with any picture |
| Switch, Checkbox | on or off. `Variable` keeps the state |
| One of several | options of one `group`, only one of them is on. `Value of this option` goes into the variable |
| Choice, Dropdown list | one word of several: turned with arrows, or picked from a list that opens |
| Tabs | buttons above pages. `Opens the page` of a switch shows a thing only while the switch is on |
| Bag | cells with the part `Holds things` and items with `Can be dragged`. `Kind` and `Takes the kinds` say what fits where |
| List from data | a row for every item of `Of what`: a variable, a number, words with `;` between them, or a question to the rules such as `has(hero, What)`. The first thing inside is the pattern, `{item}` and `{number}` work in its texts, connections and conditions |
| Typed text, Notice, Help mark | words that appear letter by letter and wrap, a panel that slides in, a hint under the mouse |
| Text field | takes typed text. The arrow keys, Home, End and Delete move and erase inside of it. `Variable` keeps the text, `Tell everyone` is sent with Enter |
| Number | a text field with `Only a number`: takes digits, keeps to `Least number` and `Greatest number`, writes the variable after Enter or a click elsewhere |
| Notes | a text field with `Many lines`: Enter begins a new line, a click elsewhere ends the typing and tells everyone |
| Window | a panel the player drags to any place, with a cross that hides it |
| Long list | shows 4 of its rows, scrolls with the wheel, the keys, or pulled with a finger (`Pulled by finger`) |
| Pause menu | shade, title, continue, save, load, volume, leave. Escape opens and closes it, the game stands still meanwhile |

- What lies in the list below a thing with the part `Menu` is seen only while the menu is open. In the editor it shows while it, or something in it, is selected. While a menu is open, only its own pieces react.
- `Stops the game` in a `Menu` stops time, physics, rules, animations and scripts while it is open. With `Scripts go on meanwhile` the scripts still run in each step, for menus with behaviour of their own. Time stands for them: `delta` is 0, waits do not end, touches do not come. So move things by `delta`, and never divide by it. Messages sent meanwhile reach scripts, not rules.
- `Shows the variable` ties a bar to a number: `coins` for a shared variable, or `Player.Body.friction` for a value of a thing. A slider also writes it.
- `Align` of a text: a free text begins (`Left`), has its middle or ends (`Right`) at its place. In a list, on a button or docked it begins or ends at the edge of its box.
- Texts can hold values in braces: `{coins} coins`, `{Name.Text.words}`.
- `From the last to the first` in a `Menu` lets the keys go on at the other end of the list. A script chooses a button with `press.choose = true`; it is chosen as soon as it can be seen.
- With two pieces or more on the screen, arrows and W A S D choose one, Enter or Space presses it, left and right move a slider. A gamepad does the same with its stick and buttons.
- Blocks: `set my bar to %`, `my bar`, `my text`, `open menu %`, `close menu %`, `set the % of the game to % percent`, `end the game`. Scripts read `Bar.value`, `Bar.changed`, `Press.clicked`, `Field.done`.
- More parts for any piece: `Look of states` (colours, pictures and sounds under the mouse, pressed, on, not available), `Hint`, `Appearing`. `Not available` in a `Button` switches a piece off.
- Variables need no script. A name that nobody knows yet, such as `coins`, begins to exist with its first change by a switch, a choice, a slider or `Change a value`. Such values go along to the next scene.
- `When… then…` also knows: its value changes, the mouse comes over it or leaves it, something is put into it, a condition becomes true. `Only if` adds a condition: `coins >= 10 and door = open`, `not Lamp.Toggle.on`, `my.Bar.value < 0.2`, `can_open(me, red_door)`. Values in braces work in what it does: `best = {coins}`.
- Blocks reach every value of every thing: `value of %`, `is % on?`, `change % to %` with paths such as `Door.Place.position.y`, or `Bar.value` for the own part. Scripts do the same with `get`, `is_on` and `set`.
- On wide screens a piece keeps to its side together with everything inside it. On tall screens, such as a phone held upright, everything is measured by the width, so a menu that fits a square fits there too.
- `Is music` in a `Sound` puts it under the music volume, everything else is effects. Sounds are WAV, OGG Vorbis, MP3 or FLAC.

### Controls for fingers

The part `For fingers` turns any piece into a control for a touch screen. The game notices no difference: the control holds a key of the game, moves the stick or turns the view, so scripts need no change.

| Works as | What it does |
| --- | --- |
| A key | holds its `Key or action`, such as `Jump`, as long as a finger rests on it. `Cancel` opens the pause menu |
| A stick | gives `Controls.stick`. The first thing inside it is the knob and follows the finger. Pulled far out it also holds its `Key or action`, such as `Run` |
| The view | gives `Controls.look`. Make it as large as the screen and put it on the lowest layer, then every free place turns the view |

- Several fingers work at once. Each one keeps the control it began on.
- The controls are seen after the first touch and hide while a menu is open. `Also for the mouse` shows them on a PC too, then the mouse can try them.
- Give each one the part `Dock`, then it stays in its corner on wide and tall screens.
- Scripts read `Controls.fingers`: true while the player uses fingers. Use it to hide a list of keys.
- An exported game started with `--phone` shows them at once.
- `Screen of a phone` in the project settings holds the screen wide or upright from the first picture on. A script changes it at any time: `set("Phone.turned", "Portrait")`, also `"Landscape"` and `"Free"`. A `Choice` that shows the variable `Phone.turned` does it without a script. `Phone.here` is true on a phone.

### A game in several languages

The texts of a game stay in one language. A translation is a file `assets/languages/<language>.txt` with a line for each text:

```
Start game = Начать игру
{coins} coins = {coins} монета | {coins} монеты | {coins} монет
```

- **Translate the game** in the list of commands (Ctrl+K) asks for the short name of a language, such as `de`, `ru` or `pt-BR`, and writes every text of the scenes, prefabs, talks, blocks and scripts into its file. Used again, it only adds new texts; translations stay. A text without a translation is shown as it is.
- `|` separates the forms for numbers: two in English and German, three in Russian. The first line of a new file names them. The first value in braces chooses the form.
- A text put together by a script, such as `"3 coins"`, is found through the line `{coins} coins` as well.
- `\n` is a new line; `=`, `|` and `\` inside of a text get a `\` before them. Lines with `#` are notes.
- An exported game speaks the language of the player's computer if there is a file for it. The group **Language** of **World** holds `Language of the texts` (`en`) and `Language now`. The editor starts in the language of the texts; to try another one, write it into `Language now`.
- A menu changes the language at once with `set("Language.now", "de")`. The choice stays until the game ends: keep it with `remember_text("language", "de")` and set it again at the start. `Language.offers` lists the languages the game has.

### Sound made by a script

A Rust script can make sound itself, sample by sample: wind that follows the weather, an engine that follows the pedal. The resource `Stream` takes stereo frames, 48,000 a second.

- Call `stream.play(|| Vec2::splat(sample))` once in each step: it asks for the 800 frames of that step.
- Skip it while `clock.delta` is 0, then the sound pauses together with the game. It fades by itself when no frames come.
- The stream goes through the volume of effects and is heard about a tenth of a second later. Keep filters and phases in a `static` of the script, not in the world.

### Music of a scene

**World**, `Music` plays a song below the sounds of a scene: WAV, OGG Vorbis, MP3 or FLAC. It is under the music volume.

- Up to three **layers** play in step with the song, for example drums and strings. Their volume is 0 at first; a script brings them in: `self:set("Soundtrack.level_2", 1)` in Lua, `change Soundtrack.level_2 to 1` in blocks. All files need the same sample rate and should be equally long.
- A script changes the song with `Soundtrack.song`. One song fades into the other in `Transition, seconds`. With `Change on the bar` the new one begins on the next bar of the present song; `Bar, seconds` tells how long a bar is (120 beats a minute, 4 beats a bar: 2). An empty song fades out.
- The next scene goes on with the music without a gap if it names the same files.
- Mark a `Sound` as `Is speech`, and the music steps back while it is heard, to `Volume under speech`.

### Sound around the head

**World**, `Sound around` lets sounds come from where they are: from the left or right, from behind, from above. It is off in every project until you switch it on, because it changes how a scene sounds. Headphones show it best.

- It works for sounds with a place and a `Reach` above 0. Music, sounds of the interface and sound made by scripts stay as they are. How loud a sound is at which distance does not change.
- **Walls are of** says what the walls are made of. Things with a body that does not fall, also doors that a script moves, dull what sounds behind them, and a closed room echoes. Stone echoes most, cloth hardly at all. `Nothing` leaves walls and echo out.
- All walls of a scene are of one material. A sound behind a wall comes through the wall, not around it through an open door.
- A file in stereo becomes one sound at its place.
- Scripts change it while the game runs: `self:set("Acoustics.walls", "Wood")` in Lua, `acoustics: ResMut<Acoustics>` in Rust. 2D scenes do not use it.

### Window title and loading picture

- `level.title = "..."` in a script writes the title of the game window. Empty, it stays the name of the game.
- While a 3D game starts, its window shows the name, a bar and what it is doing, until all models and pictures of the first scene are there (20 seconds at most). With traced light the first start also prepares shaders and takes longest. Other words are set with `loading` in `thrust.json`: `{ "device": "...", "shaders": "...", "scene": "...", "light": "...", "of": "of", "color": "#E8B05C", "first": "only on the first start" }`. `of` stands between the numbers, `color` is the bar.
- An exported game keeps the shapes of its models in memory only while it builds the picture. Two seconds after everything is there it lets them go and reads them again from `data/assets.pack` or `data/cache` when something needs them, such as a new thing from a script. In the editor they stay.
- An exported game uses one graphics interface. With traced light Vulkan draws the scene and also the texts, buttons and pictures on it; OpenGL is opened only when the card cannot trace rays. In a 2D scene of such a game the light of lamps changes in small steps instead of smoothly.
- On a graphics card without ray tracing the game uses ordinary light. `trouble` of the resource `GraphicsState` then says why, so a menu can show it.

### Photos

![A photo saved by a script: a lamp with a picture in its lens shines at night](pictures/photo.jpg)

A script takes pictures of the game with the resource `Photo`.

- `photo.shoot = true` saves the next picture as PNG, without the texts and buttons on the screen. `name` begins the file name. Lines like `Camera=x=1 y=2` in `notes` are written into the file.
- A game keeps them in `Pictures`, in a folder with its name. While you play in the editor they go to `.cache/photos` of the project. `saved` holds the last file, `taken` counts them, `trouble` says why one was not saved.
- `frozen` stops everything: time, physics, animations. Scripts still run, with `clock.delta` 0, so a script can fly the camera with a step of its own.
- `clean`, with traced light only: while the camera rests, the light is gathered path by path until the noise is gone. `samples` counts the paths of each point. A photo waits until there are `enough`, 128 by default. Use it together with `frozen`. The very first time on a computer the graphics driver prepares this light, and the game can stand still for half a minute.
- Photos are made of 3D scenes. While the screen shows HDR they cannot be saved.

### Films

A script records the game with the resource `Reel`. The program `ffmpeg` has to be installed.

- `reel.rolling = true` starts a film, `false` ends it. It is saved as `.mkv` with pictures and sound in the folder of the photos, without the texts and buttons on the screen. `name` begins the file name, another name begins another film.
- While it records, the game runs step by step and not in real time: nothing is lost, however slow the light is. The film plays at the right speed with `rate` pictures a second, 24 by default.
- `exposures` is the number of steps for each picture, 8 by default. The shutter is open for half of them, so fast things are blurred as in a camera. With fewer than 8 the blur of the renderer fills the gaps.
- `fine` keeps all colors for later work, with 10 bits. Not every player shows such a film.
- `start` sets the clock of the game to this second, once. So a film can begin at the same moment each time.
- `frames` counts the pictures, `saved` holds the last file, `taken` counts the films, `trouble` says why one was not saved.

### The interface editor

![A menu is built over the picture of the game](pictures/board.jpg)

`View`, then `Edit the interface`, or the button below the scene. You work on the real picture of the game. Adding a piece opens it by itself.

- Drag a piece from the shelf on the left to its place, or click it to put it in the middle. A picture file can be dropped on the screen as well.
- Click chooses, Shift adds, dragging over an empty place chooses all inside. Drag to move, pull a handle to resize. With Shift the shape stays.
- Pieces catch on the edges and the middle of the screen and on their neighbours, a line shows where. Ctrl turns this off for a moment, the magnet for good.
- Double click changes the words in place. Arrows move by 0.1, with Shift by 1.
- The buttons above line up one piece with the screen, or several with each other, bring to the front or the back, and hold a piece at the nearest edge.
- The first button changes the shape of the screen: 16 : 9, 4 : 3, 21 : 9 or a phone. So you see what a player with another screen sees.
- Right click on a piece or on an empty place for everything else.

### Rows, grids and edges

![A menu, a grid that scrolls and a counter in the corner](pictures/lists.jpg)

Pieces can place themselves, so an interface fits every screen.

- **Rows and grids** puts everything that lies inside the thing into a column, a row or a grid. The panel grows with its content unless `Panel fits the content` is off. While a list is chosen, new buttons and sliders go into it. Drag a piece in the game view, or a line in the list of things, to change the order.
- `Lines at once` shows a part of a long list. The mouse wheel turns it, arrows and a gamepad turn it at its end, scripts set `Rows.first`.
- Copies made by a script take their place in the list as well: put them inside it.
- **Sticks to the edge** keeps a piece at an edge, a corner or the middle of the screen. Drag it, and it takes the nearest edge. `Whole width` and `Whole height` stretch it.
- What is wider or higher than the screen shrinks, for example on a narrow window.
- **Look of the interface** on a menu or a panel gives everything inside it the same colors, letters and corners. Pictures keep their own.
- `Create`, `Interface` has a list of buttons, a grid that scrolls and a counter in the corner.

## Playing together

One player opens the game, the others join. Each computer moves what belongs to its player without delay, the host moves the rest, and everyone sees everything.

1. Give the hero the part `Seen by all players` (`Synced` in scripts) and choose `Whose: Each player's`. Everyone who joins gets a hero of their own. Put the camera inside the hero or let it follow the hero: copies of other players come without cameras.
2. Give the same part, with `Whose: The host's`, to everything that moves or changes for all: enemies, doors, coins, crates. What never changes needs nothing.
3. Open the game and join it with the part `Multiplayer` of the scene, from a script or a button:

```lua
function on_update(self)
    if pressed("H") then set("Multiplayer.host", true) end
    if pressed("J") then set("Multiplayer.join", "192.168.1.5") end
    say(get("Multiplayer.state") .. " " .. get("Multiplayer.count"))
end
```

| Value of `Multiplayer` | |
|---|---|
| `host` | Set it to `true` to open the game for others |
| `join` | Set it to an address, or to a line of `games`, to join |
| `leave` | Set it to `true` to go back to playing alone |
| `name` | The player's name, kept through all scenes |
| `search` | While `true`, `games` lists the games of the home network |
| `state` | `Alone`, `Hosting`, `Joining` or `Playing` |
| `me`, `count`, `names` | The number of this player, 1 is the host; how many play; their names |
| `invite` | The host's address in the home network, to show on the screen |
| `trouble` | Why it did not work: `full`, `version`, `closed`, `port: …`, `address: …` |
| `trip` | Seconds to the other side and back |

What goes over the network:

- Place, speed, size, colour, picture, text and moves of a synced thing go by themselves. Name everything else in `Also send`: `Health.left, Door.open`. These fields may be changed on any computer, so a bullet of one player can take health from an enemy of the host. The last change counts, two at the same moment are not added up.
- Scripts of a thing run only on the computer that moves it. `Synced.away` is `true` where another one does. Blocks, rules, ThrustScript, Lua, C# and `Me::each` of Rust follow this by themselves, own queries of Rust have to look at it.
- A synced thing that appears in the game, such as a bullet, appears for all, and one that is destroyed disappears for all.
- `Moved by who pushes it` is for crates and balls: the player who touches one moves it without delay until it rests.
- `Messages for all` and `Values shared by all` of the scene's `Playing together` name the messages and values that everyone gets.
- Only the host changes the scene, all others follow. Menus do not stop the game while others play.
- The hero of player 2 is called `Hero (2)` on the other computers.

**To try it alone**, press the button with a person beside `Play`, which is there when `World` has the part `Playing together`, or choose `Play for two` in the list of commands. Two windows open, the host and a guest who joins by itself, with the scene as it is now, saved or not. They talk only inside this computer, so the system does not ask about the network, and they use the ordinary light. The same button closes both, and so does closing one of them. An exported game understands `--host` and `--join 192.168.1.5`.

**In a home network** Windows asks the host once whether the game may use the network. **Over the internet** the host's router has to pass the UDP port (7777 at first) on to the computer, or all players use a program that joins computers into one network, such as Tailscale. There is no server that introduces players to each other.

All players need the same game: the same name of the project and the same scenes. Packets are encrypted, but whoever has the game can join, and a player with a changed program can cheat. Play with people you trust.

## Saved games

`Save` and `Load` in the pause menu work at once. Any button, touch or key can do it: `When… then…` with `Save the game` or `Load a saved game` and a name.

- A saved game holds everything: the scene, all things with all their parts, values of scripts, variables of blocks, weather and time. Loading brings the player to the right scene and closes the menus.
- Besides that, a game can remember single values between runs, such as a best score. They stay when a game is loaded. A text shows them in braces: `Best: {best}`.
- Blocks: `save the game as %`, `load the game %`, `is there a saved game %?`, `remember % as %`, `remembered %`.
- Text stays too: `remember_text("hero", "Ada")` and `recall_text("hero")`.
- Rust: the resource `Saves` with `save(name)`, `load(name)`, `has(name)`, `remember(name, words)`, `recall(name)`, `number(name)`.
- In the editor the files are in `.thrust/saves` of the project. An exported game keeps them in the folder of the user: `%APPDATA%/<game>/saves`, `~/.local/share/<game>/saves` or `~/Library/Application Support/<game>/saves`. It also keeps the volumes there.
- When a part gets new fields later, old saved games still load; the new fields get their usual values. A value that cannot be read is reported and left out. Do not keep `Entity` in a part that should survive.

Beside each file lies the one before it, with the ending `.old`. If a file is damaged, for example because the power failed, the game reads the older one by itself.

## C#

Needs the .NET SDK 8 or newer on the PC that builds. Players need nothing: the export takes a trimmed runtime along (about 35 MB). A game without `.cs` files contains none of this.

```csharp
using Thrust;

[Part]
public partial struct Hover
{
    public float Height = 0.5f;
}

public static class HoverScript
{
    [Run, Without<Camera>]
    public static void Float(in Clock clock, ref Place place, in Hover hover, Game game)
    {
        place.Position.Y += MathF.Sin(clock.Time) * hover.Height * clock.Delta;
    }
}
```

- `[Part]` belongs to a thing, `[Shared]` exists once. Fields: `float`, `int`, `uint`, `bool`, `string`, `Vector2`, `Vector3`, `Vector4`, `Quaternion`, `Entity` and enums.
- `[Run]` runs each step for every thing that has the parts it names: `ref` changes them, `in` reads them. Without parts it runs once.
- It can also take `Entity`, `Controls`, `Touches`, `All<Part>` (every such part, read only) and `Game` (`Spawn`, `Remove`, `Give`, `Take`, `Get`, `Log`, `Random`).
- `ref Everyone everyone` holds the variables shared by all scripts, those of blocks and Lua too: `everyone.lives -= 1`. With `in` they are only read.
- `game.Send("lit")` tells all scripts a message, `game.Heard("lit")` is true in the step in which one arrives.
- Parts and enums of your own cannot take a name of the engine, such as `Car` or `Side`.
- C# sees the simple parts of Rust scripts and Rust scripts see the C# ones: `crate::hover::Hover`.
- An exception stops the game in the editor and names its line. An exported game writes it down once for each script and goes on, the same is true for an `Err` of a Rust script.
- `game.Me(self)` has every command of ThrustScript, see [Commands in C# and Rust](#commands-in-c-and-rust).
- Code that several scripts use is an ordinary `static` method of a class: `Tools.Mix(1, 2)`.
- `game.Say`, `game.Tell`, `game.Ask` and `game.Talk` let things speak, see [Talks in C#](#talks-in-c).
- Keep the state in parts. A `static` field is not rewound, saved or carried into new code.
- In the editor C# runs without optimization, so an exception names its exact line; an exported game is optimized.

### Commands in C# and Rust

Every command of ThrustScript and Lua exists in C# and Rust too, also those for rules, minds and graphs. In C# ask the game for the thing, the names are the same with big letters:

```csharp
[Run]
public static void Guard(ref Guard guard, Entity self, Game game)
{
    var me = game.Me(self);
    if (me.IsDoing("flee")) me.WalkTo(me.NearestFact("safe(me, Place)"));
    if (me.WayCost("road", "me", "castle") > 5) me.Link("road_of_mine", "me", "castle", 2);
    if (me.Sees("Player", 6)) me.Say("Stop!", 1);
}
```

- A thing is named by its name or by its `Entity`: `me.Follow(robot, 2)`. `game.Me(robot).Hide()` gives a command to another thing, `me.Nearest("Robot")` and `me.All("Robot")` find them.
- Questions are answered at once. What moves or changes the thing happens after the method, once its `ref` values were written. Facts, graphs and minds change at once.
- `me` stands for the thing in facts and graphs: `me.Know("has_key(me, red_key)")`. `game.Know` and the other methods of `game` do not know `me`.
- `me.Get("Legs.speed")` reads a value of another script of this thing as text, `me.GetNumber("Legs.speed")` as a number, `me.Set("Legs.speed", 2)` changes it. `Door.Place.position.x` is a value of another thing, `coins` a shared one. `me.GetList` and `me.SetList` are for lists.
- Events are questions here: `me.Messages` has all messages of this step, `me.Copied` is true in the first step of a copy, `me.Touches("Player")`, `me.Pressed("space")`, `me.Clicked()`. For `start` keep a yes or no in the part.
- A deed of a mind is an `if`: `if (me.IsDoing("flee")) { ... me.DeedDone(); }`, `me.DeedWord(1)` is its first word.
- Waiting does not exist, a method runs to its end in each step. `me.Glide(left, x, y)` and `me.TurnSlowly(degrees, "y", left)` do one step of the way; call them in each step with what is left.

In Rust `Me::each` goes through all things with a part:

```rust
use thrust_play::blocks::Me;
use thrust_play::prelude::*;

pub fn update(world: &mut World) -> Result<()> {
    Me::each::<Guard>(world, |guard, me| {
        if me.is_doing("flee") {
            let place = me.nearest_fact("safe(me, Place)");
            me.walk_to(&place);
            guard.fled += 1.0;
        }
    })
}
```

`guard` holds the values of the part, everything else goes through `me`, at once. `Me::outside(world, entity)` and `me.other(entity)` give the commands for any thing, `Me::exactly(entity)` is a name for exactly this one. `me.copied`, `me.time`, `me.delta` and `me.flat` are values. Code that several scripts use is an ordinary `pub fn`: `crate::tools::mix(1.0, 2.0)`. Most commands are called as in ThrustScript; these are not:

| ThrustScript and Lua | Rust, after `me.` |
| --- | --- |
| `move` | `shift(x, y, z)` |
| `velocity` | `speed()` |
| `jump_up` | `jump(speed)` |
| `paint` | `color(red, green, blue)` |
| `show` | `hide(false)` |
| `set_picture` | `picture(file)` |
| `set_figure` | `figure(name)` |
| `set_frame` | `frame(number)` |
| `set_layer` | `layer(number)` |
| `set_sparks` | `sparks(rate)` |
| `play_sound` | `sound(file)` |
| `stop_sounds` | `quiet()` |
| `set_volume` | `volume(percent)` |
| `go_to_scene` | `scene(name)` |
| `load_scene` with values | `load_scene_with(name, json)`, read with `scene_value("door")` or `scene_data()` as JSON text |
| `distance_to` | `distance(name)` |
| `count_of` | `count(name)` |
| `mouse_at` | `mouse()` |
| `set_turn` | `set_rotation(degrees, me.axis("y"))` |
| `turn_all` | `rotate_to(x, y, z)` |
| `rotation_of` | `rotation(me.axis("y"))` |
| `turn_slowly` | `swing(seconds_left, me.axis("y"), speed)`, called in each step |
| `close_menu` | `open_menu(name, false)` |
| `deed_done` | `end_deed(true)` |
| `deed_failed` | `end_deed(false)` |
| `get` | `value_at(path)` as text, or `data_at(path)`; lists with `list_at(path)` and `put_list(path, &names)` |
| `set` | `put_value(path, words)` |
| `known` | `is_true(fact)` |
| `print` | `log(words)` |
| `hear` | `messages()`, the list of all of this step |

## ThrustScript

The language of this editor, made for people who have never programmed. Nothing has to be installed, saving the file changes the running game at once, and a mistake is told before the game runs. The file gives the part its name: `scripts/coin.thrust` makes the part `Coin`.

```
shared coins = 0
turn_speed = 90

every step {
    turn(turn_speed per second)
}

when touch("Player") {
    coins += 1
    say("Coins: {coins}")
    remove()
}
```

Three rules carry the whole language: a command always has brackets, `when` and `every` tell when something is done, and one `=` both sets and compares.

| | |
| --- | --- |
| Values of the thing | `speed = 5` at the top of the file. They are seen and changed in the properties: numbers, texts, `true`, `false`, `vec(1, 2, 3)`, lists |
| Values of the whole game | `shared coins = 0` in one file, `shared coins` in every other one that uses it. The file with the value owns it: only this script changes it, the others read. If all may change it, write `shared open coins = 0`. If a second file repeats the same value, the editor makes a remark, another value is a mistake; the game runs all the same. They are the shared variables of blocks and Lua |
| Own values | `private rage = 0`: not in the properties, and no other script reaches it |
| Values of an event | a name that is first set inside of an event belongs to it, also while the event waits |
| Texts | `"Coins: {coins}"`, a plain bracket is `\{` |
| Records | `item = { name: "Sword", price: 10 }`: several values under one name, `item.price += 5`. A list may hold them: `bag.add({ name: "Bread", price: 2 })`, `bag[1].price` |
| Lists | `bag = ["key", "map"]`, `bag[1]` is the first, `bag.count`, `bag.add("coin")`, `bag.remove("key")`, `bag.remove_at(2)`, `bag.clear()` |
| Events | `when start`, `when copied`, `when click`, `when touch`, `when touch("Player")`, `when apart("Player")`, `when key("space")`, `when key("space", "released")`, `when mouse("pointed at")`, `when hear("open")`, `when changes(health)`, or any question: `when health <= 0 { }` runs when it becomes true |
| Again and again | `every step { }` in each step, `every 3 { }` every three seconds |
| Choose | `if coins > 3 { } else if coins = 0 { } else { }`, `=  !=  <  >  <=  >=`, also `6 < hour < 20`, joined by `and`, `or`, `not` and `in`: `if other in ["Spikes", "Fire"] { }` |
| Repeat | `repeat 3 { }`, `for n in 1 to 3 { }`, `for n in 3 down to 1 { }`, `for item in bag { }`, `while y < 5 { }`, `forever { }`. `break` leaves the loop, `stop` ends the event |
| Choose from a list | `for one in all("Rabbit") where one.hungry { }`, `cheap = goods where one.price < 5`, `length(all("Fox") where one.awake)`, `nearest(all("Rabbit") where not one.hidden)`. Behind `where` the word `one` is the entry in question, in a `for` it is the name of the loop: `for fox in all("Fox") where fox.awake { }` |
| Time | `wait(2)`, `wait_until(grounded())`, `90 per second` is the same speed on every PC |
| Own commands | `function heal(amount) { health += amount }`, `return` gives a value back, also after waiting: `answer = ask_name()` on a line of its own |
| Talk | `tell("Hello!")`, `talk { "Yes." { } "No." { } }`, see [below](#talks-lessons-and-scenes) |
| Notes | `// everything after two slashes` |

- An event that still waits is not started a second time. A door that is opening ignores further clicks.
- Records are saved with the game and shown in the properties. They hold numbers, texts, `true`, `false`, other records and lists: `hero = { name: "Ada", bag: [] }`, `hero.bag.add("key")`, `for item in hero.bag { }`, and vectors: `{ at: vec(1, 2, 3) }`. `to_json(hero)` gives the text of a record, a list or a value, `from_json(words)` reads it, a broken text is `nothing`; so `remember_text("hero", to_json(hero))` keeps a record for good. In JSON a vector is `{"vec":[1,2,3]}`. `for item in bag { item.price += 1 }` changes the entries of the list. In a loop that waits write `bag[place].price`.
- A file with [shared functions](#thrustscript) alone is not a part and needs no thing.
- `forever` never hangs the game, it goes on in the next step at the latest.
- The commands and questions are [those of Lua](#lua) without `self:`, `glide` and `turn_slowly` among them. The values may be named, then their order does not matter: `glide(x: 5, y: 3, seconds: 2)`. `x`, `y`, `z`, `direction`, `size`, `words`, `value`, `name` and `time` are there without being written at the top.
- Commands that joined the language later, like `sees`, `tell` or `known`, do not take names away: a value `sees = false` of your own keeps working and wins. The command `sees(...)` cannot be used in that script then, and the editor says so. With a function of your own it is the same, except for commands that wait.
- More tools: `random(1, 6)`, `round`, `floor`, `ceil`, `abs`, `sqrt`, `min`, `max`, `limit(value, low, high)`, `mix(one, other, share)`, `closer(now, goal, step)`, `pick(list)` for a random entry, `sin` and `cos` in degrees, `atan2(y, x)` and `asin(share)` back into degrees, `length`, `text`, `number`, `print`.

**Other things.** A thing can be held in a name like any other value:

| | |
| --- | --- |
| `other` | what was touched, inside of `when touch` |
| `Legs.speed` | a value of another script or part of the same thing: `Legs.speed = 2`, `if Living.hunger > 50 { }`. A word without a point is always this script's own |
| `thing("Red door")` | the thing with this name; a mistake if there is none |
| `door.Lamp.power` | a value of any part of that thing, to read and to change: `door.Lamp.power = 3`, `door.Place.scale.y` |
| `nearest("Robot")` | the nearest of them, or `nothing` |
| `all("Robot")` | a list of all: `for robot in all("Robot") { robot.remove() }` |
| `me` | this thing itself |

`other.health -= 10` changes a value of its scripts, `other.x` its place, `other.remove()` gives it a command, and `if other = "Player"` compares its name.

**Messages.** Whoever sends does not have to know who listens. Large and small letters are the same in the name of a message, and a space is the same as `_`.

```
send("noise", { loud: 8, x: x, y: y })
send("hit", { power: 5 }, to: enemy)

when hear("noise") {
    if length(vec(x - message.x, y - message.y)) < message.loud { say("Who is there?") }
}
```

Everybody hears the first one, only `enemy` the second. `message` is the record that came along, a value it does not have is `nothing`. Two messages in one step run the event twice.

| | Send | Read |
| --- | --- | --- |
| Lua | `self:send("hit", { power = 5 }, "Enemy")` | `Enemy:when("hear", "hit", function(self, message) ... end)` |
| C# | `me.Send("hit", new { power = 5 }, to: "Enemy")` | `foreach (var letter in me.Letters("hit")) health -= letter.GetProperty("power").GetSingle();` |
| Rust | `me.send_to("Enemy", "hit", r#"{"power":5}"#)`, `me.send_with("hit", ...)` for everybody | `me.letters("hit")` gives the texts |

**Who owns what.** A value belongs to one script. Changing the shared value of another ThrustScript is a mistake: send it a message, or write `shared open` where the value begins. For the other languages the editor makes a remark. It also tells when two values become the same fact for the rules, when a rule has the name of a fact that the scene gives by itself, and when a value hides a script of the same name.

**Things for the whole game.** Give a thing the part **Stays in every scene**, for example the player or the music. It goes along to the next scene with everything inside it. If that scene has a lasting thing with the same name, the one that comes along takes its place. Things that go along keep pointing at each other; a field that pointed at a thing left behind becomes empty.

**Build on a component.** `extends Joint` at the top makes the values of that component the script's own words. A door needs only what is new about it:

```
extends Joint
quick = 120
shut = true

when start {
    limited = true
    low = 0
    high = 90
    motor = true
    speed = -quick
}

when click {
    shut = not shut
    if shut { speed = -quick } else { speed = quick }
}
```

- Adding the script to a thing adds the component too, and both stand in the properties, so its values are set there. If it is missing when the game starts, it comes with its usual values.
- Values of your own need other names than those of the component. `Joint.speed` still works and means the same.
- A script extends one component. Others on the same thing are reached with their name, as in `Sound.volume`. Behaviour that many scripts have in common goes into [shared functions](#thrustscript).

**From scene to scene.** `load_scene("cave")` loads `scenes/cave.scene.json`. The name is that of the file, in a folder `load_scene("caves/deep")`; the whole path `scenes/cave.scene.json` works as well. Values go along in a record, and the new scene reads them:

```
load_scene("cave", { door: "left", bag: ["key"], level: 3 })

when start {
    if scene_data().door = "left" { x = -8 }
}
```

Shorter is a value with `given` in front, at the top of a script of the new scene. It takes what came along under its name before `when start` runs, and keeps the value behind `=` when nothing came:

```
given door = "none"
given level = 1

when start {
    if door = "left" { x = -8 }
}
```

If the kind does not fit, a text for a number, the game says so. The editor makes a remark when a value goes along that nobody reads, which mostly is a typing mistake.

With `scene_data()` a value that did not come along is `nothing`. The values stay when the scene starts again with `restart()`, and they are kept in saved games. Lua writes `self:load_scene("cave", { door = "left" })` and `self:scene_data().door`, C# `me.LoadScene("cave", new { door = "left" })` and `me.SceneData()`, blocks *load scene … with … = …* and *what came along as …*, where every value is a text. The older name `go_to_scene` means the same. What belongs to the whole game, like coins, is better kept in `shared` values; they go along by themselves.

**Shared functions.** `shared function mix(one, two) { return (one + two) / 2 }` in `scripts/tools.thrust` is there for all scripts: `Tools.mix(1, 2)`. It works for the thing that calls it, so `x` and `say(...)` are those of the caller. Values of one thing it gets in its brackets, and it cannot wait. A wrong name or a wrong number of values is told before the game runs.

| | Offer | Call |
| --- | --- | --- |
| ThrustScript | `shared function mix(one, two) { }` | `Tools.mix(1, 2)` |
| Lua | `function common.mix(self, one, two) ... end` | `common("Tools").mix(self, 1, 2)` |
| Rust | `pub fn mix(me: &mut Me, one: f32, two: f32) -> f32 { ... }` in `scripts/tools.rs` | an ordinary call; the functions of ThrustScript and Lua are out of its reach |
| C# | `[Shared] public static float Mix(Me me, float one, float two) { ... }` in `scripts/Tools.cs` | the same |

**Functions in Rust and C#.** ThrustScript and Lua call them like their own: `Tools.mix(1, 2)`. That is the way for heavy calculations and for everything a script has no command for. Every `pub fn` of a Rust file that takes and gives only numbers, `bool`, texts (`&str`, `String`), `Vec3` and lists of texts (`Vec<String>`) is offered. In C# the function is marked with `[Shared]` and uses numbers, `bool`, `string`, `Vector3` and `string[]`; `Tools.push_up()` calls `PushUp`. `Me` in front is optional and is the thing that calls. A list arrives as texts, a record as JSON text. One call costs more than a line of script, so give such a function a whole piece of work. The editor offers these functions while typing, and `F12` leads into their file.

**Promises.** A function can say what it needs and what it gives:

```
health = 10 in 0 to 100

function hurt(power) needs power > 0 gives health >= 0 {
    health = max(0, health - power)
}
```

`hurt(-5)` is marked before the game starts. What only shows while playing is told in the game inside the editor, in red with file and line: `` `hurt` needs power > 0, but power is -3 ``. In `gives` the word `result` is what the function returns.

**Limits.** `health = 10 in 0 to 100` gives the number a slider in the properties. A line that sets it outside of its limits is told in the same way.

![Limits as sliders on the right, laws in the code](pictures/limits.jpg)

Promises, limits and [laws](#laws) only tell, they never change what happens: a value outside of its limits stays as it is, use `clamp` to hold it. An exported game does not contain these checks, so they cost nothing there.

**Rules.** Facts are written as they are in [rules](#rules): `know(has_key(player, red_key))`, `if known(can_open(player, me)) { }`, `forget(...)`, `change_fact(...)`, `find_fact(...)`, `find_facts(...)`, `nearest_fact(meal(me, What))` for the nearest thing that fits, `count_facts(...)`, `why(...)`. Ways through [graphs](#graphs) have commands of their own. A word that is a value of the script is replaced by it, every other word stays as it is.

### Talks, lessons and scenes

![A suspect is questioned: the rules decide which questions there are](pictures/talk.jpg)

`tell` and `talk` show a window at the lower edge of the game, in 2D and in 3D. It needs no interface of its own.

```
when known(questioned(me)) {
    tell("What do you want, detective?")
    talk {
        "Where were you?" { tell("In the library.") }
        "You lied to me." once if known(lies(me)) {
            tell("I was afraid.")
            know(confessed(me))
        }
        "That is all." { break }
    }
}
```

| | |
| --- | --- |
| `tell("Hello!")` | says it under the name of the thing and waits until the player goes on |
| `tell("Stop!", "Guard")` | somebody else says it, `""` is nobody |
| `tell("The gate opens.", seconds: 3)` | goes on by itself, for scenes |
| `tell("Walk to the door.", until: distance_to("Door") < 2)` | stays until it is done, for lessons. The player moves freely meanwhile |
| `talk { "Yes." { } "No." { } }` | the player chooses, then it asks again until `break` |
| `choose { "Yes." { } "No." { } }` | asks one time |
| `once` | an answer inside of `talk` that goes away after it was taken |
| `if ...` | the answer is there only while this is true |
| `answer = ask(["Ada", "Bruno"])` | gives the chosen text of a list |
| `talking()` | true while the player has to read or choose |

- E, Enter, Space, a click or the button of a gamepad goes on; the first press shows the whole text at once. Arrows, W and S, the mouse or the numbers 1 to 9 choose.
- The game goes on meanwhile. Let the player stand still with `if talking() { way = vec(0, 0, 0) }`, and ask `not talking()` before E does something else.
- One thing talks at a time, the next one waits for its turn. A talk is saved with the game and goes back with the timeline.
- `talk` is over when no answer is left. *The Vane Case* questions its suspects this way: stand beside somebody who has talked already and press E.
- Blocks: `tell … and wait until it is read`, `let the player choose: … or …` with two or three answers, each with its own blocks, and `is a talk open?`. They are in **Looks** and **Sensing**.
- In Lua `self:tell(words, who, seconds, done)` and `self:ask(list)` are asked in each step: `while not self:tell("Hello!") do wait() end`. `ask` gives the number of the answer, or `nil` as long as there is none.

![A talk made of blocks](pictures/block_talk.jpg)

#### Talks in C#

`game.Talk` runs a talk of many lines. A text field of the part remembers how far it went, so the talk is saved with the game and goes back with the timeline.

```csharp
[Part]
public partial struct Guard
{
    public string Talk = "";
    public int Paid;
}

public static class GuardScript
{
    [Run]
    public static void Speak(ref Guard guard, in Controls controls, Entity self, Game game)
    {
        if (guard.Talk == "" && !(controls.Pressed(Button.Use) && game.Sees(self, "Player", 2))) return;
        var talk = game.Talk(self, ref guard.Talk);
        talk.Tell("The gate is closed.");
        switch (talk.Ask("Here is a coin.", "Let me in!"))
        {
            case 1:
                if (talk.Once()) guard.Paid++;
                talk.Tell("Thank you. Come in.");
                break;
            case 2:
                talk.Tell("No.", "Second guard");
                break;
        }
        talk.End();
    }
}
```

| | |
| --- | --- |
| `talk.Tell("Hello!", name, seconds)` | says it and waits, true once it was read. Without a name it is the name of the thing |
| `talk.TellUntil("Walk to the door.", done)` | stays until `done` is true, for lessons |
| `talk.Ask("Yes.", "No.")` | the number of the answer from 1, or 0 as long as there is none |
| `talk.Once()` | true one time, when the talk comes to this place: give, count, open |
| `talk.End()` | belongs at the end, true in the step in which all was said. Then the talk can begin again |
| `game.Say(self, "Hello!", 2)` | a bubble above the thing for 2 seconds, without the number for good |
| `game.IsTalking(self)` | true while the player has to read or choose |

The method runs in every step until `End`, so keep what should happen once behind `Once`. For a single line `game.Tell(self, "Hello!")` and `game.Ask(self, "Yes.", "No.")` work without a memory.

**Mistakes** name the line, what is wrong and what to write instead:

| Written | Told |
| --- | --- |
| `healt -= 1` | there is no value `healt`, maybe you mean `health` |
| `if other = "Spikes" or "Fire" { }` | "Fire" is not a question. Write: other in ["Spikes", "Fire"] |
| `say("Coins: " + coins)` | + adds numbers. To join texts write "coins: {coins}" |
| `remove` | a command needs brackets: remove() |
| `shared coints` | no script has a shared `coints`, maybe you mean `coins` |

![A mistake in ThrustScript with its line and a hint](pictures/thrust_script.jpg)

- In the editor the values that stay have their own colour, so a mistyped name is seen at once. While typing, commands, events and names are offered, and above the line stands what a command wants. A second `=` is not written.
- A script runs in the same machine as Lua and costs the same time. Scripts of all languages work together in one project.

## Lua

Nothing has to be installed. A script is one file, and the file gives the part its name: `scripts/hover.lua` makes the part `Hover`.

```lua
local Hover = part {
    height = 0.5,
    color = vec(1, 0.4, 0.1),
}

shared { coins = 0 }

function Hover:update(delta)
    self.y = self.y + math.sin(self.time) * self.height * delta
end

function Hover:touch(other, speed)
    if other == "Player" then
        shared.coins = shared.coins + 1
        self:remove()
    end
end
```

- `part { }` holds the values of a thing, seen and changed in the properties: numbers, texts, `true` or `false`, `vec(x, y)` and `vec(x, y, z)`. `shared { }` holds values that exist once; they are the shared variables of blocks, and texts in the game can show them: `{coins}`.
- The game calls, when the script has them: `start()`, `copied()` for a copy instead of `start`, `update(delta)` each step, `touch(other, speed)` when bodies meet, `message(name)`, `click()`.
- Saving the file changes the running game at once, without a build. Only new values, other first values and new files need one; the editor does it by itself.
- Values belong into `part` or `shared`, so that saved games and the timeline know them. The script refuses to change a global name while the game runs. A `local` of the file is not kept.
- One small Lua script costs three to four microseconds in each step, about thirty times as much as in Rust. A few hundred of them are fine. For thousands of things take Rust, blocks or nodes, or one script that looks after all of them.
- `common("Tools").mix(self, 1, 2)` calls a [shared function](#thrustscript) of another file, written in ThrustScript, Lua, Rust or C#. `function common.mix(self, one, two)` offers one.
- A list inside a record is a copy for Lua. After `table.insert` or a direct change put it back: `local bag = self.hero.bag table.insert(bag, "key") self.hero.bag = bag`.
- `require "tools"` gives what `scripts/tools.lua` returns. A file without `part` is only such a helper.
- A mistake stops the game in the editor and names its line. An endless loop is stopped as well, also inside `pcall`, and so are scripts that take more than 512 MB of memory together. An exported game writes the mistake down and goes on.
- Files, processes and the network cannot be reached from a script, apart from [playing together](#playing-together).
- One step of 1000 things with a short `update` takes about 2 ms on the test PC. For many thousands of things take Rust or C#.

What `self` has besides its own values: `x`, `y`, `z`, `direction`, `size`, `words` (its text), `value` (its bar), which can be changed, and `name`, `time`, `delta`, `flat`, to read. A value of one's own with the same name wins.

| | |
| --- | --- |
| Move | `move(x, y, z)`, `put(x, y, z)` or `put("Door")`, `position()`, `forward(steps)`, `turn(degrees)`, `rotate(degrees, "x")`, `rotation_of("y")`, `set_turn("y", degrees)`, `turn_all(x, y, z)`, `way_to(name)`, `face(name)`, `look_at(name)`, `turn_towards(name, degrees)`, `follow(name, speed)`, `trail(name, softness)`, `walk_to(name)`, `stop_walking()`, `has_arrived()` |
| Body | `velocity()`, `set_velocity(x, y, z)`, `push(x, y, z)`, `jump_up(speed)`, `grounded()`, `walk(speed)`, `run_and_jump(speed, jump)`, `hold_still(yes)`, `bounce()`, `stay_on_screen()` |
| Player | `steer()` is the way of the keys, `holds("shift")`, `pressed("space")`, `released("K")`, `clicked()`, `mouse_on("held down")`, `mouse_at()`. Keys: `up`, `down`, `left`, `right`, `space`, `shift`, `E`, `enter`, `mouse`, `right mouse` |
| Hands | `body_ahead(reach)` and `nearest_body(reach)` give the number of a free body in the way this thing looks or around it, 0 if there is none; copies made in the game have numbers too; a name as the second value leaves that thing out. `pull_body(number, vec(x, y, z), strength)` draws it to a place, `throw_body(number, vec(x, y, z))` gives it a speed, `body_position(number)` tells where it is. `from_own(0, 0, -2)` is the place two units in front of this thing, `into_own(x, y, z)` the way back. `pull_ahead(number, away)` and `throw_ahead(number, speed)` do it straight ahead. The script `grab.lua` of the starting scene `VR with a player` shows them |
| Look | `paint(red, green, blue)`, `see_through(percent)`, `grow(percent)`, `hide()`, `show()`, `set_picture(file)`, `set_figure(name)`, `set_frame(number)`, `next_frame()`, `animate(first, last, pace)`, `mirror(yes)`, `set_layer(number)`, `set_sparks(rate)`, `burst(count)`, `write(words)`, `say(words, seconds)`, `camera_height(height)`, `shake_camera(strength, seconds)`: the strength is a length in the scene, 0.3 is a good hit |
| Animation | `act(clip)`, `act_once(clip)`, `act_over(clip)`, `act_over_once(clip)`, `has_acted()`, `start_track()`, `stop_track()` |
| Sound | `play_sound()` its own, `play_sound(file)`, `set_volume(percent)`, `stop_sounds()`, `tune("music", percent)` |
| Films | `start_film()`, `start_film(seconds)`, `stop_film()`, `film_time()` |
| Others | `touches(name)`, `distance_to(name)`, `sees(name, reach, angle)`, `count_of(name)`, `thing_ahead(reach)`: the name of the first solid thing in front, `free_ahead(reach)`: how far the way in front is free, `send(message)`, `heard(message)`, `copy()`, `copy(name)`, `make("Spark")` and `make("Spark", x, y, z)`: the things of a prefab, here or at a place, from the next step on, `remove()` |
| Game | `load_scene(name)`, `load_scene(name, { door: "left" })`, `scene_data()`, `restart()`, `open_menu(name)`, `close_menu(name)`, `save_game(name)`, `load_game(name)`, `has_save(name)`, `remember(name, number)`, `recall(name)`, `remember_text(name, words)`, `recall_text(name)`, `game_speed(percent)`: 50 is slow motion, `shake_pad(percent, seconds)`, `quit()` |
| Things | `nearest("Robot")`, `all("Robot")` and `thing("Door")`, without `self:`, give things as in ThrustScript: `robot.speed = 2`, `robot:hide()`, `self:follow(robot, 2)`. `tostring(robot)` is the name |
| Everything else | `get("Body.friction")`, `get("Legs.speed")` of another script, `set("Look.glow", 2)`, `get("Player.Place.position")`, `set("Weather.rain", 1)`: any value of a part of this thing, of a named thing, or of the world |

**Waiting.** `when` starts a function that may take its time, one line for each event:

```lua
Hover:when("key", "E", function(self)
    self:say("Up we go", 1)
    for _ = 1, 3 do
        self:glide(0.5, self.x, self.y + 1)
        wait(1)
    end
end)
```

- Events: `"start"`, `"copied"`, `"step"`, `"key"` with a key and, if wanted, `"released"`, `"held down"` or `"not held"`, `"mouse"` with `"clicked"` and the other states of blocks, `"touch"` and `"apart"` with a name, `"hear"` with a message. A function in place of the event is a condition: `Hover:when(function(self) return self.y > 5 end, function(self) … end)` starts each time it becomes true.
- `wait(2)` waits two seconds, `wait()` until the next step. `self:glide(seconds, x, y)` and `self:turn_slowly(degrees, "y", seconds)` go on when they are done. `stop()` ends the whole `when`, also from inside a function of one's own.
- Functions of the script may wait too, if they are called as a line of their own: `self:open(3)`. They take numbers, texts, `true` and `false`.
- What waits is saved, rewound and copied with the thing. So values that must outlive a wait are numbers in a `local`, or belong into `part`. Where waiting is not possible, a mistake names the line.
- An event that comes again while its function still waits starts it anew.
- After a change of the script, functions that wait go on if the order of the waits is the same, else they stop.

A list of texts in `part` or `shared` is a list variable: `names = { "Fox", "Owl" }`. `blocks.to_json(value)` and `blocks.from_json(text)` turn records and lists into text and back. `blocks` holds small helpers that work as blocks do: `blocks.round`, `blocks.divide` (0 for a division by 0), `blocks.same`, `blocks.within`, `blocks.has(list, text)`, `blocks.remove(list, place)`, `blocks.limit(value, low, high)`, `blocks.mix(one, other, share)`, `blocks.closer(now, goal, step)`, `blocks.pick(list)` and others.

Vectors add, subtract, multiply and divide, and have `length()`, `distance(other)`, `unit()`. `math.random` comes from the game, so that going back in time repeats the same luck. `print` writes to the events.

## Rules

![Blocks ask the rules](pictures/rules.jpg)

Some things are easier to say than to program: who may open which door, which quest is open, who is an enemy of whom. Say them as rules, and the game finds out what follows. **New rules** in the menu of scripts makes a file in `rules/`. It is Datalog, a small language for facts and rules:

```
% a fact
fits(red_key, red_door).

% the left side is true when the whole right side is true
can_open(Who, Door) :- has_key(Who, Key), fits(Key, Door), not locked_by_magic(Door).
strong(Who) :- hero_health(Who, H), H >= 20.
```

- Words that start small are names, words that start big (or `_`) stand for anything. The name of a thing is written small with `_` for spaces: `Red Door` is `red_door`. Things with the same name count as one here, and a script that asks gets the name as it stands in the scene: `Red Door`. So a word that is only a label, such as `portal` in `unlocks(last_trick, portal)`, should not also name a thing or a folder; the checks point at such a word. In double quotes it is always a label: `unlocks(last_trick, "portal")` gives back `portal`, whatever stands in the scene. `%` starts a note.
- Conditions can be `not` and the comparisons `< <= > >= = !=`. Numbers are whole. There is no arithmetic: a script counts and tells the result.
- Saving the file changes the running game at once, without a build. A mistake is shown with its line, and the game keeps the last good rules.
- A slip of the pen is noticed: a question about `can_opne` or `red_dor` writes to the output that nobody has said it so far and names the word that is meant. While typing, the words of all rules and the names of the things are offered, also in Lua.

Every language tells facts and asks questions in the same words. `me` is the thing of the script, `Who` or any other word with a big letter asks for what fits:

| | Blocks and nodes, group *Rules* | Lua | Rust, with `mut rules: ResMut<Rulebook>` | C#, with `Game game` |
| --- | --- | --- | --- | --- |
| Tell | from now on it is true | `self:know("has_key(me, red_key)")` | `rules.know("has_key(player, red_key)")?` | `game.Know(...)` |
| Take back | it is no longer true | `self:forget("has_key(me, _)")` | `rules.forget(...)?` | `game.Forget(...)` |
| New last value | change the last value | `self:change_fact("stage(quest, 2)")` | `rules.change(...)?` | `game.ChangeFact(...)` |
| Ask | is it true | `self:is_true("can_open(me, red_door)")` | `rules.is_true(...)?` | `game.IsTrue(...)` |
| Find | who fits | `self:find_fact("can_open(Who, red_door)")`, all of them with `find_facts` | `rules.find(...)?` | `game.FindFact(...)`, `game.FindFacts(...)` |
| Nearest | | `self:nearest_fact("meal(me, What)")` | `me.nearest_fact(...)` | `me.NearestFact(...)` |
| Count | how many fit | `self:count_facts(...)` | `rules.count(...)?` | `game.CountFacts(...)` |
| Why | why is it true | `self:why(...)` | `rules.why(...)?` | `game.Why(...)` |

Lua also takes the pieces one by one, which suits names that are not known before: `self:know("has_key", other, "Red Key")`. `rules` in Rust and `game` in C# have no `me`. [`Me`](#commands-in-c-and-rust) of both languages has: `me.is_true("can_open(me, red_door)")`, `me.Known("can_open(me, red_door)")`. `rules::plain(&name.text)` of `thrust_play` writes a name as rules do. The block *when … becomes true* together with *is it true* starts a stack as soon as something follows.

The scene tells facts by itself, once a step, as soon as a rule asks for them:

| Fact | True when |
| --- | --- |
| `thing(X)` | there is a thing with this name |
| `touches(X, Y)` | two bodies touch |
| `near(X, Y)` | two things are at most 3 units apart |
| `part_of(X, Y)` | X hangs under Y |
| `heard(Message)` | the message was sent in the last step |
| `scene(Name)` | this scene is played |
| `lamp(X)`, `hero(X)` | X has the part `Lamp`, or the part of the script `hero` |
| `lamp_power(X, P)` | the value `power` of the part `Lamp`, rounded. A yes or no is `yes` or `no`; with one place, `hero_ready(X)`, it is true for yes. A list gives a fact for each text |
| `shared_score(S)` | the shared value `score` |

What scripts told is saved with the game, goes back with the timeline and stays when the scene changes. A game without rules pays nothing for them. With rules, the facts they ask for are read in every step: rules about 500 bodies and who is near whom take 0.1 ms a step on the test PC, 0.35 ms while all of them move. A question takes less than a tenth of a microsecond. So rules suit decisions about hundreds of things, for many thousands take Rust.

A living world with a hundred creatures does not have to look around in every step. The line `pace(rules, 10).` in any file of rules reads the scene only ten times a second, and at once when something appears or disappears. What scripts tell with `know` counts at once as before. Rules that ask `heard(...)` always look in every step.

### Laws

A law says what must never or always be so in the game:

```
never open(Door), not key_of(Door).
always warm(X) :- near(X, fire).
always scene(_).
```

The first finds an open door without a key, the second everything that is near the fire and not warm. While the game runs in the editor, a broken law is told once in red, with the line of the law and the facts that led to it: `this law is broken: never open(Door), not key_of(Door), because open(red_door)`. A law has to be broken for three steps, so that rules and scripts have time to follow each other. An exported game leaves the laws out.

### Playing at random

**Play at random** in the menu *View* plays the open scene for 20 seconds, without a window and much faster than a person: random keys that the game uses, clicks on things, looks around. Most games are short, every fourth goes on for up to six minutes. It finds errors of scripts, broken promises, limits and laws, and things whose place is no number any more. Every mistake appears in the [output](#output). For each one the editor looks for a short way that leads there. **Show again** in the same menu plays this way before your eyes and stops at the mistake, also after the project was closed.

![A mistake found at random, shown again](pictures/random_play.jpg)

After a change play at random once more: the old way may lead nowhere new, other keys are tried each time. Saved games of the player are not touched. A clean result does not prove that there are no mistakes. Without a window: `thrust-editor --try <folder>`, with `--scene`, `--seconds` and `--seed`. A game with scripts in Rust or C# has to be built once before.

### Checks: rules about your own project

A game can be broken without a single mistake in its scripts: the key lies behind the door it opens, a script speaks of a thing that was renamed, a texture is gone. Say as rules what must never happen, and the editor looks for it by itself, about half a second after every change and without starting the game. Saving a check is enough, nothing is built.

![The blue cloak lies behind the gate it opens](pictures/checks.jpg)

**New check** in the menu *Create* makes a file in the folder `checks`:

```
wrong(X, 'the player can never take it') :- key(X), not can_reach(X).
hint(X, 'is this lamp meant to be off?') :- lamp(X), lamp_power(X, 0).
```

`wrong(Thing, 'text')` is a mistake, `hint(Thing, 'text')` a remark. `wrong_about(Thing, 'text', Other)` and `hint_about(...)` name a second thing. All of them stand in **Output**, **Checks**, mistakes also under *Problems* and in the line at the bottom. A click selects the thing in the scene, opens another scene if it lies there, and unfolds the reason: first what is missing, followed from rule to rule down to the cause, then what is true. The rule that came closest stands first. The name of the file on the right leads to the rule.

| Facts for checks | |
| --- | --- |
| `thing(X)`, `part_of(X, Y)`, `near(X, Y)`, `scene(Name)`, `lamp(X)`, `lamp_power(X, P)` | the same as in [rules](#rules), read from the scene as it is saved, together with the usual values of parts |
| `can_reach(X)` | in a flat scene with solid tiles: a way leads from *Player* to X. Things with a fixed body stand in the way, unless you say `lets_through(X) :- door(X).` |
| `area(X, Area)`, `borders(X, Area)` | the room a thing is in, the rooms a solid thing touches |
| `twice(X)` | two things have this name |
| `points_at(X, Y)`, `leads_to(X, Scene)`, `scene_file(Scene)` | a field that names another thing; a signal that opens a scene; the scenes there are |
| `file(F)`, `uses(Who, F)`, `missing(Who, F)`, `unused(F)`, `script_file(F)` | which thing, material, prefab or script needs which file, written as `'assets/pictures/tiles.png'` |
| `mentions(Script, Word)` | a script has this word in quotes |

The rules in `rules/` are known to checks as well, but what scripts tell while the game runs is not. `can_reach` knows areas, not jumps or a tight corner.

The editor brings a few checks along: a file that a thing needs is gone, a signal leads to a scene that is not there, a script makes a prefab that is not there, a field names a thing that is not there, nobody uses a file. `quiet(X).` or `quiet('assets/old.png').` keeps them silent about one thing or file. When you delete a file that is still needed, the message says by whom.

It also looks at the words that go from one language to another: a shared value with two different first values (a mistake) or with the same value written twice (a remark), a message that nobody hears or nobody sends (a remark), and a word in a mind that nobody has (a mistake). Each of them names its file and line. Blocks have to repeat the first value of a shared variable, so only a different one is told there. If a script makes up the name of a message while the game runs, the remarks about the other side are left out.

A file named only by a path that a script puts together out of pieces counts as unused. Check before deleting it.

Without a window, for example on a build server: `thrust-editor --check <folder of the project>` prints everything and ends with an error if there are mistakes. It also reads the scripts (ThrustScript, Lua, blocks), minds and rules and names a mistake with its file and line. Scripts in C# and Rust are checked only by a build, a note says so. The folder `checks` is not part of an exported game.

Both example games below have checks. In **Castle of Facts** `checks/castle.rules` proves that the castle can be won: every gate on the way opens, and no cloak lies behind the gate it is needed for. In **The Vane Case** `checks/case.rules` compares the names that `scripts/case.thrust` deals with the people, clues and rooms of the scene.

### Tools for AI agents and scripts

An agent that writes scenes, scripts and rules as text cannot see the scene. These commands read a project from its files in a fraction of a second, open no window and change nothing:

| Command | Answer |
| --- | --- |
| `thrust-editor --check <folder>` | mistakes in scripts, minds and rules, all findings of the [checks](#checks-rules-about-your-own-project) with reasons, and an error at the end if there are mistakes |
| `thrust-editor --ask <folder> "gate(X), not can_reach(X)"` | every X for which that is true, with the reason, or *no* with what is missing |
| `thrust-editor --facts <folder>` | the words that questions can use: kinds of facts with examples, and what follows from which rule |
| `thrust-editor --facts <folder> "Blue Gate"` | everything known about a thing, a file or a kind of fact. For `assets/pictures/gate.png` that is who would miss it |
| `thrust-editor --show <folder>` | an outline of the scenes, one line for each thing with its parts. The castle takes a quarter of its scene file |
| `thrust-editor --show <folder> "Blue Gate"` | all values of one thing |
| `thrust-editor --try <folder> --seconds 20` | mistakes found by [playing at random](#playing-at-random), with the way to each. This one does start the game, without a window |

- A question is what stands behind `:-` in a [rule](#rules). Words that start with a capital letter are what you look for, names of things are written small: *Red Door* is `red_door`. Other names stand in quotes: `uses(X, 'assets/pictures/tiles.png')`.
- A misspelt word gives a note beside the *no*: `no fact or rule is called can_reech, but there is can_reach`.
- `--ask` and `--facts` look at all scenes, with `--scene <name>` at one. What scripts tell while the game runs is not known.
- On Windows the released editor is a program with windows, so PowerShell does not wait for its answer. Add `| Out-Host`. Pipes and Git Bash need nothing.

**Agents use these tools by themselves.** Every new project has what they need:

| File | What for |
| --- | --- |
| `AGENTS.md` | tells an agent when to use which tool: look before a change, ask who needs a file before deleting it, run `check` after every change |
| `CLAUDE.md` | leads Claude Code to `AGENTS.md` |
| `.mcp.json` | gives agents that speak MCP the tools `check`, `ask`, `facts`, `show` and `try` |

For an older project choose **Set up for AI agents** in the menu *Project* or in all commands, or run `thrust-editor --agents <folder>`. Your own words in these files and other servers stay. Doing it again renews only the part of the editor. If the editor has moved, opening the project corrects its path.

Claude Code asks once whether it may use the server of the project. Every call reads the files again, so the agent sees what was just changed. Write rules about the project into `checks/`, and every agent keeps to them. While an agent is connected, Windows does not let the program of the editor be replaced.

### Games made of rules

Two example games for 2D in the start window are decided by rules alone. Short ThrustScript files only move, paint and tell what the player did.

![The castle proves why its gate is open](pictures/castle.jpg)

**Castle of Facts** has four rooms, all decisions stand in `rules/castle.rules`:

| In the game | What rules are good at |
| --- | --- |
| Push crates until power reaches the gate. Pull one out, and everything behind it goes dark | A rule that uses its own result finds its way through any chain, also when the chain breaks |
| A cloak makes you a friend of one house and an enemy of the other | A few rules about sides, with `not`, decide for every knight, gate and cloak |
| Two names under a treaty end the war: knights calm down and gates open | One fact changes everything that follows from it. Nothing has to be told to anybody |
| Stones on altars are laws: *water carries power*, *knights carry power*. The last gate opens in more than one way | The player changes the rules of the world, and what follows from them together is worked out by itself |
| Copy a crate or a knight in the editor, and it works | No thing is named in the rules, they read its parts: `conductor(X)`, `knight_house(X, red)` |

Keys: arrows or WASD, `E` does what is offered, `Q` changes the cloak, `F` puts a stone down, `R` starts again.

![Rules prove who is honest, who lies and who did it](pictures/detective.jpg)

**The Vane Case** is a murder with five suspects and five clues. `scripts/case.thrust` deals a new case each time, `rules/detective.rules` never changes:

| In the game | What rules are good at |
| --- | --- |
| A trace proves one witness honest, what they saw proves the next one | Trust goes from witness to witness, like power through the crates |
| Two people are proven to be at the scene, until a clue exposes a false trace | Take one fact back, and everything that stood on it is gone: marks, lies, guilt |
| Who accuses too early may convict an innocent | Rules answer from what is known now, not from what is true |
| The court shows the whole proof beside the guilty one | `why(...)` prints the facts and the lines of the rules |

Keys: `E` talks and looks, `Q` accuses who stands beside you, `R` deals a new case.

Between the decisions of the rules the knights and suspects have a [mind](#minds): a knight looks around, chases and goes home, the old knight sleeps until your laws send power through his armour, a suspect turns to the detective and gets nervous once the rules have proven a lie. `minds/knight.mind` and `minds/suspect.mind` ask the rules, such as `when attacks(me, _)`, and the scripts only move.

In both games the goal, the words beside `E` and the panel on the right follow from rules too. At the end of each file stand a few rules behind a `%`. Take one of them in while the game runs and save: the game obeys at once.

In a flat scene `steer()` gives up and down as `z`: `set_velocity(way.x * speed, -way.z * speed)` walks in all four directions.

## Minds

![What a character does next, as text](pictures/minds.jpg)

A mind says what a character does next. **New mind** in the menu of scripts makes a file in `minds/`; then drag the file onto a thing, or give the thing the part **Behaviour** and choose in *Thinks like*. The list shows every mind with its file, the pen opens it at the right line, and a name that no file knows is red.

```
mind guard {
    when Guard.health < 20 until Guard.health > 80 { flee }
    when near(player, 6) { say("Stop!", 1) follow(player, 2) }

    walk_to(gate)
    wait 2
    choose {
        want 100 - Guard.food { walk_to(kitchen) eat }
        want 10 { say("All quiet") }
    }
}
```

- The `when` lines are asked from top to bottom in every step. The first true one runs and interrupts what stands lower. If none is true, the other lines run one after the other, then the mind begins again.
- `until` keeps a character at it until the second condition is true, so that it does not change its mind at every step.
- `choose` takes the `want` with the highest number and stays with it until it is done. There are also `repeat 3 { }` and `if … { } else { }`. `//` starts a note.
- A value is written with its owner before the dot: `Guard.health` is one of the script or part `Guard` of this thing, `shared.won` a shared value, `Player.Hero.health` one of another thing. A single word such as `health` or `won` still works; pointing at it shows the clearer form. A name in brackets is a thing: `player` is any thing called Player, the nearest one counts. A name with spaces is written `big_player` or `"Big Player"`.
- Where ThrustScript and minds mean the same, they may be written the same: `when mood = 2`, `mood = 2`, `wait(2)`. `mood == 2`, `set(mood, 2)` and `wait 2` stay right too.
- `sees(player, 6)` is true when the player is at most 6 away and nothing solid stands on the straight line between the two. Walls, crates and tile maps are in the way. Triggers are not, nor are those who walk themselves: things with **Finds its way**, **Behaviour** or a character controller. Without a number any distance counts. `sees(player, 6, 90)` looks only ahead, 45 degrees to each side of where `forward()` would go; without an angle it looks all around. ThrustScript, Lua and blocks know the same question. C# asks `game.Sees(self, "Player", 6, 90)`. Rust takes `eyes: Res<Sight>` and asks `eyes.sees((guard, place.position), (player, other.position), 6.0)`, without an angle.

| | |
| --- | --- |
| Questions | `near(name, 6)`, `distance(name)`, `sees(name, 6)`, `touches(name)`, `count(name)`, `heard(message)`, `grounded()`, `random(1, 6)`, `time`, and everything rules can answer: `can_open(me, red_door)` |
| Deeds | `walk_to(name)`, `follow(name, speed)`, `say("words", seconds)`, `send(message)`, `act(clip)`, `act_once(clip)`, `play_sound("file")`, `set(speed, 3)` or `speed = 3`, `know(angry(me))`, `forget(angry(me))`, `change_fact(stage(quest, 2))`, `remove()` |

Every other word is a deed of your own. The scripts of the thing do it and say when it is over:

| | Do | Over |
| --- | --- | --- |
| Lua | `function Guard:flee(delta, from)` is called in each step while the mind wants it | `return true` when it is done, `return false` when it failed |
| ThrustScript | `function flee(from) { }` is called in each step while the mind wants it | `return true` when it is done, `return false` when it failed |
| Blocks, nodes, group *Rules* | *am I doing flee*, *word 1 of what I do* | *what I do is done*, *what I do has failed* |
| Rust | `me.is_doing("flee")`, `me.deed_word(1.0)`, or `mind.is_doing("flee")` of the part `Mind` | `me.end_deed(true)`, `mind.end(true)` |
| C# | `me.IsDoing("flee")`, `me.DeedWord(1)`, or `game.IsDoing(self, "flee")`, `game.DeedWords(self)` | `me.DeedDone()`, `me.DeedFailed()` |

**Minds inside minds.** `use animal` on a line of its own puts all lines of the mind `animal` in that place. So rabbit and fox share what every animal does, and their own lines above it come first. Circles and unknown names are told as mistakes.

### Help with minds

![The line that Gustav is at right now](pictures/mind_line.jpg)

- While the game runs, choose a character and open its mind: the line it is at has a green mark.
- A deed that no script knows would keep its character waiting forever. So the editor marks the line, *chase? no script knows this deed: chsae*, as soon as a thing uses the mind. The button beside it makes the function in the script that does the other deeds of this mind. A value that nobody has is marked the same way: *shared.won? nobody has this value: shared.wno*. `--check` and the tools for AI agents tell the same.
- `F12` or Ctrl+click on a deed opens the function that does it, `Shift+F12` goes back.

- What belongs to rules is blue in the code of every language, what belongs to minds is pink: the files, the commands such as `know` or `is_doing`, facts in quotes, the blocks, and each function that a mind calls. In a mind questions to rules are blue and deeds of your scripts pink.
- A pink spark left of a function means that a mind calls it. Point at it to see where from, click to go there.

![The functions of a guard that his mind calls](pictures/mind_calls.jpg)

`self:think("name")`, the block *think like*, `me.Think` in C# and `me.think` in Rust give a thing another mind while the game runs. Saving the file changes the running game at once; the property *Is doing* shows what a character is at. Minds are saved and go back with the timeline. 1000 characters with four or five questions each take 0.34 ms a step, 1000 characters that look for someone through 1000 walls 0.3 ms more.

### Minds and rules as pictures

![What a villager does next, as a tree](pictures/mind-tree.jpg)

Above a `.mind` or `.rules` file stand two buttons, **Text** and **Picture**. The editor remembers the choice. The picture is no second file: it reads the open text and changes only the words you change, so notes, spaces and everything else stay, and each change is one step of `Ctrl+Z`.

- A mind is a tree. Its branches stand from top to bottom, the upper one wins. While the game runs, the branch of the chosen character glows green. A double click on `use` opens that mind. The wheel zooms, dragging moves the view, the button with the cross hair brings it back.
- Rules are cards. What follows stands on top, the conditions below: a tick for what must hold, a red cross for `not`, scales for a comparison. Rules with the same conclusion share a card. A click on the name of a relation goes to the card that makes it, in another file too.

![The rules of a valley as cards](pictures/rule-cards.jpg)

A click chooses a node or a condition and shows its buttons: add, change, up, down, delete. A second click or `Enter` opens its text with the same suggestions as in the code, `Enter` takes it, `Escape` leaves it as it was. `Alt+Up` and `Alt+Down` move it, `Delete` removes it, the arrows go to the neighbours.

A mistake is marked at its node. A text that would break the lines around it, such as one bracket too many, does not go into the file: the editor keeps it at the node until you correct it or throw it away. It is kept only while the editor is open.

### Menus of the engine

![A menu file with its live picture](pictures/menu-file.jpg)

Games written in Rust on ThrustEngine can keep their menus in text files, one line for each part, two spaces deeper for what lies inside. Open such a file with the ending `.ui`: the menu itself stands beside the text, in a narrow panel below it. It changes with every letter, and its buttons, sliders and fields can be tried at once. A mistake is told with its line. The words of the format are in `061-interface.md` of the engine.

### A game made of minds

![Everybody in the museum thinks for themselves](pictures/museum.jpg)

**The Quiet Thief** in the start window is a 2D game of minds and ThrustScript alone, without rules. You steal three treasures at night, and nobody follows a fixed plan. The panel on the right shows what each of them thinks.

| In the game | What minds are good at |
| --- | --- |
| A guard walks his round, hears a noise, sees you, calls the other one, loses you and searches | The order of the `when` lines is the character. What stands higher interrupts, and afterwards he goes on by himself |
| Out of breath he stops, although you stand before him, until he is fit again | `when Guard.breath < 5 until Guard.breath > 70` |
| Berta needs tea, sweeps or naps, whatever she wants most, and repairs the fuse you switched off | `choose` compares numbers which her script lets grow |
| The dog barks at steps, but a sausage comes first | One line higher or lower, and it is another dog |
| Every noise is one message, `send("noise", { loud: 8, x: x, y: y })` | Whoever hears it decides alone what it means |
| Both guards think with the same file | A mind belongs to nobody, routes are values of the thing |

Deeds such as `chase`, `patrol` or `sleep` are small functions in `scripts/guard.thrust`, `dog.thrust` and `cleaner.thrust`. They say how, the mind says when. A lantern shows how far its guard sees, walls and pillars stop it. Move the line with the sausage below the one with the steps while the game runs and save: the dog does its duty.

Keys: arrows or WASD run, `Shift` sneaks without a sound, `E` takes a treasure or switches off the light, `Q` whistles, `F` drops a sausage, `R` starts again. The green doorway and the green curtains hide you, and what you brought there stays yours. With all three treasures go back to the doorway.

### A game made of everything

![A rabbit was clicked: the panel proves why it does what it does](pictures/valley.jpg)

**The Living Valley** in the start window shows all three languages at work. Rabbits, foxes and people eat, age, find partners and hand down their speed, sight and courage. Nobody has a script of what will happen. Keep all three alive for ten years: click somebody to look, sow grass, feed, scare, help to build the bridge or give a law.

| Language | What it does here | Look at |
| --- | --- | --- |
| Rules | say what is true: who eats whom, who is related, who trusts whom, who may lend. One new line in the food web is a meal for one and a danger for the other | `rules/life.rules`, `rules/village.rules` |
| Minds | decide what matters most now. A rabbit asks three questions, a person weighs six wishes. `use animal` puts in what all animals have in common | `minds/rabbit.mind`, `minds/person.mind` |
| ThrustScript | does it: walk, bite, work, hand down. Numbers that change in every step belong here | `scripts/life/living.thrust`, `scripts/people/person.thrust` |

- Foxes that hunt side by side share their prey, rabbits warn each other, houses trade, lend and remember who cheated them.
- When rabbits eat the field bare, people hunt instead of waiting for a harvest, and nobody hunts the last few. Rabbits run from every fox and from people. When a kind becomes rare, strangers come from behind the hills.
- The bridge is a link in a graph. A storm breaks it, and everybody finds out by themselves that no road leads to the field.
- Click a creature: the panel shows the proof of the rules for what it is doing.
- Character and skills of a person have limits and so sliders, functions promise what they give, and [laws](#laws) say what must never happen: nobody marries kin or two people at once. [Play at random](#playing-at-random) looks whether the valley keeps to all of it.
- Try it: write `eats(fox, person).` into `rules/life.rules` while the game runs and save.

### Values that follow others

The part **Linked values** keeps values equal to a formula, without a script. Each line is one link: `Bar.value = Player.Hero.health / 10`, `Place.position.y = distance(player) + 1`. On the left stands a number of this or another thing, on the right the same words as in a mind. It is worked out after the scripts of each step.

## Graphs

A graph is a set of names with links between them: towns and roads, who eats whom, parents and children. The game finds the cheapest way through it, and what can be reached.

**From rules.** Every relation with two places is a graph by itself, and each link costs 1. With three places the third is the cost, a whole number from 0. It may also follow from other rules:

```
whole(bridge).
road(town, bridge, 1) :- whole(bridge).
road(bridge, castle, 2).
road(town, ford, 4).
road(ford, castle, 4).
```

`way("road", "town", "castle")` gives `town`, `bridge`, `castle`. After `forget(whole(bridge))` the same question gives `town`, `ford`, `castle`: nobody has to tell the graph. A link leads one way only. For both ways write a rule: `path(A, B, C) :- road(A, B, C).` and `path(B, A, C) :- road(A, B, C).`

**From scripts.** `link("path", "me", "Old Mill", 2)` makes the graph `path` and the link in it, `unlink("path", "me", "Old Mill")` takes it away. A relation of the rules is changed with `know` and `forget`, not with `link`.

| ThrustScript; Lua with `self:` in front, Rust with `me.` | C#, with `me.` | Blocks and nodes, group *Rules* | Gives |
| --- | --- | --- | --- |
| `way(graph, from, to)` | `Way(graph, from, to)` | fill … with the way in … from … to … | a list of all names on the cheapest way, with both ends. Empty if there is none |
| `way_cost(graph, from, to)` | `WayCost(graph, from, to)` | cost of the way in … | a number, -1 if there is no way. Also a question in minds: `when way_cost(road, me, castle) > 5 { }` |
| `next_on_way(graph, from, to)` | `NextOnWay(graph, from, to)` | next place in … | the name after `from`, an empty text if there is none or if it is there already |
| `reach(graph, from, cost)` | `Reach(graph, from, cost)` | fill … with all that … reaches | a list of all names that cost at most this much, the cheapest first, without `from` |
| `link(graph, from, to, cost)` | `Link(graph, from, to, cost)` | link in … | makes a link or changes its cost. Without a cost it is 1; it may be broken, but not below 0 |
| `unlink(graph, from, to)` | `Unlink(graph, from, to)` | unlink in … | takes the link away |

- Names are read as in rules: `Red Door` is `red_door`, and `me` is the thing of the script. Names of things come back as they are written in the scene, so `walk_to(next_on_way("road", "me", "castle"))` works when the places are things.
- Of two ways with the same cost the same one is always taken.
- Links of scripts are saved with the game, go back with the timeline and stay when the scene changes.
- In Rust `rules.graph("road")?` gives the graph of a relation and `graphs.make("path")`, with `mut graphs: ResMut<Graphs>`, one of your own. Both know `way`, `cost`, `step`, `reach`, `neighbours`, `nearest` and `is_connected`. A graph of your own whose names all have a place, `graph.put("mill", Vec3::ZERO)`, looks towards the goal first. The commands of the table belong to [`Me`](#commands-in-c-and-rust); in Rust `link` always wants the cost.

With 10,000 names and 40,000 links on the test PC one way takes 0.45 ms on average and 1 ms at most, 0.36 ms on average when all names have a place. `reach` takes 0.01 ms for the 20 cost around a name and 1.5 ms for the whole graph. After a change the graph is built anew at the next question, in 1.4 ms; facts of other relations do not cause that.

## Maps by sample

Draw a small tile map the way you like it. The block *map like … with 32 columns, 18 rows, number 1*, or `self:grow_map("Sample", 32, 18, 1)` in Lua, fills the tile map of the thing itself with a new map in which every small place looks like one of the sample: rooms, caves, roads, platforms. Another number gives another map, the same number always the same one. What stands at the border of the sample also stands at the border of the map. In Rust it is `maps::grown(&tiles.map, 32, 18, 1)?`, in C# `game.GrowMap(map, 32, 18, 1)`; both give the text for `Tiles.map`.

It is work for the start of a level: a small map takes some thousandths of a second, one of 256 x 256 up to half a second. Nothing promises that every room can be reached; if that matters, take the next number.

## Tools

- Graph: right click on the name of a number. It holds every step of the last ten seconds and follows the timeline back.
- History: every change by name; a click goes to it.
- Copies in rows: along three axes, with a preview.
- Views: the pin above the scene remembers up to nine for each scene.

## Project files

This is how a new project is arranged. The folders can be renamed and moved in Files, see [Files and right click](#files-and-right-click).

| Folder | What |
| --- | --- |
| `scenes/*.scene.json` | scenes; a script changes them with `level.go("name")` |
| `materials/*.json` | materials; a `Look` names one, all its users change together |
| `scripts/*.thrust`, `.lua`, `.blocks`, `.rs`, `.cs` | parts and systems; new ones start from `templates/scripts` |
| `shaders/*.glsl` | shaders for materials |
| `rules/*.rules` | facts and rules for all scripts |
| `checks/*.rules` | checks of the project, only for the editor |
| `minds/*.mind` | what characters do next |
| `assets`, `prefabs` | models, textures, sounds, saved groups of things |
| `scenes/*.light` | baked light of the scene with the same name |
| `thrust.json` | name, window, picture quality, light, first scene |

The folders `scenes`, `scripts` and `materials` in Files each have a card that creates a new one in the open folder.

## Library

The library tab shows a folder of ready models and textures: `models/<name>/<name>.gltf`, `textures/<name>/albedo.jpg`, `previews/<name>.png`.
By default it is `AssetLibrary` next to the engine; `library` in `~/.thrust/editor.json` changes it. What you take is copied into the project's `assets`.
Prefabs are kept in `prefabs/*.json`. What does not work yet is in [`specs/50-roadmap.md`](../specs/50-roadmap.md).
