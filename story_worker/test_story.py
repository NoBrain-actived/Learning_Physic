import tempfile
import unittest
from unittest.mock import patch
from pathlib import Path

from core import validate_story, validate_edit, safe_id, public_settings, save_settings, story_schema, write, read


def sample():
    return {"title": "Chuyến tàu", "characters": [{"id": "captain", "name": "Thuyền trưởng", "description": "Vietnamese captain in blue uniform"}],
            "scenes": [{"id": f"s{i}", "title": "Ra khơi", "seconds": 6, "speaker": "captain", "visualPrompt": "Colorful paper cut cargo ship on calm sea, no text", "dialogue": "Chúng ta cùng quan sát con tàu nhé?", "factQuotes": ["18 km/h"]} for i in range(1, 6)]}


class Contracts(unittest.TestCase):
    def test_story_keeps_source_and_duration(self):
        self.assertEqual(sum(s['seconds'] for s in validate_story(sample(), 'Tàu chạy 18 km/h.')['scenes']), 30)

    def test_rejects_invented_number_and_false_quote(self):
        s = sample(); s['scenes'][0]['dialogue'] = 'Tàu chạy 999 km/h.'
        with self.assertRaises(ValueError): validate_story(s, 'Tàu chạy 18 km/h.')
        s = sample(); s['scenes'][0]['factQuotes'] = ['36 km/h']
        with self.assertRaises(ValueError): validate_story(s, 'Tàu chạy 18 km/h.')

    def test_question_and_character_required(self):
        s = sample(); s['scenes'][-1]['dialogue'] = 'Kết thúc.'
        with self.assertRaises(ValueError): validate_story(s, 'Tàu chạy 18 km/h.')
        s = sample(); s['scenes'][0]['speaker'] = 'unknown'
        with self.assertRaises(ValueError): validate_story(s, 'Tàu chạy 18 km/h.')

    def test_no_path_traversal_or_invalid_edit(self):
        for name in ['../foo', 'a/b', 'a\\b', '.', '']:
            with self.assertRaises(ValueError): safe_id(name)
        for edit in [{'speed': 0}, {'volume': 99}, {'start': -1}, {'end': 5, 'start': 6}]:
            with self.assertRaises(ValueError): validate_edit(edit, 10)

    def test_key_preservation_mask_and_clear(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / 'settings.json'
            save_settings(p, {'image': {'mode': 'api', 'url': 'https://example.com/v1', 'model': 'foo', 'key': 'secret'}})
            save_settings(p, {'image': {'key': '', 'model': 'bar'}})
            public = public_settings(p)
            self.assertTrue(public['image']['hasKey'])
            self.assertNotIn('secret', str(public))
            save_settings(p, {'image': {'clearKey': True}})
            self.assertFalse(public_settings(p)['image']['hasKey'])

    def test_gemini_video_protocol_is_saved_without_exposing_key(self):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'settings.json'
            try:
                public=save_settings(path,{'video':{
                    'mode':'api','url':'https://generativelanguage.googleapis.com/v1beta',
                    'model':'gemini-omni-1.2-flash','protocol':'gemini-interactions','key':'gemini-secret',
                }})
            except ValueError as exc:self.fail(f'Gemini video protocol was rejected: {exc}')
            self.assertEqual(public['video']['protocol'],'gemini-interactions')
            self.assertTrue(public['video']['hasKey'])
            self.assertNotIn('gemini-secret',str(public))

    def test_safe_draft_remains_editable_but_cannot_render(self):
        s=sample(); s['scenes'][0]['factQuotes']=['v = 36 km/h']
        self.assertEqual(validate_story(s,'Tàu chạy 18 km/h.',draft=True),s)
        with self.assertRaises(ValueError): validate_story(s,'Tàu chạy 18 km/h.')

    def test_schema_prevents_fabricated_source_quotes(self):
        schema=story_schema('Tàu chạy 18 km/h. Sau đó tăng tốc.')
        quotes=schema['properties']['scenes']['items']['properties']['factQuotes']['items']['enum']
        self.assertEqual(quotes,['Tàu chạy 18 km/h.','Sau đó tăng tốc.'])

    def test_atomic_write_tolerates_windows_reader_sharing_lock(self):
        import os
        real_replace=os.replace;calls=[]
        def replace(src,dst):
            calls.append(dst)
            if len(calls)==1:raise PermissionError('Windows reader has not released file')
            return real_replace(src,dst)
        with tempfile.TemporaryDirectory() as d,patch('core.os.replace',side_effect=replace):
            path=Path(d)/'state.json';write(path,{'status':'running'})
            self.assertEqual(read(path),{'status':'running'});self.assertEqual(len(calls),2)


if __name__ == '__main__': unittest.main()
