"""Start only the pinned local bridge in a factory-startup, isolated GUI process."""
import importlib.util
import os
from pathlib import Path
import sys

import bpy

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / '.lab-runtime' / 'blender-mcp-source'
# requests and its dependencies are pure Python. Do not add the whole 3.11 venv
# (compiled extensions there are incompatible with Blender's bundled Python).
site = SOURCE / '.venv' / 'Lib' / 'site-packages'
for package in ('requests', 'urllib3', 'idna', 'certifi', 'charset_normalizer'):
    if not (site / package).is_dir():
        raise RuntimeError('Missing isolated dependency: ' + package)
pure_site = ROOT / '.lab-runtime' / 'blender-profile' / 'python-pure'
pure_site.mkdir(parents=True, exist_ok=True)
import shutil
for package in ('requests', 'urllib3', 'idna', 'certifi', 'charset_normalizer'):
    target = pure_site / package
    if not target.exists():
        shutil.copytree(site / package, target, ignore=shutil.ignore_patterns('*.pyd', '__pycache__'))
sys.path.insert(0, str(pure_site))
os.environ['BLENDER_MCP_DISABLE_TELEMETRY'] = '1'
os.environ['BLENDERMCP_NO_UPDATE_CHECK'] = '1'
spec = importlib.util.spec_from_file_location('physics_lab_blender_addon', SOURCE / 'addon.py')
addon = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = addon
spec.loader.exec_module(addon)
# The dispatch table reads these optional integrations unconditionally. Define
# only disabled in-memory flags; no add-on registration or preferences writes.
for name in ('polyhaven', 'hyper3d', 'sketchfab', 'polypizza', 'hunyuan3d'):
    setattr(bpy.types.Scene, 'blendermcp_use_' + name, bpy.props.BoolProperty(default=False))
# Never register the add-on: this server does not need UI properties or saved
# preferences, and registration schedules an update checker.
server = addon.BlenderMCPServer(host='127.0.0.1', port=9877)
server.start()
if not server.running:
    raise RuntimeError('Could not start isolated Blender MCP listener')
bpy.app.driver_namespace['physics_lab_mcp_server'] = server
bpy.context.scene['physicsLabProfile'] = str(ROOT)
print('PHYSICS_LAB_BLENDER_READY 127.0.0.1:9877', flush=True)
