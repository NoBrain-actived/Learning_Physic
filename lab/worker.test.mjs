import {test} from 'node:test';
import assert from 'node:assert/strict';
import {extractFinal,redact,compactEvent,responsePhase,clineEnvironment,overOutputLimits} from './worker.mjs';
test('progress distinguishes model responses without exposing their content',()=>{
 assert.equal(responsePhase({type:'agent_event',event:{type:'iteration_start'}}),null);
 assert.equal(responsePhase({type:'agent_event',event:{type:'content_start',contentType:'reasoning',reasoning:'private'}}),'reasoning');
 assert.equal(responsePhase({type:'agent_event',event:{type:'content_start',contentType:'text',text:'private'}}),'generating');
});
test('stream diagnostics discard repeated accumulated text but retain the final result',()=>{
 const partial=compactEvent(JSON.stringify({type:'agent_event',event:{type:'content_start',text:'x',accumulated:'x'.repeat(100000)}}));
 assert.ok(partial.length<200);
 const final=JSON.stringify({type:'run_result',text:'{"ok":true}'});
 assert.equal(extractFinal(compactEvent(final)),'{"ok":true}');
});
test('only accepts the final result, not partial model events',()=>{
 assert.equal(extractFinal('{"type":"agent_event","text":"partial"}\n{"type":"run_result","text":"{\\"ok\\":true}"}\n'),'{"ok":true}');
 assert.throws(()=>extractFinal('{"type":"agent_event","text":"partial"}\n'));
 assert.throws(()=>extractFinal('{"type":"run_result","finishReason":"aborted","text":"{\\"ok\\":true}"}\n'));
});
test('provider credentials never appear in diagnostics',()=>assert.equal(redact('Rejected private-test-key','private-test-key'),'Rejected [REDACTED]'));
test('does not accept output when Cline stopped before completing the task',()=>{
 for(const finishReason of ['max_iterations','mistake_limit','error','aborted']){
  assert.throws(()=>extractFinal(JSON.stringify({type:'run_result',finishReason,text:'{"ok":true}'})));
 }
 assert.throws(()=>extractFinal([
  JSON.stringify({type:'run_result',finishReason:'completed',text:'{"ok":true}'}),
  JSON.stringify({type:'run_result',finishReason:'max_iterations',text:'{"partial":true}'})
 ].join('\n')));
 assert.throws(()=>extractFinal([
  JSON.stringify({type:'run_result',finishReason:'completed',text:'{"ok":true}'}),
  '{"type":"run_result","finishReason":"completed","text":"{"'
 ].join('\n')));
});
test('Cline inherits no provider credentials and receives isolated paths',()=>{
 const env=clineEnvironment({
  PATH:'system-path',OPENAI_API_KEY:'openai-test-key',AWS_SECRET_ACCESS_KEY:'aws-test-secret',
  GOOGLE_APPLICATION_CREDENTIALS:'private-creds.json',XINGCHI_API_KEY:'xingchi-test-key',
  ANALYZE_API_KEY:'slot-test-key',CLINE_DIR:'shared-config',CLINE_DATA_DIR:'shared-data'
 },{configDir:'job/config',dataDir:'job/data',logPath:'job/cline.log'});
 assert.deepEqual(env,{PATH:'system-path',CLINE_DIR:'job/config',CLINE_DATA_DIR:'job/data',CLINE_SESSION_BACKEND_MODE:'local',CLINE_LOG_PATH:'job/cline.log',DO_NOT_TRACK:'1'});
});
test('output bounds abort oversized stream buffers',()=>{
 assert.equal(overOutputLimits('x'.repeat(2_000_001),'',''),true);
 assert.equal(overOutputLimits('','x'.repeat(400_001),''),true);
 assert.equal(overOutputLimits('','','x'.repeat(200_001)),true);
 assert.equal(overOutputLimits('small','line','small'),false);
});
