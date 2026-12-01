import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,readFile,rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {toolPolicy,providerProfile,parseEnv,jobConfigPaths,prepare,withoutCredentialEnvironment} from './config.mjs';

test('only final submission can be enabled',()=>{
 const policy=toolPolicy(['read_files','run_commands','editor','submit_and_exit','spawn_agent']);
 assert.deepEqual(policy.disabledTools,['read_files','run_commands','editor','spawn_agent']);
 assert.equal(policy.telemetryOptOut,true);
 assert.equal(policy.autoUpdateEnabled,false);
});
test('profile uses Responses and never imports another provider',()=>{
 const settings=parseEnv('XINGCHI_API_KEY=private-test\nXINGCHI_BASE_URL=https://api.xingchiapi.com/v1\nXINGCHI_MODEL=gpt-6.1-sol\n');
 const profile=providerProfile(settings);
 assert.deepEqual(Object.keys(profile.providers),['openai-compatible']);
 const provider=profile.providers['openai-compatible'].settings;
 assert.equal(provider.protocol,'openai-responses');
 assert.equal(provider.apiKey,'private-test');
 assert.equal(provider.reasoning.effort,'xhigh');
 assert.equal(providerProfile({...settings,XINGCHI_TIMEOUT_SECONDS:'300'}).providers['openai-compatible'].settings.timeout,300000);
 assert.equal(providerProfile({...settings,XINGCHI_TIMEOUT_SECONDS:'600'}).providers['openai-compatible'].settings.timeout,600000);
});
test('explicit slot credentials and effort are independent',()=>{
 const a=providerProfile({XINGCHI_API_KEY:'stage-a',XINGCHI_MODEL:'model-a',XINGCHI_REASONING_EFFORT:'high'}).providers['openai-compatible'].settings;
 const b=providerProfile({XINGCHI_API_KEY:'stage-b',XINGCHI_MODEL:'model-b',XINGCHI_REASONING_EFFORT:'low'}).providers['openai-compatible'].settings;
 assert.equal(a.apiKey,'stage-a');assert.equal(b.apiKey,'stage-b');
 assert.equal(a.reasoning.effort,'high');assert.equal(b.reasoning.effort,'low');
 assert.equal(a.model,'model-a');assert.equal(b.model,'model-b');
});
test('Cline config and data paths are scoped to each job',()=>{
 const first=jobConfigPaths('runtime/jobs/job-a');
 const second=jobConfigPaths('runtime/jobs/job-b');
 assert.equal(first.configDir,join('runtime/jobs/job-a','config'));
 assert.equal(first.dataDir,join(first.configDir,'data'));
 assert.notEqual(first.configDir,second.configDir);
 assert.notEqual(first.dataDir,second.dataDir);
});
test('credential environment filtering recognizes common provider secrets',()=>{
 const env=withoutCredentialEnvironment({
  PATH:'system-path',OPENAI_API_KEY:'openai-secret',AWS_SECRET_ACCESS_KEY:'aws-secret',
   GOOGLE_APPLICATION_CREDENTIALS:'credentials.json',GITHUB_TOKEN:'github-secret',SSH_PRIVATE_KEY:'private-key',
  CLINE_AUTH_TOKEN:'cline-secret',NODE_OPTIONS:'--require preload.js',PUBLIC_SETTING:'kept'
 });
 assert.deepEqual(env,{PATH:'system-path',PUBLIC_SETTING:'kept'});
});
test('concurrent prepares do not overwrite credentials or parent Cline environment',async()=>{
 const parentDir=process.env.CLINE_DIR;
 const temp=await mkdtemp(join(tmpdir(),'xingchi-config-test-'));
 try{
  process.env.CLINE_DIR='parent-config';
  const first=jobConfigPaths(join(temp,'job-a'));
  const second=jobConfigPaths(join(temp,'job-b'));
  const [a,b]=await Promise.all([
   prepare({XINGCHI_API_KEY:'slot-a-secret'},first),
   prepare({XINGCHI_API_KEY:'slot-b-secret'},second)
  ]);
  const aPath=join(a.dataDir,'settings/providers.json');
  const bPath=join(b.dataDir,'settings/providers.json');
  const aProfile=await readFile(aPath,'utf8');
  const bProfile=await readFile(bPath,'utf8');
  assert.ok(aProfile.includes('slot-a-secret'));assert.ok(!aProfile.includes('slot-b-secret'));
  assert.ok(bProfile.includes('slot-b-secret'));assert.ok(!bProfile.includes('slot-a-secret'));
  if(process.platform!=='win32'){
   const {stat}=await import('node:fs/promises');
   assert.equal((await stat(aPath)).mode&0o777,0o600);
   assert.equal((await stat(bPath)).mode&0o777,0o600);
  }
  assert.equal(process.env.CLINE_DIR,'parent-config');
 }finally{
  if(parentDir===undefined)delete process.env.CLINE_DIR;else process.env.CLINE_DIR=parentDir;
  await rm(temp,{recursive:true,force:true});
 }
});
