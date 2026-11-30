"""Run a fuSHion design script inside Blender (background mode).

blender --background --factory-startup --python-exit-code 1 --python run_design.py
with FUSHION_DESIGN (the script), FUSHION_OUT (output folder) and optionally FUSHION_SOURCE
(the picture, for the overlay). Errors are written to FUSHION_OUT/error.txt for the designer.
"""
import os
import sys
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy  # noqa: E402

out = os.environ["FUSHION_OUT"]
os.makedirs(out, exist_ok=True)
for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob, do_unlink=True)

import fushion_design  # noqa: E402

script = os.environ["FUSHION_DESIGN"]
try:
    with open(script) as fh:
        code = compile(fh.read(), "design.py", "exec")
    exec(code, {"__name__": "__main__", "__file__": "design.py"})
    fushion_design.finish()
except Exception as e:  # report to the designer, not a Blender crash dump
    tb = traceback.extract_tb(e.__traceback__)
    lines = [f"  design.py line {f.lineno}: {f.line}" for f in tb if f.filename == "design.py"]
    kind = "Design error" if isinstance(e, fushion_design.DesignError) else type(e).__name__
    msg = f"{kind}: {e}\n" + "\n".join(lines[-3:])
    if not lines:
        msg += "\n" + "".join(traceback.format_exception(e))[-1500:]
    with open(os.path.join(out, "error.txt"), "w") as fh:
        fh.write(msg)
    print(msg, file=sys.stderr)
    sys.exit(1)
