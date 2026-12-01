import { spawn } from 'node:child_process';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
const web=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const root=resolve(web,'..');
const children=[];
function start(command,args,cwd){const child=spawn(command,args,{cwd,env:{...process.env,PORT:'3001',STATIC_ROOT:resolve(web,'dist')},stdio:'inherit',shell:process.platform==='win32'&&command==='cargo'});children.push(child);child.once('error',stop);child.once('exit',code=>{if(code)stop();});return child;}
function stop(){for(const child of children)if(child.pid){if(process.platform==='win32')spawn('taskkill.exe',['/PID',String(child.pid),'/T','/F'],{stdio:'ignore'});else child.kill('SIGTERM');}process.exitCode=1;}
process.once('SIGINT',stop);process.once('SIGTERM',stop);
const initial=start(process.execPath,['node_modules/vite/bin/vite.js','build'],web);
initial.once('exit',code=>{if(code)return;start(process.execPath,['node_modules/vite/bin/vite.js','build','--watch'],web);start('cargo',['run'],root);});
console.log('Physics Studio: http://127.0.0.1:3001 · build watcher; refresh after edits.');
