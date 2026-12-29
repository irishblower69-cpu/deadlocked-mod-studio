# Deadlocked Mod Studio

One Windows app to look at, change and test the characters, weapons, buildings, textures, sounds and
code mods of the Ratchet: Deadlocked PC port. Early and unofficial.

**No game files are in here.** Mod Studio works on the levels that the game's build takes from your own disc.

## What you need

| Program | For | Needed? |
|---|---|---|
| Windows 10 or 11, 64-bit | | yes |
| [The game's build](https://github.com/irishblower69-cpu/deadlocked-beta-1.40), set up from your own disc | the levels, and playing | yes |
| Python 3 | runs the game's own tools | yes |
| LLVM (clang) and the C++ build tools | code mods and the live link | only for those |
| Blender 3.6 or newer | remodeling | only for that |
| Rust and the C++ build tools | building Mod Studio from this source | not with the ready-made download |

**`Get dependencies.cmd`** lists all of these and offers to download each missing one. It asks before each
download, and gets them through winget from their makers. Nothing else is downloaded.
`"Get dependencies.cmd" -Check` only lists. The same window opens from Mod Studio: Settings, *Install what is missing*.

## Start it

1. Get the ready-made zip from [Releases](https://github.com/irishblower69-cpu/deadlocked-mod-studio/releases)
   and unpack it anywhere. Or build it: download this source, run `Get dependencies.cmd`, then `Build.cmd`.
2. Run `Deadlocked Mod Studio.exe`. Windows may warn about it, because it is not signed.
3. It finds the game when its folder is beside Mod Studio's, or around it. If not: Settings, *Choose the game folder*,
   the one with `Play Deadlocked.cmd` in it.
4. Settings, *Check this PC*.

It is portable: it installs nothing, writes no registry keys, and keeps your settings and projects in its own folder.
Your packs go in the game's `mods` folder. Builds with a `DeadRAC-merged` folder and with an `OpenRAC-merged` folder both work.

## Guides

- [How to mod a weapon.txt](How%20to%20mod%20a%20weapon.txt): from copying it out to seeing it in Ratchet's hand
- The *How to use* tab: every tab of the app
- [What the 3D viewer does.txt](What%20the%203D%20viewer%20does.txt)
- [What the in-game render tool does.txt](What%20the%20in-game%20render%20tool%20does.txt): the game's own debug menu

## Not tested yet

- The Blender add-on and its buttons have not been run in Blender.
- Only the US version of the game is supported.

## Sharing mods

A model you only stretched, or a texture you only recolored, still holds the game's own art. Share what you made yourself.

## Licence

GPL-3.0, see [LICENSE](LICENSE). Not connected to Sony or Insomniac Games.
