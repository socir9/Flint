import net from "node:net";

const guestProxy = process.env.ORBITCHAT_CAMERA_GUEST_PROXY === "1";
if (!guestProxy && process.env.ORBITCHAT_CAMERA_BRIDGE !== "1")
  throw new Error("Owned guest bridge only");
const routes = guestProxy
  ? [
      [18000, "10.0.2.2", 18000],
      [19000, "10.0.2.2", 19000],
    ]
  : [
      [18000, "api", 8000],
      [443, "media-proxy", 443],
      [19000, "minio", 9000],
      [7881, "livekit", 7881],
    ];
for (const [port, host, target] of routes) {
  const server = net.createServer((incoming) => {
    const upstream = net.connect(target, host);
    incoming.pipe(upstream);
    upstream.pipe(incoming);
    incoming.on("error", () => upstream.destroy());
    upstream.on("error", () => incoming.destroy());
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, guestProxy ? "127.0.0.1" : "0.0.0.0", resolve);
  });
}
console.log(`BRIDGE_PID=${process.pid}`);
