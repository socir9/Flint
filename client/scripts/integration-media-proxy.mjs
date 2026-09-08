// Headless integration helper: run only in the isolated test network.
import https from "node:https";
import http from "node:http";
import net from "node:net";
import fs from "node:fs";
const server = https.createServer(
  { key: fs.readFileSync("/tmp/media.key"), cert: fs.readFileSync("/tmp/media.crt") },
  (req, res) => {
    const upstream = http.request(
      { hostname: "livekit", port: 7880, path: req.url, method: req.method, headers: req.headers },
      (response) => {
        res.writeHead(response.statusCode, response.headers);
        response.pipe(res);
      },
    );
    upstream.on("error", () => {
      res.writeHead(502);
      res.end();
    });
    req.pipe(upstream);
  },
);
server.on("upgrade", (req, socket, head) => {
  const upstream = net.connect(7880, "livekit", () => {
    upstream.write(
      `${req.method} ${req.url} HTTP/${req.httpVersion}\r\n${Object.entries(req.headers)
        .map(([k, v]) => `${k}: ${v}`)
        .join("\r\n")}\r\n\r\n`,
    );
    if (head.length) upstream.write(head);
    socket.pipe(upstream);
    upstream.pipe(socket);
  });
  upstream.on("error", () => socket.destroy());
  socket.on("error", () => upstream.destroy());
});
server.listen(443, "0.0.0.0");
