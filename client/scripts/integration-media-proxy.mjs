// Headless integration helper: run only in the isolated test network.
import https from "node:https";
import http from "node:http";
import net from "node:net";
import fs from "node:fs";
const upstreamHost = process.env.ORBITCHAT_MEDIA_HOST ?? "livekit";
const upstreamPort = Number(process.env.ORBITCHAT_MEDIA_PORT ?? 7880);
const server = https.createServer(
  {
    key: fs.readFileSync(process.env.ORBITCHAT_MEDIA_KEY ?? "/tmp/media.key"),
    cert: fs.readFileSync(process.env.ORBITCHAT_MEDIA_CERT ?? "/tmp/media.crt"),
  },
  (req, res) => {
    const upstream = http.request(
      {
        hostname: upstreamHost,
        port: upstreamPort,
        path: req.url,
        method: req.method,
        headers: req.headers,
      },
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
  const upstream = net.connect(upstreamPort, upstreamHost, () => {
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
server.listen(
  Number(process.env.ORBITCHAT_MEDIA_LISTEN_PORT ?? 443),
  process.env.ORBITCHAT_MEDIA_LISTEN_HOST ?? "0.0.0.0",
);
