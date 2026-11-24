const { spawn } = require('node:child_process');
const net = require('node:net');
const fs = require('node:fs');
const child = spawn(process.execPath, ['-e', 'setInterval(()=>{},1000)'], { stdio: 'ignore', windowsHide: true });
const server = net.createServer();
server.listen(0, '127.0.0.1', () => {
  fs.writeFileSync(process.argv[2], JSON.stringify({ parent: process.pid, child: child.pid, port: server.address().port }));
});
