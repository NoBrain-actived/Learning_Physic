import {expect,test} from 'vitest';
import {readableLabelColor} from './labels';

test('keeps bright AI colors and replaces unreadable dark text on the canvas',()=>{
  expect(readableLabelColor('#FFFFFF')).toBe('#FFFFFF');
  expect(readableLabelColor('#52D6D3')).toBe('#52D6D3');
  expect(readableLabelColor('#222222')).toBe('#DBEAF2');
  expect(readableLabelColor('#07131F')).toBe('#DBEAF2');
});
