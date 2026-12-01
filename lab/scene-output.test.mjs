import {test} from 'node:test';
import assert from 'node:assert/strict';
import {normalizeSceneOutput} from './scene-output.mjs';
test('removes a single extra object closer before an array closer',()=>{
 const raw='{"frames":[{"t":12,"label":"} ]"}}]}';
 assert.deepEqual(JSON.parse(normalizeSceneOutput(raw)),{frames:[{t:12,label:'} ]'}]});
});
test('valid JSON stays unchanged and incomplete output is never completed',()=>{
 const good='{"frames":[{"t":12}]}';
 assert.equal(normalizeSceneOutput(good),good);
 for(const bad of ['{"frames":[{"t":12}', '{"x": 1+2}', '{"a":[1,]}'])assert.equal(normalizeSceneOutput(bad),bad);
});
