const { app, BrowserWindow, session } = require("electron");
const { createServer } = require("node:http");

const pageUrl = "http://127.0.0.1:39781/";
const pageOrigin = new URL(pageUrl).origin;
const deadline = setTimeout(() => {
  console.error("Camera enumeration timed out");
  app.exit(1);
}, 120000);

app
  .whenReady()
  .then(async () => {
    const server = createServer((_request, response) => {
      response.writeHead(200, {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
      });
      response.end("<!doctype html><title>Virtual camera probe</title>");
    });
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(39781, "127.0.0.1", resolve);
    });

    const window = new BrowserWindow({
      show: false,
      webPreferences: {
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true,
        webSecurity: true,
      },
    });
    const isLocalMedia = (contents, permission, origin) =>
      contents === window.webContents &&
      permission === "media" &&
      (origin === pageOrigin || origin === pageUrl);
    session.defaultSession.setPermissionCheckHandler((contents, permission, origin) =>
      isLocalMedia(contents, permission, origin),
    );
    session.defaultSession.setPermissionRequestHandler((contents, permission, callback) =>
      callback(isLocalMedia(contents, permission, contents.getURL())),
    );
    await window.loadURL(pageUrl);
    const result = await window.webContents.executeJavaScript(`(async () => {
    const stream = await navigator.mediaDevices.getUserMedia({ video: true, audio: false });
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      const cameras = devices.filter(device => device.kind === 'videoinput');
      const frames = [];
      for (const camera of cameras) {
        const capture = await navigator.mediaDevices.getUserMedia({
          video: { deviceId: { exact: camera.deviceId } }, audio: false,
        });
        try {
          const video = document.createElement('video');
          video.srcObject = capture;
          video.muted = true;
          await video.play();
          await new Promise(resolve => video.requestVideoFrameCallback(resolve));
          const canvas = document.createElement('canvas');
          canvas.width = 64;
          canvas.height = 48;
          const context = canvas.getContext('2d', { willReadFrequently: true });
          context.drawImage(video, 0, 0, canvas.width, canvas.height);
          const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
          const totals = [0, 0, 0];
          let vividPixels = 0;
          for (let offset = 0; offset < pixels.length; offset += 4) {
            for (let channel = 0; channel < 3; channel++) totals[channel] += pixels[offset + channel];
            if (Math.max(pixels[offset], pixels[offset + 1], pixels[offset + 2]) -
                Math.min(pixels[offset], pixels[offset + 1], pixels[offset + 2]) > 40) vividPixels++;
          }
          const digest = await crypto.subtle.digest('SHA-256', pixels);
          frames.push({ deviceId: camera.deviceId, trackState: capture.getVideoTracks()[0]?.readyState,
            settings: capture.getVideoTracks()[0]?.getSettings(),
            width: video.videoWidth, height: video.videoHeight,
            meanRGB: totals.map(total => Math.round(total / (canvas.width * canvas.height))),
            vividPixels, fingerprint: Array.from(new Uint8Array(digest), byte => byte.toString(16).padStart(2, '0')).join(''),
            centerRGB: Array.from(pixels.slice(((24 * canvas.width) + 32) * 4, ((24 * canvas.width) + 32) * 4 + 3)),
          });
        } finally {
          capture.getTracks().forEach(track => track.stop());
        }
      }
      return {
        origin: location.origin,
        secureContext: isSecureContext,
        cameras: cameras.map(device => ({ label: device.label, deviceId: device.deviceId })),
        trackState: stream.getVideoTracks()[0]?.readyState,
        initialSettings: stream.getVideoTracks()[0]?.getSettings(),
        frames,
      };
    } finally {
      stream.getTracks().forEach(track => track.stop());
    }
  })()`);
    console.log(JSON.stringify(result));
    clearTimeout(deadline);
    server.close();
    app.exit(
      result.origin === pageOrigin &&
        result.secureContext &&
        result.trackState === "live" &&
        result.cameras.length >= 2 &&
        result.cameras.every((camera) => camera.label && camera.deviceId) &&
        new Set(result.cameras.map((camera) => camera.deviceId)).size >= 2 &&
        result.frames.length >= 2 &&
        result.frames.every(
          (frame) =>
            frame.trackState === "live" &&
            frame.settings?.deviceId === frame.deviceId &&
            frame.width > 0 &&
            frame.height > 0 &&
            frame.vividPixels > 0,
        ) &&
        new Set(result.frames.map((frame) => frame.fingerprint)).size >= 2 &&
        new Set(result.frames.map((frame) => frame.meanRGB.join(","))).size >= 2
        ? 0
        : 1,
    );
  })
  .catch((error) => {
    console.error(error);
    clearTimeout(deadline);
    app.exit(1);
  });
