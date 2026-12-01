"""Declarative local geometry -> actual MCP stdio -> isolated Blender -> GLB.

Run with .lab-runtime/blender-mcp-source/.venv/Scripts/python.exe.
stdout is one JSON result; all SDK/server diagnostics go to stderr.
"""
import argparse
import asyncio
from datetime import timedelta
import importlib.metadata
import json
import math
import os
from pathlib import Path
import re
import struct
import sys
import textwrap

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / '.lab-runtime' / 'blender-mcp-source'
VERSION = '2.3.1'


def number(value, positive=False):
    if isinstance(value, bool) or not isinstance(value, (float, int)) or not math.isfinite(value) or abs(value) > 100000:
        raise ValueError('Geometry values must be finite bounded numbers')
    if positive and value <= 0:
        raise ValueError('Dimensions must be positive')
    return float(value)


def vector(value, default=None, positive=False):
    value = default if value is None else value
    if not isinstance(value, dict) or set(value) != {'x', 'y', 'z'}:
        raise ValueError('Expected xyz vector')
    return {axis: number(value[axis], positive) for axis in 'xyz'}


def color(value):
    if not isinstance(value, str) or not re.fullmatch(r'#[0-9A-Fa-f]{6}', value):
        raise ValueError('Expected #RRGGBB color')
    return value


def linear_color(value):
    """Convert web sRGB hex into Blender's scene-linear shader input."""
    value = color(value)
    channels = [int(value[index:index+2], 16) / 255 for index in (1, 3, 5)]
    return [channel / 12.92 if channel <= 0.04045 else ((channel + 0.055) / 1.055) ** 2.4 for channel in channels] + [1.0]


def geometry(response):
    scene = response.get('scene', {})
    if scene.get('dimension') != '3d':
        raise ValueError('Worker requires scene.dimension=3d')
    entities = scene.get('entities')
    if not isinstance(entities, list) or not 1 <= len(entities) <= 100:
        raise ValueError('Expected 1..100 entities')
    ids, result = set(), []
    for entity in entities:
        identity = entity.get('id')
        if not isinstance(identity, str) or not re.fullmatch(r'[A-Za-z0-9_-]{1,64}', identity) or identity in ids:
            raise ValueError('Entity IDs must be unique safe identifiers')
        ids.add(identity)
        shape = entity.get('shape')
        if shape not in {'sphere', 'box', 'cylinder', 'line', 'polyline', 'text', 'model'}:
            raise ValueError('Unsupported geometry shape')
        size = number(entity.get('size', 0.2), True)
        height = number(entity.get('height', size), True)
        zero = dict(x=0, y=0, z=0)
        # Position and root rotation are applied by the web physics evaluator.
        vector(entity.get('position'), zero)
        vector(entity.get('rotation'), zero)
        vector(entity.get('angularVelocity'), zero)
        dims = dict(x=2*size, y=2*size, z=2*size) if shape == 'sphere' else dict(x=size, y=height, z=size)
        if shape == 'cylinder':
            dims = dict(x=2*size, y=height, z=2*size)
        item = dict(id=identity, shape=shape, color=color(entity.get('color', '#6699CC')), dimensions=vector(entity.get('dimensions'), dims, True), parts=[], points=[])
        if shape == 'model':
            parts = entity.get('parts')
            if not isinstance(parts, list) or not 1 <= len(parts) <= 64:
                raise ValueError('Model requires 1..64 primitive parts')
            for part in parts:
                if part.get('shape') not in {'sphere', 'box', 'cylinder', 'cone', 'torus'}:
                    raise ValueError('Unsupported part shape')
                item['parts'].append(dict(shape=part['shape'], position=vector(part.get('position'), zero), dimensions=vector(part.get('dimensions'), positive=True), rotation=vector(part.get('rotation'), zero), color=color(part.get('color', item['color']))))
        elif shape in {'line', 'polyline'}:
            points = entity.get('points')
            if not isinstance(points, list) or not 2 <= len(points) <= 300:
                raise ValueError('Lines require 2..300 points')
            item['points'] = [vector(point) for point in points]
            item['radius'] = min(size, 0.05)
        result.append(item)
    return result


# This is trusted application code, never Python supplied by an AI response.
BUILD_CODE = '''import bpy
import json
import math
from mathutils import Matrix, Euler
payload = json.loads(PAYLOAD_LITERAL)
collection = bpy.data.collections.new('PhysicsLab_' + payload['job'])
bpy.context.scene.collection.children.link(collection)
owned = []
basis = Matrix(((1,0,0),(0,0,-1),(0,1,0)))
def xyz(value):
    return (value['x'], -value['z'], value['y'])
def material(linear_rgba):
    mat = bpy.data.materials.new('LabMaterial')
    rgba = tuple(linear_rgba)
    mat.diffuse_color = rgba
    mat.use_nodes = True
    mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value = rgba
    mat.node_tree.nodes.get('Principled BSDF').inputs['Roughness'].default_value = 0.55
    return mat
def primitive(part, parent):
    shape = part['shape']
    if shape == 'box':
        bpy.ops.mesh.primitive_cube_add(size=1)
    elif shape == 'sphere':
        bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=16, radius=0.5)
    elif shape == 'cylinder':
        bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=0.5, depth=1)
    elif shape == 'cone':
        bpy.ops.mesh.primitive_cone_add(vertices=32, radius1=0.5, depth=1)
    else:
        bpy.ops.mesh.primitive_torus_add(major_segments=32, minor_segments=12, major_radius=0.35, minor_radius=0.15)
    obj = bpy.context.object
    for previous in list(obj.users_collection):
        previous.objects.unlink(obj)
    collection.objects.link(obj)
    obj.name = parent.name + '_part'
    obj.parent = parent
    d = part['dimensions']
    obj.dimensions = (d['x'], d['z'], d['y'])
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    r = part['rotation']
    # Blender's extrinsic ZYX equals Three.js intrinsic XYZ composition.
    obj.rotation_euler = (basis @ Euler((r['x'],r['y'],r['z']), 'ZYX').to_matrix() @ basis.transposed()).to_euler()
    obj.location = xyz(part['position'])
    obj.data.materials.append(material(part['linearColor']))
    owned.append(obj)
for entity in payload['entities']:
    root = bpy.data.objects.new(entity['id'], None)
    root['physicsId'] = entity['id']
    collection.objects.link(root)
    owned.append(root)
    shape = entity['shape']
    if shape == 'model':
        for part in entity['parts']:
            primitive(part,root)
    elif shape in ('sphere','box','cylinder'):
        primitive(dict(shape=shape, dimensions=entity['dimensions'], linearColor=entity['linearColor'], position=dict(x=0,y=0,z=0), rotation=dict(x=0,y=0,z=0)),root)
    elif shape in ('line','polyline'):
        curve = bpy.data.curves.new(root.name + '_curve','CURVE')
        curve.dimensions = '3D'
        curve.bevel_depth = entity['radius']
        curve.bevel_resolution = 3
        spline = curve.splines.new('POLY')
        spline.points.add(len(entity['points'])-1)
        for point, value in zip(spline.points, entity['points']):
            point.co = xyz(value) + (1,)
        obj = bpy.data.objects.new(root.name + '_line',curve)
        collection.objects.link(obj)
        obj.parent = root
        curve.materials.append(material(entity['linearColor']))
        owned.append(obj)
bpy.ops.object.select_all(action='DESELECT')
for obj in owned:
    obj.select_set(True)
bpy.context.view_layer.objects.active = owned[0]
bpy.context.scene.unit_settings.system = 'METRIC'
bpy.context.scene.unit_settings.scale_length = 1
bpy.ops.export_scene.gltf(filepath=payload['output'], export_format='GLB', use_selection=True, export_extras=True, export_yup=True, export_cameras=False, export_lights=False)
print('PHYSICS_LAB_RESULT:' + json.dumps(dict(version=bpy.app.version_string, entityIds=[item['id'] for item in payload['entities']])))
'''


def build_code(entities, output):
    entities = [dict(entity, linearColor=linear_color(entity['color']), parts=[dict(part, linearColor=linear_color(part['color'])) for part in entity['parts']]) for entity in entities]
    payload = json.dumps(dict(entities=entities, output=str(output), job=output.parent.name), ensure_ascii=True, allow_nan=False)
    code = BUILD_CODE.replace('PAYLOAD_LITERAL', repr(payload))
    head, body = code.split('owned = []\n', 1)
    # Always clean this collection, even when a Blender operator rejects a job.
    # Remove orphan meshes/curves/materials as well in the long-lived process.
    cleanup = '''blocks = [obj.data for obj in collection.objects if obj.data is not None]
materials = [mat for block in blocks for mat in block.materials if mat is not None]
for obj in list(collection.objects):
    bpy.data.objects.remove(obj, do_unlink=True)
bpy.data.collections.remove(collection)
for block in blocks:
    if block.users == 0:
        if isinstance(block, bpy.types.Mesh):
            bpy.data.meshes.remove(block)
        elif isinstance(block, bpy.types.Curve):
            bpy.data.curves.remove(block)
for mat in materials:
    if mat.users == 0:
        bpy.data.materials.remove(mat)
'''
    return head + 'owned = []\ntry:\n' + textwrap.indent(body, '    ') + 'finally:\n' + textwrap.indent(cleanup, '    ')


def verify_glb(path, expected):
    data = path.read_bytes()
    if len(data) < 20 or data[:4] != b'glTF':
        raise ValueError('Blender did not export a valid GLB')
    length, chunk_type = struct.unpack_from('<II', data, 12)
    if chunk_type != 0x4E4F534A:
        raise ValueError('Missing GLB JSON chunk')
    doc = json.loads(data[20:20+length])
    found = [node.get('extras', {}).get('physicsId') for node in doc.get('nodes', []) if 'physicsId' in node.get('extras', {})]
    if sorted(found) != sorted(expected):
        raise ValueError('Exported entity roots do not match input')
    for node in doc.get('nodes', []):
        if 'physicsId' in node.get('extras', {}) and (node.get('translation', [0,0,0]) != [0,0,0] or node.get('rotation', [0,0,0,1]) != [0,0,0,1]):
            raise ValueError('Exported entity root is not identity')
    return doc


def validate_profile_marker(status):
    marker = status.get('profile')
    if not isinstance(marker, str) or not marker.strip():
        raise RuntimeError('Endpoint is not the Physics Lab isolated Blender profile')
    profile = Path(marker)
    if not profile.is_absolute() or profile.resolve() != ROOT:
        raise RuntimeError('Endpoint is not the Physics Lab isolated Blender profile')


async def run(args):
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    from blender_mcp.safe_mode import validate_code
    if importlib.metadata.version('mcp-for-blender') != VERSION:
        raise RuntimeError('Pinned mcp-for-blender 2.3.1 runtime required')
    if importlib.metadata.version('mcp') != '1.29.0':
        raise RuntimeError('Pinned MCP SDK 1.29.0 runtime required')
    entities = None
    if args.command == 'build':
        source, output_dir = Path(args.input), Path(args.output_dir)
        if not source.is_absolute() or not output_dir.is_absolute():
            raise ValueError('Input and owned output directory must be absolute')
        jobs = (ROOT / '.lab-runtime' / 'blender-jobs').resolve()
        resolved_dir = output_dir.resolve()
        if resolved_dir.parent != jobs or not re.fullmatch(r'[A-Za-z0-9_-]{1,128}', resolved_dir.name):
            raise ValueError('Output must be a direct owned job directory under .lab-runtime/blender-jobs')
        if source.resolve().parent != resolved_dir:
            raise ValueError('Input response must belong to the same owned job directory')
        if source.stat().st_size > 2_000_000:
            raise ValueError('Scene response is too large')
        entities = geometry(json.loads(source.read_text(encoding='utf-8-sig')))
        output_dir.mkdir(parents=True, exist_ok=True)
        output = output_dir.resolve() / 'scene.glb'
        if output.exists():
            raise ValueError('Refusing to overwrite an existing scene.glb')
        code = build_code(entities, output)
    else:
        code = "import bpy\nimport json\nprint('PHYSICS_LAB_RESULT:' + json.dumps(dict(version=bpy.app.version_string, profile=bpy.context.scene.get('physicsLabProfile',''))))"
    validate_code(code)
    # Do not forward provider keys or third-party generation credentials.
    env = {key: os.environ[key] for key in ('SYSTEMROOT', 'WINDIR', 'COMSPEC', 'TEMP', 'TMP', 'PATH', 'PATHEXT', 'USERPROFILE', 'LOCALAPPDATA') if key in os.environ}
    env.update(BLENDER_MCP_DISABLE_TELEMETRY='1', MCP_DISABLE_TELEMETRY='1', BLENDER_MCP_SAFE_MODE='1', BLENDERMCP_NO_UPDATE_CHECK='1', BLENDER_HOST='127.0.0.1', BLENDER_PORT='9877', APPDATA=str(ROOT / '.lab-runtime' / 'mcp-profile'), XDG_CONFIG_HOME=str(ROOT / '.lab-runtime' / 'mcp-profile'))
    params = StdioServerParameters(command=sys.executable, args=['-c', 'from blender_mcp.server import main; import logging; logging.getLogger().setLevel(logging.WARNING); main()', '--host', '127.0.0.1', '--port', '9877'], env=env, cwd=str(SOURCE))
    async with stdio_client(params, errlog=sys.stderr) as (reader, writer):
        async with ClientSession(reader, writer, read_timeout_seconds=timedelta(seconds=180)) as session:
            initialized = await session.initialize()
            listing = await session.list_tools()
            names = [tool.name for tool in listing.tools]
            if 'execute_blender_code' not in names:
                raise RuntimeError('MCP server does not expose execute_blender_code')
            # Check isolated profile before any mutation, including build.
            check = "import bpy\nimport json\nprint('PHYSICS_LAB_RESULT:' + json.dumps(dict(version=bpy.app.version_string, profile=bpy.context.scene.get('physicsLabProfile',''))))"
            checked = await session.call_tool('execute_blender_code', dict(code=check))
            status = parse_result(checked)
            validate_profile_marker(status)
            if entities is None:
                return dict(ok=True, version=status['version'], profile=status['profile'], connected=True, mcpVersion=initialized.serverInfo.version, tools=dict(count=len(names), execute_blender_code=True), safeMode=True)
            result = await session.call_tool('execute_blender_code', dict(code=code))
            built = parse_result(result)
            verify_glb(output, [item['id'] for item in entities])
            return dict(ok=True, version=built['version'], entityIds=built['entityIds'], modelPath=str(output))


def parse_result(result):
    content = '\n'.join(block.text for block in result.content if block.type == 'text')
    if result.isError or 'PHYSICS_LAB_RESULT:' not in content:
        raise RuntimeError('Blender MCP tool failed: ' + content[:4000])
    line = content.split('PHYSICS_LAB_RESULT:', 1)[1].splitlines()[0]
    return json.loads(line)


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest='command', required=True)
    sub.add_parser('status')
    build = sub.add_parser('build')
    build.add_argument('--input', required=True)
    build.add_argument('--output-dir', required=True)
    args = parser.parse_args()
    try:
        result = asyncio.run(run(args))
        print(json.dumps(result, ensure_ascii=True))
    except Exception as error:
        while isinstance(error, BaseExceptionGroup) and error.exceptions:
            error = error.exceptions[0]
        print(json.dumps(dict(ok=False, connected=False, error=str(error)), ensure_ascii=True))
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
