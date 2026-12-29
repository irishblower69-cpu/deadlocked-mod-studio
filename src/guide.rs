//! The How to use tab. "# X" is a heading, "A = B" a button and what it does.
pub const TOPICS: [(&str, &str); 13] = [
("Start here", "
Mod Studio changes how Ratchet: Deadlocked looks and sounds on this PC, and helps you test it while the game runs. The game's own files are never changed: your work goes in packs, and a pack can be switched off or removed at any time.
# YOUR FIRST CHANGE, STEP BY STEP
1. My projects tab: press Make the starter example. A copy of Ratchet's helmet opens, nearly twice its size.
2. Turn it with the mouse. Change the sliders if you like: the picture follows at once.
3. Press Save shape, then Put it in the game. Wait for the tick at the bottom.
4. Press Play this level at the top. Ratchet wears the big helmet.
5. To go back: Packs tab, take the tick away beside your pack.
# THE BAR AT THE TOP
Play = Starts the game as your shortcut does.
Play this level = Starts it straight in the level chosen on the tabs.
The coloured dot = Green: linked and playing. Yellow: linked, in a menu. Orange: the game is open but the live link is off. Grey: the game is closed.
# THE LINES AT THE BOTTOM
Every tool writes there what it did. When something is refused, the reason is in those lines. Drag the edge above them to see more.
# WHAT THE GAME CANNOT DO
No new weapon or skin slots: a new model replaces one that is there. No new levels, and no moving a level's scenery. These are limits of the game, so there are no buttons for them.
"),
("Models", "
Looks at every character, object, building and plant of the game, and changes the shape of your copies.
# FIND A MODEL
Characters and objects / Buildings / Plants = Which kind is listed.
The level box = Each level has its own list.
Search = By class number, or by a name you gave.
Your name for it = The game has only numbers. Type a name once and it shows everywhere in this app.
Some characters are in pieces. Ratchet's body is 9207, his head 247322, his helmet 247324; his eyelids and armour pieces have the numbers between.
# TURN IT AROUND
Left button and drag = Turns the model.
Right button and drag, or Shift and left = Moves the view.
Wheel = Closer or farther. Double click puts it back in the middle.
Fit, Front, Side, Top = Turn the view for you.
# WHAT IS DRAWN
Pictures, Colours, Light = The textures, the colours in the points, and shading.
Wires, Bones, Floor grid = The triangles' edges, the skeleton, and a floor to judge the size.
Ray test = Click the model: a line tells the exact place, how far, how steep, and the name of the picture there.
# MAKE IT YOURS
Make a project = Copies the model out of the game. Only copies can be changed.
Length, Width, Height = Stretch it, measured from its feet.
Puff up = Blows it up like a balloon; below zero makes it thinner.
Only bone = Changes just what hangs on one bone, such as a hand, and lets it grow in its own place. A red cross marks the bone. Use this for a helmet or a head too: without it, the piece also moves away from the body.
The bones stay where they are, so a very long or wide body bends oddly when it moves. Small changes, and changes to one bone, look best.
Save shape = Writes the change in your project.
Undo all = The project gets the game's own shape back. A model from Blender is kept beside it with .off at the end of its name.
Put it in the game = Checks it, adds it to your packs, and a running game shows it at once.
Paint its pictures = Opens the folder with its textures. Paint the .png files, save them under the same name, then press Put it in the game.
# IF IT IS REFUSED
A model must keep the same number of bones. The lines at the bottom name the problem.
Models stand in the pose they are stored in, often with the arms out. That is normal.
"),
("My projects", "
All your copies in one list.
Open = Shows the project on the Models tab with the shape sliders.
Into the game = The same as Put it in the game. Press it again after each change; the pack is replaced, not added twice.
Blender = Opens the model in Blender.
Folder = Shows the files. The model is in mobys (or ties, shrubs, terrain), its pictures in textures.
Make the starter example = Copies Ratchet's helmet and shows it nearly twice as big. Press Save shape, then Put it in the game.
Open the projects folder = To back up a project, or to delete one you no longer want.
Deleting a project does not take it out of the game. Do that on the Packs tab.
"),
("Level maps", "
Shows a whole level and tests places in it.
Ground = What you see in the game.
Collision = What Ratchet really stands on and bumps into. It can differ from the ground.
Sky = The sky's dome.
Click the map = Tests that place: a line shows it, and its X, Y, Z are the game's own.
# WITH THE GAME RUNNING IN THE SAME LEVEL
Send Ratchet here = Puts him on the place you clicked. Click Collision, not Ground, to be sure there is a floor.
Look at Ratchet = Moves this view to where he stands.
Keep this place = Saves it in the list on the Live game tab.
# CHANGE THE GROUND
Make a ground project = Copies the ground so that you can repaint it or edit it in Blender. The collision stays the game's own, so moved ground is only a picture: Ratchet still walks on the old floor.
"),
("Textures", "
Changes the pictures painted on everything.
1. Choose a level and click a picture. To find the right one, use Ray test on a model or map: it tells the name.
2. Change it with the sliders, or press Use another picture.
3. Press Put this picture in the game.
# BUTTONS
Hue = Turns all colours round the colour wheel: red to green, blue and back.
Strength = 0 is grey, 1 as it is, more is louder.
Brightness, Contrast = As on a television.
Start over = The game's own picture again.
Use another picture = Any .png, .jpg, .dds, .tga or .bmp. It may be larger than the original, with the same proportions.
Save a copy to paint = Writes the picture, with your sliders, where you choose. Paint it in any program, then use it here.
Put this picture in the game = Everywhere the same picture is used, in all levels at once. They go together in the pack My pictures.
Take my picture out = The game shows its own again.
A see-through picture must stay see-through in the same places. The menus' and the display's pictures are not in this list.
With the enhanced textures on, the game may show its own sharper picture; yours comes first.
"),
("Sounds", "
Listens to the game's sounds and puts yours in their place.
1. Press Play and collect sounds and play as normal. Each sound the game loads is copied to the list, once.
2. Click a sound to hear it. Give it a name, so that you find it again.
3. Choose my sound: a .wav file. Other kinds must be changed to .wav first.
4. Put my sound in the game, then start the game again. Sounds are read when it starts.
# BUTTONS
Longest first = Off puts the short effects on top.
Look again = Reads the list again; it also grows by itself while the game runs.
Listen, Listen to mine = Compare the two.
Take my sound out = The game plays its own again.
Keep yours about as long as the game's own. A sound that repeats, such as an engine, must be made to repeat without a click.
"),
("Packs", "
Everything of yours that the game shows, in order.
The tick = On or off. Off keeps the pack for later.
Up, Down = When two packs change the same model or picture, the higher one wins.
Remove = Asks once more, then deletes the pack. Your project stays.
Add a pack = A .zip or .dlmod from someone else.
Show it in the game now = Puts the packs together again. The other buttons do this by themselves; use it after you changed files by hand.
Open the packs folder = Where they are kept.
"),
("Share", "
Makes a file that a friend can add.
1. Click the pack.
2. Save as .dlmod, for someone who has Mod Studio; or Save as .zip for the game's own mod tools.
3. Send the file.
Add a .dlmod or .zip = Takes a file from someone else. Each piece is checked. A damaged file, or one with a program in it, is refused.
A model you only stretched still holds the game's own art, which is not yours to publish. Share what you made yourself.
Code mods are never in these files, because they are programs.
"),
("Code mods", "
Small programs that change the rules: more bolts, endless ammo, a higher jump.
The ticks = On or off from the next start. While the game is open, use its own Mods page.
# MAKE ONE
1. Type a name and press New mod from the example. Notepad opens the file; its notes tell what each part does.
2. Change it and save.
3. Close the game and press Build all code mods. A mistake is shown at the bottom with its line number.
4. Tick your mod and press Play.
This needs LLVM (clang). The Settings tab checks that it is there.
"),
("Live game", "
Works on the game while you play. It needs the live link.
Install the live link = Once. Then start the game again; the dot at the top turns yellow, and green in a level.
Read my packs again = The running game loads your models and pictures again.
Set health = Ratchet's health now.
Where I am, Go there = Read his place, or put him on one. A place over a pit lets him fall.
Remember it = Saves the place Ratchet stands on or you typed with a name. Go works while that level is played.
Set weapon = Level and shots of a weapon he already has. He cannot be given one he does not have.
Objects near Ratchet = Pictures of what is around him, nearest first, with the class number to look up on the Models tab.
Place one beside Ratchet = A still copy of the chosen object. It has no life of its own, and it is gone when the level starts again.
Do not use these in online play: the two games would no longer match.
"),
("Blender", "
For real changes to a model, with the free program Blender (blender.org, 3.6 or newer).
1. Install Blender, then Choose Blender if it was not found.
2. Install the add-on. In Blender, press N in the 3D view and open the Deadlocked tab.
3. Open in Blender beside a project.
4. Change the model. Move, add and remove points as you like.
5. Press Send to the game in Blender. The model is checked and a running game shows it.
# RULES THE GAME HAS
Do not add, remove or rename bones.
Each point may hang on at most four bones; the add-on puts that right by itself.
New points must be weighted to a bone, or they stay behind when the character moves.
Keep the materials' names: they join the model to its pictures.
"),
("Settings", "
Choose the game folder = The folder with Play Deadlocked.cmd in it.
Choose blender.exe = If Blender is not in its usual place.
Check this PC = Says what is there and what to install.
Install what is missing = Opens a window that offers Python, LLVM and Blender one by one. Nothing is downloaded before you say yes.
Test the live link = Asks the running game if it hears this app.
"),
("When it goes wrong", "
Nothing changed in the game = Look at the last lines at the bottom. Then Packs: is it ticked, and is another pack above it?
The dot is orange = Close the game. Code mods: tick studio bridge. Play again.
A model is refused = The number of bones changed, or a picture has the wrong shape. The lines say which.
The game stops at the start = Take all ticks away on Packs and Code mods, and put them back one at a time.
A picture did not change = Another picture is used there. Use Ray test to get its name.
My sound is not heard = Start the game again, and check that it is a .wav.
"),
];
