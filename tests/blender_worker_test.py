"""Offline geometry boundary checks. Live integration is an explicit CLI build."""
import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('blender_worker', ROOT / 'scripts' / 'blender_mcp_worker.py')
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)


class GeometryTests(unittest.TestCase):
    def response(self, **changes):
        entity = dict(id='mass', shape='sphere', size=0.5, height=1, color='#AABBCC')
        entity.update(changes)
        return dict(scene=dict(dimension='3d', entities=[entity]))

    def test_no_code_or_paths_from_response(self):
        result = worker.geometry(self.response(label="'); import os", ignored='D:/secret.blend'))
        self.assertNotIn('label', result[0])
        self.assertNotIn('ignored', result[0])
        self.assertEqual(result[0]['dimensions'], dict(x=1, y=1, z=1))

    def test_nonfinite_and_negative_dimensions_rejected(self):
        for value in (float('nan'), float('inf'), -1, 0):
            with self.assertRaises(ValueError):
                worker.geometry(self.response(dimensions=dict(x=value, y=1, z=1)))

    def test_duplicate_roots_rejected(self):
        response = self.response()
        response['scene']['entities'] *= 2
        with self.assertRaises(ValueError):
            worker.geometry(response)

    def test_code_clears_pinned_safe_mode(self):
        from blender_mcp.safe_mode import validate_code
        result = worker.geometry(self.response())
        validate_code(worker.build_code(result, ROOT / '.lab-runtime' / 'blender-jobs' / 'test' / 'scene.glb'))

    def test_profile_marker_requires_explicit_absolute_lab_path(self):
        for status in ({}, {'profile': ''}, {'profile': ' '}, {'profile': '.'}, {'profile': '..'}, {'profile': None}, {'profile': 7}):
            with self.subTest(status=status), self.assertRaises(RuntimeError):
                worker.validate_profile_marker(status)
        worker.validate_profile_marker({'profile': str(ROOT)})

    def test_srgb_midgray_becomes_linear_shader_color(self):
        self.assertAlmostEqual(worker.linear_color('#808080')[0], 0.2158605001, places=9)
        self.assertEqual(worker.linear_color('#000000'), [0, 0, 0, 1])
        self.assertEqual(worker.linear_color('#FFFFFF'), [1, 1, 1, 1])


if __name__ == '__main__':
    unittest.main()
