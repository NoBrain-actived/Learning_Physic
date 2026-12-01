import {readFile,mkdir,writeFile,chmod} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {resolve,dirname,join} from 'node:path';

export const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export const runtime=join(root,'.lab-runtime');
export const configDir=join(runtime,'cline-config');
export const dataDir=join(configDir,'data');
export const cli=join(root,'tools/cline-runtime/node_modules/cline/bin/cline');
export function jobConfigPaths(jobDir){const configDir=join(jobDir,'config');return {configDir,dataDir:join(configDir,'data')};}
const credentialEnvironmentName=/(?:^|_)(?:API_?KEY|ACCESS_?KEY|SECRET(?:_ACCESS)?_?KEY|PRIVATE_?KEY|SIGNING_?KEY|TOKEN|AUTH(?:ORIZATION)?|PASSWORD|CREDENTIALS?)(?:_|$)/i;
export function withoutCredentialEnvironment(source){
 const env={};
 for(const [name,value] of Object.entries(source)){
  if(credentialEnvironmentName.test(name)||['CLINE_BIN_PATH','NODE_OPTIONS','NODE_PATH'].includes(name))continue;
  env[name]=value;
 }
 return env;
}
export function parseEnv(text){
 const out={};for(const line of text.split(/\r?\n/)){const match=line.match(/^\s*([A-Z_]+)\s*=\s*(.*?)\s*$/);if(match)out[match[1]]=match[2].replace(/^(["'])(.*)\1$/,'$2');}return out;
}
export function providerProfile(s){
 if(!s.XINGCHI_API_KEY)throw Error('Set XINGCHI_API_KEY in .env.xingchi.');
 const url=new URL(s.XINGCHI_BASE_URL||'https://api.xingchiapi.com/v1');
 if(url.origin!=='https://api.xingchiapi.com'||url.pathname!=='/v1')throw Error('This isolated profile only permits https://api.xingchiapi.com/v1.');
 const effort=s.XINGCHI_REASONING_EFFORT??'xhigh';
 if(!['none','low','medium','high','xhigh'].includes(effort))throw Error('Unsupported Cline reasoning effort.');
 return {version:1,lastUsedProvider:'openai-compatible',modes:{},providers:{'openai-compatible':{
  settings:{provider:'openai-compatible',client:'openai',protocol:'openai-responses',apiKey:s.XINGCHI_API_KEY,model:s.XINGCHI_MODEL||'gpt-6.1-sol',baseUrl:url.href,maxTokens:16384,contextWindow:128000,timeout:Math.min(600,Math.max(15,Number(s.XINGCHI_TIMEOUT_SECONDS)||180))*1000,reasoning:{enabled:effort!=='none',effort}},
  updatedAt:new Date().toISOString(),tokenSource:'manual'
 }}};
}
export function toolPolicy(names){return {telemetryOptOut:true,autoUpdateEnabled:false,compactionEnabled:false,toolAutoApprove:false,disabledTools:[...new Set(names)].filter(name=>name!=='submit_and_exit'),tools:{web_search:{enabled:false}}};}
export async function prepare(overrides,paths={}){
 if(!overrides){
  let active={};try{active=parseEnv(await readFile(join(root,'.env'),'utf8'));}catch(error){if(error.code!=='ENOENT')throw error;}
  if(['true','1'].includes(active.AI_PIPELINE_ENABLED))throw Error('Three-slot mode requires explicit slot credentials; legacy .env.xingchi is not loaded.');
 }
 const settings=overrides??parseEnv(await readFile(join(root,'.env.xingchi'),'utf8'));
 const profile=providerProfile(settings);
 const selectedConfigDir=paths.configDir??configDir;
 const selectedDataDir=paths.dataDir??join(selectedConfigDir,'data');
 const {ALL_DEFAULT_TOOL_NAMES,TEAM_TOOL_NAMES=[],getCoreBuiltinToolCatalog}=await import('../tools/cline-runtime/node_modules/@cline/core/dist/index.js');
 await mkdir(join(selectedDataDir,'settings'),{recursive:true,mode:0o700});await mkdir(join(runtime,'empty-hooks'),{recursive:true});
 const catalog=getCoreBuiltinToolCatalog();
 const policy=toolPolicy([...ALL_DEFAULT_TOOL_NAMES,...TEAM_TOOL_NAMES,...catalog.flatMap(t=>[t.id,...t.headlessToolNames])]);
 for(const [name,value] of [['providers.json',profile],['global-settings.json',policy],['cline_mcp_settings.json',{mcpServers:{}}]]){
  const path=join(selectedDataDir,'settings',name);
  await writeFile(path,JSON.stringify(value,null,2),{mode:0o600});
  await chmod(path,0o600);
 }
 return {settings,profile,policy,configDir:selectedConfigDir,dataDir:selectedDataDir};
}
