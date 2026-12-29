# The Blender side of Deadlocked Mod Studio: open a project, change the model, send it to the game.
bl_info = {
    "name": "Deadlocked Mod Studio", "author": "Deadlocked Mod Studio", "version": (1, 0, 0), "blender": (3, 6, 0),
    "location": "3D View > Sidebar (N) > Deadlocked", "category": "Import-Export",
    "description": "Opens a Mod Studio project, checks its bone weights and sends the model to the game",
}

import json
import subprocess
from pathlib import Path

import bpy
from bpy.props import StringProperty


def asset_folders(project: Path):
    return [p.parent for p in sorted(project.glob("level_*/*/*/asset.json")) + sorted(project.glob("level_*/terrain/asset.json"))]


def fix_weights(obj) -> int:
    """At most four bones on each point, adding up to 1: what the game can use. Returns the points changed."""
    bones = {g.index for g in obj.vertex_groups}
    changed = 0
    for v in obj.data.vertices:
        held = sorted(((g.weight, g.group) for g in v.groups if g.group in bones and g.weight > 1e-6), reverse=True)
        total = sum(w for w, _ in held[:4])
        if not total or (len(held) <= 4 and abs(total - 1) < 1e-3):
            continue
        for _, group in held[4:]:
            obj.vertex_groups[group].remove([v.index])
        for weight, group in held[:4]:
            obj.vertex_groups[group].add([v.index], weight / total, "REPLACE")
        changed += 1
    return changed


class DEADLOCKED_OT_open(bpy.types.Operator):
    """Open the project's model in this scene"""
    bl_idname = "deadlocked.open_project"
    bl_label = "Open project"

    def execute(self, context):
        project = Path(bpy.path.abspath(context.scene.deadlocked_project))
        folders = asset_folders(project)
        if not folders:
            self.report({"ERROR"}, "Choose a project folder of Mod Studio (it has an export.json in it)")
            return {"CANCELLED"}
        for folder in folders:
            files = sorted((p for p in folder.iterdir() if p.suffix in (".gltf", ".glb")), key=lambda p: p.stat().st_mtime)
            bpy.ops.import_scene.gltf(filepath=str(files[-1]))
        return {"FINISHED"}


class DEADLOCKED_OT_send(bpy.types.Operator):
    """Save the model into the project and put it in the game"""
    bl_idname = "deadlocked.send"
    bl_label = "Send to the game"

    def execute(self, context):
        project = Path(bpy.path.abspath(context.scene.deadlocked_project))
        folders = asset_folders(project)
        if len(folders) != 1:
            self.report({"ERROR"}, "Choose a project folder that holds one model")
            return {"CANCELLED"}
        if context.mode != "OBJECT":
            bpy.ops.object.mode_set(mode="OBJECT")
        fixed = sum(fix_weights(o) for o in context.scene.objects if o.type == "MESH" and o.vertex_groups)
        bpy.ops.export_scene.gltf(filepath=str(folders[0] / "from-blender.glb"), export_format="GLB", export_yup=True,
                                  export_animations=False, export_skins=True, export_attributes=True)
        if fixed:
            self.report({"INFO"}, f"{fixed} points had too many bones or uneven weights: put right")
        place = STUDIO / "deadlocked_mod_studio.json"
        settings = json.loads(place.read_text(encoding="utf-8")) if place.is_file() else None
        if settings is None:
            self.report({"WARNING"}, "Saved. Press 'Put it in the game' in Mod Studio (install the add-on from its Blender tab to do it from here)")
            return {"FINISHED"}
        done = subprocess.run([settings["studio"], "--send", str(project)], capture_output=True, text=True, encoding="utf-8", errors="replace")
        for line in done.stdout.splitlines():
            print("Mod Studio:", line)
        last = (done.stdout.strip().splitlines() or ["Mod Studio did not answer"])[-1]
        self.report({"INFO"} if done.returncode == 0 else {"ERROR"}, last)
        return {"FINISHED"} if done.returncode == 0 else {"CANCELLED"}


class DEADLOCKED_PT_panel(bpy.types.Panel):
    bl_label = "Deadlocked"
    bl_idname = "DEADLOCKED_PT_panel"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Deadlocked"

    def draw(self, context):
        self.layout.prop(context.scene, "deadlocked_project")
        self.layout.operator("deadlocked.open_project")
        self.layout.operator("deadlocked.send")


STUDIO = Path(__file__).resolve().parent
CLASSES = (DEADLOCKED_OT_open, DEADLOCKED_OT_send, DEADLOCKED_PT_panel)


def register():
    bpy.types.Scene.deadlocked_project = StringProperty(name="Project", subtype="DIR_PATH")
    for c in CLASSES:
        bpy.utils.register_class(c)


def unregister():
    for c in reversed(CLASSES):
        bpy.utils.unregister_class(c)
    del bpy.types.Scene.deadlocked_project


if __name__ == "__main__":
    register()
