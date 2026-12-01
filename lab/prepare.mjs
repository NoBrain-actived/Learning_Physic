import {prepare,configDir} from './config.mjs';
const {settings,policy}=await prepare();
console.log(JSON.stringify({ready:true,configDir,model:settings.XINGCHI_MODEL,disabledTools:policy.disabledTools}));
